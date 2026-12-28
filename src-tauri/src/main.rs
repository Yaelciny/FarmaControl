#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod caja;
mod catalogo;
mod consultas;
mod db;
mod inventario;
#[cfg(test)]
mod pruebas;
mod ventas;

use db::Result;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, Manager, State, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

struct BaseLocal {
    ruta: PathBuf,
    db: Mutex<Connection>,
    operacion_respaldo: Mutex<()>,
    restaurada: AtomicBool,
}

fn abrir_base(app: &AppHandle) -> Result<BaseLocal> {
    let carpeta = app.path().app_data_dir()?;
    fs::create_dir_all(&carpeta)?;
    let ruta = carpeta.join("farmacontrol.db");
    if !ruta.exists() {
        let datos = app.path().data_dir()?;
        let anteriores: Vec<_> = [
            "Farmacia Medina",
            "farmacia-medina",
            "farmacontrol",
            "Electron",
        ]
        .into_iter()
        .map(|nombre| datos.join(nombre).join("data/farmacontrol.db"))
        .filter(|ruta| ruta.is_file())
        .collect();
        let origen = match anteriores.as_slice() {
            [] => None,
            [unica] => Some(unica.clone()),
            _ => Some(
                app.dialog()
                    .file()
                    .set_title("Selecciona la base de Farmacia Medina que quieres importar")
                    .set_directory(&datos)
                    .add_filter("Base de datos SQLite", &["db", "sqlite", "sqlite3"])
                    .blocking_pick_file()
                    .ok_or("Se canceló la importación de la base anterior")?
                    .into_path()?,
            ),
        };
        if let Some(origen) = origen {
            let copia = db::abrir_respaldo(&origen)?;
            db::guardar_respaldo(&copia, &ruta)?;
        }
    }
    Ok(BaseLocal {
        db: Mutex::new(db::abrir(&ruta)?),
        operacion_respaldo: Mutex::new(()),
        restaurada: AtomicBool::new(false),
        ruta,
    })
}

fn confirmar_ruta(ruta: &Path, base: &Path) -> Result<()> {
    if ruta == base || (ruta.exists() && ruta.canonicalize()? == base.canonicalize()?) {
        return Err("Selecciona un archivo distinto de la base activa".into());
    }
    Ok(())
}

fn respaldos(app: &AppHandle, base: &BaseLocal, operacion: &str) -> Result<Value> {
    let _operacion = base
        .operacion_respaldo
        .try_lock()
        .map_err(|_| "Ya hay una operación de respaldo en curso")?;
    if base.restaurada.load(Ordering::Relaxed) {
        return Err("La aplicación se está reiniciando tras restaurar la base".into());
    }
    let marca = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S-%3f");
    if operacion == "respaldo:crear" {
        let ruta = app
            .dialog()
            .file()
            .set_title("Guardar respaldo de Farmacia Medina")
            .set_file_name(format!("farmacia-medina-respaldo-{marca}.db"))
            .add_filter("Base de datos SQLite", &["db"])
            .blocking_save_file();
        let Some(ruta) = ruta else {
            return Ok(json!({"cancelado": true, "ruta": null}));
        };
        let ruta = ruta.into_path()?;
        confirmar_ruta(&ruta, &base.ruta)?;
        let db = base
            .db
            .lock()
            .map_err(|_| "La base de datos no está disponible")?;
        db::guardar_respaldo(&db, &ruta)?;
        return Ok(json!({"cancelado": false, "ruta": ruta}));
    }

    let ruta = app
        .dialog()
        .file()
        .set_title("Seleccionar respaldo de Farmacia Medina")
        .add_filter("Base de datos SQLite", &["db", "sqlite", "sqlite3"])
        .blocking_pick_file();
    let Some(ruta) = ruta else {
        return Ok(json!({"cancelado": true}));
    };
    let ruta = ruta.into_path()?;
    confirmar_ruta(&ruta, &base.ruta)?;
    let respaldo = db::abrir_respaldo(&ruta)?;
    let carpeta = app.path().app_data_dir()?.join("respaldos");
    fs::create_dir_all(&carpeta)?;
    {
        let mut db = base
            .db
            .lock()
            .map_err(|_| "La base de datos no está disponible")?;
        db::guardar_respaldo(&db, &carpeta.join(format!("antes-de-restaurar-{marca}.db")))?;
        db::copiar(&respaldo, &mut db)?;
        base.restaurada.store(true, Ordering::Relaxed);
    }
    app.request_restart();
    Ok(json!({"cancelado": false, "restaurado": true}))
}

fn ejecutar(app: &AppHandle, base: &BaseLocal, operacion: &str, datos: Value) -> Result<Value> {
    if matches!(operacion, "respaldo:crear" | "respaldo:restaurar") {
        return respaldos(app, base, operacion);
    }
    let mut db = base
        .db
        .lock()
        .map_err(|_| "La base de datos no está disponible")?;
    if base.restaurada.load(Ordering::Relaxed) {
        return Err("La aplicación se está reiniciando tras restaurar la base".into());
    }
    match operacion.split_once(':').map(|(modulo, _)| modulo) {
        Some("auth") => auth::ejecutar(&db, operacion, datos),
        Some("caja") => caja::ejecutar(&mut db, operacion, datos),
        Some("productos" | "proveedores") => catalogo::ejecutar(&mut db, operacion, datos),
        Some("entradas" | "salidas") => inventario::ejecutar(&mut db, operacion, datos),
        Some("ventas") => ventas::ejecutar(&mut db, operacion, datos),
        Some("dashboard" | "busqueda" | "reportes") => consultas::ejecutar(&db, operacion, datos),
        _ => Err("Operación no disponible".into()),
    }
}

#[tauri::command]
async fn farmacia(
    app: AppHandle,
    operacion: String,
    datos: Option<Value>,
) -> std::result::Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let base: State<BaseLocal> = app.state();
        ejecutar(&app, &base, &operacion, datos.unwrap_or(Value::Null))
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(ventana) = app.get_webview_window("main") {
                let _ = ventana.unminimize();
                let _ = ventana.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![farmacia])
        .setup(|app| {
            let handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let resultado = abrir_base(&handle).and_then(|base| {
                    handle.manage(base);
                    let ventana = &handle.config().app.windows[0];
                    WebviewWindowBuilder::from_config(&handle, ventana)?.build()?;
                    Ok(())
                });
                if let Err(error) = resultado {
                    handle
                        .dialog()
                        .message(error.to_string())
                        .title("Farmacia Medina")
                        .blocking_show();
                    handle.exit(1);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar Farmacia Medina");
}

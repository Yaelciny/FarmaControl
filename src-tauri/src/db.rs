use rusqlite::{backup::Backup, types::ValueRef, Connection, OpenFlags, Params};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::{error::Error, path::Path, time::Duration};

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
pub const MAX_SEGURO: i64 = 9_007_199_254_740_991;

pub fn datos<T: DeserializeOwned>(valor: Value) -> Result<T> {
    serde_json::from_value(valor).map_err(|_| "Los datos enviados no son válidos".into())
}

pub fn entero(valor: i64, minimo: i64, mensaje: &str) -> Result<i64> {
    if (minimo..=MAX_SEGURO).contains(&valor) {
        Ok(valor)
    } else {
        Err(mensaje.into())
    }
}

pub fn obligatorio<'a>(valor: &'a str, mensaje: &str) -> Result<&'a str> {
    let valor = valor.trim();
    if valor.is_empty() {
        Err(mensaje.into())
    } else {
        Ok(valor)
    }
}

pub fn opcional(valor: Option<&str>) -> Option<&str> {
    valor.map(str::trim).filter(|valor| !valor.is_empty())
}

pub fn fecha(valor: &str) -> Result<&str> {
    let fecha = chrono::NaiveDate::parse_from_str(valor, "%Y-%m-%d")?;
    if fecha.format("%Y-%m-%d").to_string() != valor {
        return Err("Ingresa una fecha válida".into());
    }
    Ok(valor)
}

pub fn hoy() -> String {
    chrono::Utc::now()
        .with_timezone(&chrono_tz::America::Mexico_City)
        .format("%Y-%m-%d")
        .to_string()
}

pub fn filas(db: &Connection, sql: &str, parametros: impl Params) -> Result<Vec<Value>> {
    let mut sentencia = db.prepare_cached(sql)?;
    let nombres: Vec<String> = sentencia
        .column_names()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let mut filas = sentencia.query(parametros)?;
    let mut resultado = Vec::new();
    while let Some(fila) = filas.next()? {
        let mut objeto = Map::new();
        for (indice, nombre) in nombres.iter().enumerate() {
            let valor = match fila.get_ref(indice)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(valor) => valor.into(),
                ValueRef::Real(valor) => valor.into(),
                ValueRef::Text(valor) => std::str::from_utf8(valor)?.into(),
                ValueRef::Blob(_) => {
                    return Err("La consulta devolvió un valor no compatible".into())
                }
            };
            objeto.insert(nombre.clone(), valor);
        }
        resultado.push(Value::Object(objeto));
    }
    Ok(resultado)
}

pub fn fila(db: &Connection, sql: &str, parametros: impl Params) -> Result<Value> {
    filas(db, sql, parametros)?
        .into_iter()
        .next()
        .ok_or_else(|| "No se encontró el registro".into())
}

pub fn existe(db: &Connection, sql: &str, parametros: impl Params) -> Result<bool> {
    Ok(db.prepare_cached(sql)?.exists(parametros)?)
}

pub fn migrar(db: &mut Connection) -> Result<()> {
    let tx = db.transaction()?;
    tx.execute_batch(include_str!("../sql/schema.sql"))?;
    for (tabla, columna, sql) in [
        ("proveedores", "contacto", "ALTER TABLE proveedores ADD COLUMN contacto TEXT"),
        ("proveedores", "rfc", "ALTER TABLE proveedores ADD COLUMN rfc TEXT"),
        ("proveedores", "direccion", "ALTER TABLE proveedores ADD COLUMN direccion TEXT"),
        ("movimientos", "cancelado", "ALTER TABLE movimientos ADD COLUMN cancelado INTEGER NOT NULL DEFAULT 0"),
        ("lotes", "fecha_llegada", "ALTER TABLE lotes ADD COLUMN fecha_llegada TEXT; UPDATE lotes SET fecha_llegada = substr(fecha_registro, 1, 10) WHERE fecha_llegada IS NULL"),
    ] {
        if !existe(&tx, "SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2", [tabla, columna])? {
            tx.execute_batch(sql)?;
        }
    }
    tx.execute("INSERT OR IGNORE INTO usuarios (id) VALUES (1)", [])?;
    tx.commit()?;
    Ok(())
}

pub fn abrir(ruta: &Path) -> Result<Connection> {
    let mut db = Connection::open(ruta)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "foreign_keys", true)?;
    migrar(&mut db)?;
    Ok(db)
}

pub fn abrir_respaldo(ruta: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(ruta, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_secs(5))?;
    if db.query_row("PRAGMA quick_check", [], |fila| fila.get::<_, String>(0))? != "ok"
        || db.query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table' AND name IN ('productos', 'proveedores', 'lotes', 'movimientos', 'ventas', 'detalle_ventas', 'detalle_venta_lotes')",
            [],
            |fila| fila.get::<_, i64>(0),
        )? != 7
    {
        return Err("El archivo no es un respaldo válido de Farmacia Medina".into());
    }
    // Validar y migrar una copia antes de tocar la base activa.
    let mut copia = Connection::open_in_memory()?;
    copiar(&db, &mut copia)?;
    migrar(&mut copia)?;
    Ok(copia)
}

pub fn copiar(origen: &Connection, destino: &mut Connection) -> Result<()> {
    use rusqlite::backup::StepResult;
    let respaldo = Backup::new(origen, destino)?;
    match respaldo.step(-1)? {
        StepResult::Done => Ok(()),
        _ => Err("SQLite está ocupado; vuelve a intentar la copia".into()),
    }
}

pub fn guardar_respaldo(db: &Connection, destino: &Path) -> Result<()> {
    let carpeta = destino
        .parent()
        .ok_or("La ruta del respaldo no es válida")?;
    let temporal = tempfile::NamedTempFile::new_in(carpeta)?.into_temp_path();
    let mut copia = Connection::open(&temporal)?;
    copiar(db, &mut copia)?;
    copia.pragma_update(None, "journal_mode", "DELETE")?;
    copia.close().map_err(|(_, error)| error)?;
    temporal.persist(destino)?;
    Ok(())
}

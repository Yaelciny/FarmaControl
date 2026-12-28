use crate::db::{datos, entero, existe, fila, filas, obligatorio, opcional, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};

const PRODUCTOS: &str = "SELECT p.*, COALESCE(SUM(l.cantidad_actual), 0) AS stock_actual
    FROM productos p LEFT JOIN lotes l ON l.producto_id = p.id";

#[derive(Deserialize)]
struct Producto {
    id: Option<i64>,
    nombre: String,
    codigo_barras: Option<String>,
    categoria: Option<String>,
    presentacion: Option<String>,
    precio_venta_centavos: i64,
    stock_minimo: i64,
}

#[derive(Deserialize)]
struct Proveedor {
    id: Option<i64>,
    nombre: String,
    contacto: Option<String>,
    telefono: Option<String>,
    correo: Option<String>,
    rfc: Option<String>,
    direccion: Option<String>,
}

#[derive(Deserialize)]
struct Estado {
    id: i64,
    activo: bool,
}

fn guardar_producto(db: &Connection, producto: Producto, actualizar: bool) -> Result<Value> {
    let nombre = obligatorio(&producto.nombre, "El nombre es obligatorio")?;
    let codigo = obligatorio(
        producto.codigo_barras.as_deref().unwrap_or(""),
        "El código de barras es obligatorio",
    )?;
    let categoria = obligatorio(
        producto.categoria.as_deref().unwrap_or(""),
        "La categoría es obligatoria",
    )?;
    let presentacion = obligatorio(
        producto.presentacion.as_deref().unwrap_or(""),
        "La presentación es obligatoria",
    )?;
    let precio = entero(
        producto.precio_venta_centavos,
        0,
        "El precio debe ser válido",
    )?;
    let minimo = entero(producto.stock_minimo, 0, "El stock mínimo debe ser válido")?;
    let id = if actualizar {
        let id = entero(producto.id.unwrap_or(0), 1, "Producto inválido")?;
        if db.execute(
            "UPDATE productos SET nombre=?, codigo_barras=?, categoria=?, presentacion=?, precio_venta_centavos=?, stock_minimo=? WHERE id=?",
            params![nombre, codigo, categoria, presentacion, precio, minimo, id],
        )? == 0 {
            return Err("El medicamento no existe".into());
        }
        id
    } else {
        db.execute(
            "INSERT INTO productos (nombre,codigo_barras,categoria,presentacion,precio_venta_centavos,stock_minimo) VALUES (?,?,?,?,?,?)",
            params![nombre, codigo, categoria, presentacion, precio, minimo],
        )?;
        db.last_insert_rowid()
    };
    fila(
        db,
        &format!("{PRODUCTOS} WHERE p.id = ? GROUP BY p.id"),
        [id],
    )
}

fn guardar_proveedor(db: &Connection, proveedor: Proveedor, actualizar: bool) -> Result<Value> {
    let nombre = obligatorio(&proveedor.nombre, "El nombre del proveedor es obligatorio")?;
    let contacto = opcional(proveedor.contacto.as_deref());
    let telefono = opcional(proveedor.telefono.as_deref());
    let correo = opcional(proveedor.correo.as_deref());
    let rfc = opcional(proveedor.rfc.as_deref()).map(str::to_uppercase);
    let direccion = opcional(proveedor.direccion.as_deref());
    let id = if actualizar {
        let id = entero(proveedor.id.unwrap_or(0), 1, "Proveedor inválido")?;
        if db.execute(
            "UPDATE proveedores SET nombre=?, contacto=?, telefono=?, correo=?, rfc=?, direccion=? WHERE id=?",
            params![nombre, contacto, telefono, correo, rfc, direccion, id],
        )? == 0 {
            return Err("El proveedor no existe".into());
        }
        id
    } else {
        db.execute(
            "INSERT INTO proveedores (nombre,contacto,telefono,correo,rfc,direccion) VALUES (?,?,?,?,?,?)",
            params![nombre, contacto, telefono, correo, rfc, direccion],
        )?;
        db.last_insert_rowid()
    };
    fila(db, "SELECT * FROM proveedores WHERE id=?", [id])
}

pub fn ejecutar(db: &mut Connection, operacion: &str, valor: Value) -> Result<Value> {
    match operacion {
        "productos:listar" => Ok(filas(
            db,
            &format!("{PRODUCTOS} GROUP BY p.id ORDER BY p.nombre ASC"),
            [],
        )?
        .into()),
        "proveedores:listar" => {
            Ok(filas(db, "SELECT * FROM proveedores ORDER BY nombre ASC", [])?.into())
        }
        "productos:crear" | "productos:actualizar" => {
            guardar_producto(db, datos(valor)?, operacion.ends_with(":actualizar"))
        }
        "proveedores:crear" | "proveedores:actualizar" => {
            guardar_proveedor(db, datos(valor)?, operacion.ends_with(":actualizar"))
        }
        "productos:cambiar-estado" | "proveedores:cambiar-estado" => {
            let estado: Estado = datos(valor)?;
            let id = entero(estado.id, 1, "Registro inválido")?;
            let sql = if operacion.starts_with("productos:") {
                "UPDATE productos SET activo=? WHERE id=?"
            } else {
                "UPDATE proveedores SET activo=? WHERE id=?"
            };
            if db.execute(sql, params![estado.activo, id])? == 0 {
                return Err("El registro no existe".into());
            }
            Ok(json!({"activo": estado.activo}))
        }
        "productos:eliminar" | "proveedores:eliminar" => {
            let id = entero(datos(valor)?, 1, "Registro inválido")?;
            let (uso, eliminar) = if operacion.starts_with("productos:") {
                ("SELECT 1 FROM lotes WHERE producto_id=?1 UNION ALL SELECT 1 FROM detalle_ventas WHERE producto_id=?1", "DELETE FROM productos WHERE id=?")
            } else {
                (
                    "SELECT 1 FROM lotes WHERE proveedor_id=?",
                    "DELETE FROM proveedores WHERE id=?",
                )
            };
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if existe(&tx, uso, [id])? {
                return Err(
                    "No se puede eliminar: el registro tiene historial. Puedes cambiar su estado."
                        .into(),
                );
            }
            if tx.execute(eliminar, [id])? == 0 {
                return Err("El registro no existe".into());
            }
            tx.commit()?;
            Ok(json!({"eliminado": true}))
        }
        _ => Err("Operación de catálogo no disponible".into()),
    }
}

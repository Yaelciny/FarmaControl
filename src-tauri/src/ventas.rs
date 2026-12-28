use crate::db::{datos, entero, filas, hoy, Result, MAX_SEGURO};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Articulo {
    producto_id: i64,
    cantidad: i64,
}

#[derive(Deserialize)]
struct Venta {
    articulos: Vec<Articulo>,
    metodo_pago: String,
    monto_recibido_centavos: i64,
}

fn registrar(db: &mut Connection, venta: Venta) -> Result<Value> {
    if venta.articulos.is_empty() {
        return Err("El carrito está vacío".into());
    }
    let efectivo = match venta.metodo_pago.as_str() {
        "efectivo" => true,
        "tarjeta" | "transferencia" => false,
        _ => return Err("Selecciona un método de pago válido".into()),
    };
    let recibido = entero(
        venta.monto_recibido_centavos,
        0,
        "El monto recibido no es válido",
    )?;
    let mut cantidades = BTreeMap::<i64, i64>::new();
    for articulo in venta.articulos {
        let id = entero(articulo.producto_id, 1, "Producto inválido")?;
        let cantidad = entero(articulo.cantidad, 1, "La cantidad debe ser mayor a cero")?;
        let acumulado = cantidades.entry(id).or_default();
        *acumulado = entero(*acumulado + cantidad, 1, "La cantidad es demasiado grande")?;
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut total = 0;
    let mut articulos = Vec::new();
    for (id, cantidad) in cantidades {
        let (nombre, precio) = tx
            .query_row(
                "SELECT nombre, precio_venta_centavos FROM productos WHERE id=? AND activo=1",
                [id],
                |fila| Ok((fila.get::<_, String>(0)?, fila.get::<_, i64>(1)?)),
            )
            .optional()?
            .ok_or("Uno de los medicamentos ya no está disponible")?;
        let subtotal = precio
            .checked_mul(cantidad)
            .filter(|subtotal| *subtotal <= MAX_SEGURO)
            .ok_or("El importe de la venta es demasiado grande")?;
        total = entero(
            total + subtotal,
            0,
            "El importe de la venta es demasiado grande",
        )?;
        articulos.push((id, nombre, precio, cantidad, subtotal));
    }
    if efectivo && recibido < total {
        return Err("El monto recibido es menor al total".into());
    }
    let cambio = if efectivo { recibido - total } else { 0 };
    tx.execute(
        "INSERT INTO ventas (subtotal_centavos,total_centavos,metodo_pago,monto_recibido_centavos,cambio_centavos) VALUES (?1,?1,?2,?3,?4)",
        params![total, venta.metodo_pago, recibido, cambio],
    )?;
    let venta_id = tx.last_insert_rowid();
    let hoy = hoy();
    for (id, nombre, precio, cantidad, subtotal) in articulos {
        tx.execute(
            "INSERT INTO detalle_ventas (venta_id,producto_id,cantidad,precio_unitario_centavos,subtotal_centavos) VALUES (?,?,?,?,?)",
            params![venta_id, id, cantidad, precio, subtotal],
        )?;
        let detalle_id = tx.last_insert_rowid();
        let mut sentencia = tx.prepare_cached(
            "SELECT id,cantidad_actual,costo_unitario_centavos FROM lotes WHERE producto_id=? AND cantidad_actual>0
             AND fecha_caducidad>=? ORDER BY fecha_caducidad ASC,id ASC"
        )?;
        let lotes = sentencia
            .query_map(params![id, hoy], |fila| {
                Ok((
                    fila.get::<_, i64>(0)?,
                    fila.get::<_, i64>(1)?,
                    fila.get::<_, i64>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut pendiente = cantidad;
        for (lote_id, stock, costo) in lotes {
            if pendiente == 0 {
                break;
            }
            let descontar = pendiente.min(stock);
            tx.execute(
                "UPDATE lotes SET cantidad_actual=cantidad_actual-? WHERE id=?",
                params![descontar, lote_id],
            )?;
            tx.execute(
                "INSERT INTO detalle_venta_lotes (detalle_venta_id,lote_id,cantidad,costo_unitario_centavos) VALUES (?,?,?,?)",
                params![detalle_id, lote_id, descontar, costo],
            )?;
            tx.execute(
                "INSERT INTO movimientos (lote_id,venta_id,tipo,cantidad,costo_unitario_centavos,motivo) VALUES (?,?,'venta',?,?,'Venta')",
                params![lote_id, venta_id, descontar, costo],
            )?;
            pendiente -= descontar;
        }
        if pendiente > 0 {
            return Err(format!(
                "No hay existencias suficientes de {nombre} para completar la venta"
            )
            .into());
        }
    }
    tx.commit()?;
    Ok(json!({"id": venta_id, "total_centavos": total, "cambio_centavos": cambio}))
}

fn cancelar(db: &mut Connection, id: i64) -> Result<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let estado: String = tx
        .query_row("SELECT estado FROM ventas WHERE id=?", [id], |fila| {
            fila.get(0)
        })
        .optional()?
        .ok_or("La venta no existe")?;
    if estado == "cancelada" {
        return Err("La venta ya está cancelada".into());
    }
    tx.execute(
        "UPDATE lotes SET cantidad_actual=cantidad_actual+(
           SELECT SUM(m.cantidad) FROM movimientos m WHERE m.venta_id=?1 AND m.tipo='venta' AND m.lote_id=lotes.id
         ) WHERE id IN (SELECT lote_id FROM movimientos WHERE venta_id=?1 AND tipo='venta')",
        [id],
    )?;
    tx.execute(
        "INSERT INTO movimientos (lote_id,venta_id,tipo,cantidad,costo_unitario_centavos,motivo)
         SELECT lote_id,venta_id,'devolucion',cantidad,costo_unitario_centavos,'Reversión por cancelación de venta'
         FROM movimientos WHERE venta_id=? AND tipo='venta'",
        [id],
    )?;
    tx.execute("UPDATE ventas SET estado='cancelada' WHERE id=?", [id])?;
    tx.commit()?;
    Ok(json!({"cancelada": true}))
}

pub fn ejecutar(db: &mut Connection, operacion: &str, valor: Value) -> Result<Value> {
    match operacion {
        "ventas:listar" => Ok(filas(db, "SELECT id,fecha,total_centavos,metodo_pago,cambio_centavos,estado FROM ventas ORDER BY fecha DESC,id DESC", [])?.into()),
        "ventas:detalle" => Ok(filas(db, include_str!("../sql/venta_detalle.sql"), [entero(datos(valor)?, 1, "Venta inválida")?])?.into()),
        "ventas:productos" => {
            let termino: String = datos(valor)?;
            let patron = format!("%{}%", termino.trim());
            Ok(filas(db, include_str!("../sql/venta_productos.sql"), params![hoy(), patron, patron, patron])?.into())
        }
        "ventas:crear" => registrar(db, datos(valor)?),
        "ventas:cancelar" => cancelar(db, entero(datos(valor)?, 1, "Venta inválida")?),
        _ => Err("Operación de ventas no disponible".into()),
    }
}

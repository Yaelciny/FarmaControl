use crate::db::{datos, entero, existe, fila, filas, opcional, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};

const ABIERTA: &str = "SELECT * FROM cortes_caja WHERE estado = 'abierta' ORDER BY id DESC LIMIT 1";

fn resumen(db: &Connection) -> Result<Value> {
    let Some(corte) = filas(db, ABIERTA, [])?.into_iter().next() else {
        return Ok(json!({
            "corte": null, "ventas_efectivo_centavos": 0, "ventas_tarjeta_centavos": 0,
            "ventas_transferencia_centavos": 0, "total_ventas_centavos": 0, "efectivo_esperado_centavos": 0
        }));
    };
    let mut ventas = fila(
        db,
        include_str!("../sql/caja_totales.sql"),
        [corte["fecha_apertura"]
            .as_str()
            .ok_or("Fecha de apertura inválida")?],
    )?;
    ventas["efectivo_esperado_centavos"] = json!(centavos(&corte, "fondo_inicial_centavos")?
        .checked_add(centavos(&ventas, "ventas_efectivo_centavos")?)
        .ok_or("El total es demasiado grande")?);
    ventas["corte"] = corte;
    Ok(ventas)
}

fn centavos(datos: &Value, campo: &str) -> Result<i64> {
    datos[campo]
        .as_i64()
        .ok_or_else(|| format!("Valor de corte inválido: {campo}").into())
}

#[derive(Deserialize)]
struct Cierre {
    efectivo_contado_centavos: i64,
    observacion: Option<String>,
}

pub fn ejecutar(db: &mut Connection, operacion: &str, valor: Value) -> Result<Value> {
    match operacion {
        "caja:estado" => resumen(db),
        "caja:historial" => Ok(filas(
            db,
            "SELECT * FROM cortes_caja WHERE estado='cerrada' ORDER BY fecha_cierre DESC, id DESC",
            [],
        )?
        .into()),
        "caja:abrir" => {
            let fondo = entero(datos(valor)?, 0, "El fondo inicial no es válido")?;
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if existe(&tx, ABIERTA, [])? {
                return Err("Ya existe una caja abierta".into());
            }
            tx.execute(
                "INSERT INTO cortes_caja (fondo_inicial_centavos) VALUES (?)",
                [fondo],
            )?;
            let id = tx.last_insert_rowid();
            tx.commit()?;
            Ok(json!({"id": id}))
        }
        "caja:cerrar" => {
            let cierre: Cierre = datos(valor)?;
            let contado = entero(
                cierre.efectivo_contado_centavos,
                0,
                "El efectivo contado no es válido",
            )?;
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let resumen = resumen(&tx)?;
            let id = resumen["corte"]["id"]
                .as_i64()
                .ok_or("No hay una caja abierta para cerrar")?;
            let esperado = centavos(&resumen, "efectivo_esperado_centavos")?;
            let diferencia = contado - esperado;
            tx.execute(
                "UPDATE cortes_caja SET fecha_cierre=CURRENT_TIMESTAMP, ventas_efectivo_centavos=?,
                 ventas_tarjeta_centavos=?, ventas_transferencia_centavos=?, total_ventas_centavos=?,
                 efectivo_esperado_centavos=?, efectivo_contado_centavos=?, diferencia_centavos=?,
                 observacion=?, estado='cerrada' WHERE id=?",
                params![
                    centavos(&resumen, "ventas_efectivo_centavos")?,
                    centavos(&resumen, "ventas_tarjeta_centavos")?,
                    centavos(&resumen, "ventas_transferencia_centavos")?,
                    centavos(&resumen, "total_ventas_centavos")?,
                    esperado, contado, diferencia, opcional(cierre.observacion.as_deref()), id
                ],
            )?;
            tx.commit()?;
            Ok(json!({"id": id, "diferencia_centavos": diferencia}))
        }
        _ => Err("Operación de caja no disponible".into()),
    }
}

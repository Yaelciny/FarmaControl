use crate::db::{datos, entero, existe, fecha, filas, hoy, obligatorio, opcional, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct Linea {
    producto_id: i64,
    numero_lote: String,
    fecha_caducidad: String,
    costo_unitario_centavos: i64,
    cantidad: i64,
}

#[derive(Deserialize)]
struct Entrada {
    proveedor_id: i64,
    fecha_llegada: String,
    movimiento_id: Option<i64>,
    #[serde(flatten)]
    linea: Linea,
}

#[derive(Deserialize)]
struct Recepcion {
    proveedor_id: i64,
    fecha_llegada: String,
    lineas: Vec<Linea>,
}

#[derive(Deserialize)]
struct Salida {
    lote_id: i64,
    motivo: String,
    cantidad: i64,
    observacion: Option<String>,
}

fn validar_proveedor(db: &Connection, id: i64, llegada: &str) -> Result<()> {
    entero(id, 1, "Selecciona un proveedor")?;
    fecha(llegada).map_err(|_| "La fecha de llegada no es válida")?;
    if !existe(
        db,
        "SELECT 1 FROM proveedores WHERE id=? AND activo=1",
        [id],
    )? {
        return Err("El proveedor no existe o está desactivado".into());
    }
    Ok(())
}

fn validar_linea(linea: &Linea) -> Result<&str> {
    entero(linea.producto_id, 1, "Selecciona un medicamento")?;
    entero(
        linea.cantidad,
        1,
        "La cantidad debe ser un entero mayor a cero",
    )?;
    entero(linea.costo_unitario_centavos, 0, "El costo debe ser válido")?;
    fecha(&linea.fecha_caducidad).map_err(|_| "La fecha de caducidad no es válida")?;
    obligatorio(&linea.numero_lote, "El número de referencia es obligatorio")
}

fn insertar(
    db: &Connection,
    proveedor: i64,
    llegada: &str,
    linea: &Linea,
    fecha_actual: &str,
) -> Result<i64> {
    let referencia = validar_linea(linea)?;
    if linea.fecha_caducidad.as_str() < fecha_actual {
        return Err("No se puede registrar mercancía ya caducada".into());
    }
    if !existe(
        db,
        "SELECT 1 FROM productos WHERE id=? AND activo=1",
        [linea.producto_id],
    )? {
        return Err("El medicamento no existe o está desactivado".into());
    }
    db.execute(
        "INSERT INTO lotes (producto_id, proveedor_id, numero_lote, fecha_llegada, fecha_caducidad, costo_unitario_centavos, cantidad_actual)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![linea.producto_id, proveedor, referencia, llegada, linea.fecha_caducidad, linea.costo_unitario_centavos, linea.cantidad],
    )?;
    let id = db.last_insert_rowid();
    db.execute(
        "INSERT INTO movimientos (lote_id, tipo, cantidad, costo_unitario_centavos, motivo) VALUES (?, 'entrada', ?, ?, 'Entrada de mercancía')",
        params![id, linea.cantidad, linea.costo_unitario_centavos],
    )?;
    Ok(id)
}

struct EntradaRegistrada {
    lote: i64,
    producto: i64,
    cantidad: i64,
    costo: i64,
}

fn entrada_sin_salidas(db: &Connection, id: i64) -> Result<EntradaRegistrada> {
    let (entrada, cancelada) = db
        .query_row(
            "SELECT m.lote_id, l.producto_id, m.cantidad, m.costo_unitario_centavos, m.cancelado
         FROM movimientos m JOIN lotes l ON l.id=m.lote_id WHERE m.id=? AND m.tipo='entrada'",
            [id],
            |fila| {
                Ok((
                    EntradaRegistrada {
                        lote: fila.get(0)?,
                        producto: fila.get(1)?,
                        cantidad: fila.get(2)?,
                        costo: fila.get(3)?,
                    },
                    fila.get::<_, bool>(4)?,
                ))
            },
        )
        .optional()?
        .ok_or("La entrada no existe")?;
    if cancelada {
        return Err("La entrada ya está cancelada".into());
    }
    if existe(
        db,
        "SELECT 1 FROM movimientos WHERE lote_id=? AND tipo<>'entrada'",
        [entrada.lote],
    )? {
        return Err("El lote ya tiene salidas registradas".into());
    }
    Ok(entrada)
}

fn registrar_salida(db: &mut Connection, salida: Salida) -> Result<Value> {
    let id = entero(salida.lote_id, 1, "Selecciona un lote")?;
    let cantidad = entero(
        salida.cantidad,
        1,
        "La cantidad debe ser un entero mayor a cero",
    )?;
    let (tipo, etiqueta) = match salida.motivo.as_str() {
        "danado" => ("merma", "Daño"),
        "caducado" => ("merma", "Caducidad"),
        "perdido" => ("merma", "Pérdida"),
        "devolucion" => ("devolucion", "Devolución"),
        "ajuste" => ("ajuste_salida", "Ajuste"),
        "otro" => ("ajuste_salida", "Otro"),
        _ => return Err("Selecciona un motivo válido".into()),
    };
    let motivo = match opcional(salida.observacion.as_deref()) {
        Some(observacion) => format!("{etiqueta}: {observacion}"),
        None => etiqueta.to_owned(),
    };
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (stock, costo) = tx.query_row(
        "SELECT l.cantidad_actual, l.costo_unitario_centavos FROM lotes l JOIN productos p ON p.id=l.producto_id WHERE l.id=? AND p.activo=1",
        [id],
        |fila| Ok((fila.get::<_, i64>(0)?, fila.get::<_, i64>(1)?)),
    ).optional()?.ok_or("El lote no existe o el medicamento está desactivado")?;
    if cantidad > stock {
        return Err(format!("Stock insuficiente. Solo hay {stock} unidades disponibles").into());
    }
    tx.execute(
        "UPDATE lotes SET cantidad_actual=cantidad_actual-? WHERE id=?",
        params![cantidad, id],
    )?;
    tx.execute(
        "INSERT INTO movimientos (lote_id,tipo,cantidad,costo_unitario_centavos,motivo) VALUES (?,?,?,?,?)",
        params![id, tipo, cantidad, costo, motivo],
    )?;
    tx.commit()?;
    Ok(json!({"registrado": true}))
}

pub fn ejecutar(db: &mut Connection, operacion: &str, valor: Value) -> Result<Value> {
    match operacion {
        "entradas:listar" => Ok(filas(db, include_str!("../sql/entradas.sql"), [])?.into()),
        "salidas:listar" => Ok(filas(db, include_str!("../sql/salidas.sql"), [])?.into()),
        "salidas:lotes-disponibles" => {
            Ok(filas(db, include_str!("../sql/lotes_disponibles.sql"), [])?.into())
        }
        "salidas:crear" => registrar_salida(db, datos(valor)?),
        "entradas:crear" => {
            let entrada: Entrada = datos(valor)?;
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            validar_proveedor(&tx, entrada.proveedor_id, &entrada.fecha_llegada)?;
            let id = insertar(
                &tx,
                entrada.proveedor_id,
                &entrada.fecha_llegada,
                &entrada.linea,
                &hoy(),
            )?;
            tx.commit()?;
            Ok(json!(id))
        }
        "entradas:crear-multiple" => {
            let recepcion: Recepcion = datos(valor)?;
            if recepcion.lineas.is_empty() {
                return Err("Agrega al menos un medicamento".into());
            }
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            validar_proveedor(&tx, recepcion.proveedor_id, &recepcion.fecha_llegada)?;
            let hoy = hoy();
            let ids = recepcion
                .lineas
                .iter()
                .map(|linea| {
                    insertar(
                        &tx,
                        recepcion.proveedor_id,
                        &recepcion.fecha_llegada,
                        linea,
                        &hoy,
                    )
                })
                .collect::<Result<Vec<_>>>()?;
            tx.commit()?;
            Ok(json!({"ids": ids}))
        }
        "entradas:actualizar" => {
            let entrada: Entrada = datos(valor)?;
            let id = entero(entrada.movimiento_id.unwrap_or(0), 1, "Entrada inválida")?;
            let referencia = validar_linea(&entrada.linea)?;
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let actual = entrada_sin_salidas(&tx, id)?;
            if actual.producto != entrada.linea.producto_id {
                return Err("No se puede cambiar el medicamento de una entrada".into());
            }
            validar_proveedor(&tx, entrada.proveedor_id, &entrada.fecha_llegada)?;
            tx.execute(
                "UPDATE lotes SET proveedor_id=?, numero_lote=?, fecha_llegada=?, fecha_caducidad=?,
                 costo_unitario_centavos=?, cantidad_actual=? WHERE id=?",
                params![entrada.proveedor_id, referencia, entrada.fecha_llegada, entrada.linea.fecha_caducidad,
                        entrada.linea.costo_unitario_centavos, entrada.linea.cantidad, actual.lote],
            )?;
            tx.execute(
                "UPDATE movimientos SET cantidad=?, costo_unitario_centavos=? WHERE id=?",
                params![
                    entrada.linea.cantidad,
                    entrada.linea.costo_unitario_centavos,
                    id
                ],
            )?;
            tx.commit()?;
            Ok(json!({"actualizado": true}))
        }
        "entradas:cancelar" => {
            let id = entero(datos(valor)?, 1, "Entrada inválida")?;
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let entrada = entrada_sin_salidas(&tx, id)?;
            tx.execute(
                "UPDATE lotes SET cantidad_actual=0 WHERE id=?",
                [entrada.lote],
            )?;
            tx.execute("UPDATE movimientos SET cancelado=1 WHERE id=?", [id])?;
            tx.execute(
                "INSERT INTO movimientos (lote_id, tipo, cantidad, costo_unitario_centavos, motivo) VALUES (?, 'ajuste_salida', ?, ?, 'Cancelación de entrada')",
                params![entrada.lote, entrada.cantidad, entrada.costo],
            )?;
            tx.commit()?;
            Ok(json!({"cancelado": true}))
        }
        _ => Err("Operación de inventario no disponible".into()),
    }
}

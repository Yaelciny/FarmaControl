use crate::db::{datos, fecha, fila, filas, Result};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

fn resumen(db: &Connection) -> Result<Value> {
    let mut resumen = fila(db, include_str!("../sql/dashboard_contadores.sql"), [])?;
    let semana = fila(db, include_str!("../sql/dashboard_semana.sql"), [])?;
    for clave in ["ventas_semana_centavos", "ventas_semana_cantidad"] {
        resumen[clave] = semana[clave].clone();
    }
    for (clave, sql) in [
        ("ventas_por_dia", include_str!("../sql/dashboard_dias.sql")),
        (
            "productos_recientes",
            include_str!("../sql/dashboard_entradas.sql"),
        ),
        (
            "ventas_recientes",
            include_str!("../sql/dashboard_ventas.sql"),
        ),
    ] {
        resumen[clave] = filas(db, sql, [])?.into();
    }
    Ok(resumen)
}

fn alertas(db: &Connection) -> Result<Value> {
    let mut alertas = Vec::new();
    for (tipo, prefijo, titulo, prioridad, sql) in [
        (
            "caducado",
            "caducado",
            "Lote caducado",
            "alta",
            include_str!("../sql/alertas_caducados.sql"),
        ),
        (
            "por_caducar",
            "por-caducar",
            "Próxima caducidad",
            "media",
            include_str!("../sql/alertas_por_caducar.sql"),
        ),
    ] {
        for mut lote in filas(db, sql, [])? {
            lote["id"] = json!(format!("{prefijo}-{}", lote["lote_id"]));
            lote["descripcion"] = json!(format!(
                "{} · Lote {}",
                texto(&lote, "producto_nombre"),
                texto(&lote, "numero_lote")
            ));
            lote["tipo"] = json!(tipo);
            lote["titulo"] = json!(titulo);
            lote["prioridad"] = json!(prioridad);
            lote["destino"] = json!("entradas");
            lote["stock_minimo"] = Value::Null;
            alertas.push(lote);
        }
    }
    for mut producto in filas(db, include_str!("../sql/alertas_stock.sql"), [])? {
        let (tipo, prefijo, titulo, prioridad) = if producto["cantidad"].as_i64() == Some(0) {
            ("agotado", "agotado", "Producto agotado", "alta")
        } else {
            ("stock_bajo", "stock-bajo", "Stock bajo", "media")
        };
        producto["id"] = json!(format!("{prefijo}-{}", producto["producto_id"]));
        producto["descripcion"] = json!(format!(
            "{} · {} disponibles",
            texto(&producto, "producto_nombre"),
            producto["cantidad"]
        ));
        producto["tipo"] = json!(tipo);
        producto["titulo"] = json!(titulo);
        producto["prioridad"] = json!(prioridad);
        producto["destino"] = json!("inventario");
        for clave in ["lote_id", "numero_lote", "fecha_caducidad"] {
            producto[clave] = Value::Null;
        }
        alertas.push(producto);
    }
    Ok(alertas.into())
}

fn texto<'a>(fila: &'a Value, campo: &str) -> &'a str {
    fila[campo].as_str().unwrap_or("")
}

fn buscar(db: &Connection, termino: &str) -> Result<Value> {
    let termino = termino.trim();
    if termino.encode_utf16().count() < 2 {
        return Ok(json!([]));
    }
    let patron = format!("%{termino}%");
    let mut resultados = Vec::new();
    for producto in filas(
        db,
        include_str!("../sql/busqueda_productos.sql"),
        params![patron, patron, patron, patron],
    )? {
        let detalle = [
            texto(&producto, "presentacion"),
            texto(&producto, "codigo_barras"),
        ]
        .into_iter()
        .filter(|valor| !valor.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        resultados.push(json!({
            "id": format!("producto-{}", producto["producto_id"]),
            "tipo": "producto", "titulo": producto["nombre"],
            "detalle": if detalle.is_empty() { "Medicamento activo" } else { &detalle },
            "producto_id": producto["producto_id"], "lote_id": null,
            "stock_actual": producto["stock_actual"], "stock_minimo": producto["stock_minimo"],
            "precio_venta_centavos": producto["precio_venta_centavos"], "presentacion": producto["presentacion"],
            "fecha_caducidad": null, "cantidad_actual": null
        }));
    }
    for lote in filas(
        db,
        include_str!("../sql/busqueda_lotes.sql"),
        params![patron, patron, patron],
    )? {
        resultados.push(json!({
            "id": format!("lote-{}", lote["lote_id"]), "tipo": "lote",
            "titulo": format!("{} · Lote {}", texto(&lote, "nombre"), texto(&lote, "numero_lote")),
            "detalle": format!("{} disponibles", lote["cantidad_actual"]),
            "producto_id": lote["producto_id"], "lote_id": lote["lote_id"],
            "stock_actual": null, "stock_minimo": null, "precio_venta_centavos": null,
            "presentacion": null, "fecha_caducidad": lote["fecha_caducidad"], "cantidad_actual": lote["cantidad_actual"]
        }));
    }
    Ok(resultados.into())
}

#[derive(Deserialize)]
struct Filtro {
    desde: String,
    hasta: String,
}

fn reporte(db: &Connection, filtro: Filtro) -> Result<Value> {
    let desde = fecha(&filtro.desde).map_err(|_| "La fecha inicial no es válida")?;
    let hasta = fecha(&filtro.hasta).map_err(|_| "La fecha final no es válida")?;
    if desde > hasta {
        return Err("La fecha inicial no puede ser posterior a la fecha final".into());
    }
    Ok(json!({
        "ventas": fila(db, include_str!("../sql/reporte_ventas.sql"), [desde, hasta])?,
        "inventario": fila(db, include_str!("../sql/reporte_inventario.sql"), [])?,
        "mas_vendidos": filas(db, include_str!("../sql/reporte_productos.sql"), [desde, hasta])?
    }))
}

pub fn ejecutar(db: &Connection, operacion: &str, valor: Value) -> Result<Value> {
    match operacion {
        "dashboard:resumen" => resumen(db),
        "dashboard:alertas" => alertas(db),
        "reportes:resumen" => reporte(db, datos(valor)?),
        "busqueda:global" => buscar(db, &datos::<String>(valor)?),
        _ => Err("Consulta no disponible".into()),
    }
}

use crate::{auth, caja, catalogo, consultas, db, inventario, ventas};
use rusqlite::Connection;
use serde_json::{json, Value};

fn base() -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db::migrar(&mut db).unwrap();
    db
}

#[test]
fn respeta_credenciales_generadas_por_electron() {
    let db = base();
    let salt = "00112233445566778899aabbccddeeff";
    // Vector generado con scryptSync("Medina!1", salt, 64) en Node.
    let hash = "e6d13326fe621f1438dfba95c1f54768946896b02934d1133e2d1586488638f92ae41e7ae26bcd43a6953113eeda46cf9bded16f039f20f60cb9e022ebd31f57";
    db.execute(
        "UPDATE usuarios SET password_hash=?, password_salt=? WHERE id=1",
        [hash, salt],
    )
    .unwrap();
    assert!(auth::ejecutar(&db, "auth:iniciar", json!("incorrecta")).is_err());
    assert_eq!(
        auth::ejecutar(&db, "auth:iniciar", json!("Medina!1")).unwrap()["autenticado"],
        true
    );
    auth::ejecutar(
        &db,
        "auth:cambiar",
        json!({"actual":"Medina!1", "nueva":"Medina!2"}),
    )
    .unwrap();
    assert!(auth::ejecutar(&db, "auth:iniciar", json!("Medina!1")).is_err());
    assert!(auth::ejecutar(&db, "auth:iniciar", json!("Medina!2")).is_ok());
}

#[test]
fn registra_recepcion_venta_y_corte_con_inventario_consistente() {
    let mut db = base();
    let producto = catalogo::ejecutar(
        &mut db,
        "productos:crear",
        json!({
            "nombre":"Paracetamol", "codigo_barras":"123", "categoria":"Analgésicos",
            "presentacion":"Caja", "precio_venta_centavos":2500, "stock_minimo":5
        }),
    )
    .unwrap();
    let proveedor = catalogo::ejecutar(
        &mut db,
        "proveedores:crear",
        json!({"nombre":"Distribuidora"}),
    )
    .unwrap();
    let linea = |referencia: &str, caducidad: &str| {
        json!({
            "producto_id":producto["id"], "numero_lote":referencia, "fecha_caducidad":caducidad,
            "costo_unitario_centavos":1000, "cantidad":3
        })
    };
    let recepcion = |lineas: Vec<Value>| {
        json!({
            "proveedor_id":proveedor["id"], "fecha_llegada":db::hoy(), "lineas":lineas
        })
    };
    let invalida = recepcion(vec![linea("A", "2099-01-01"), linea("X", "2000-01-01")]);
    assert!(inventario::ejecutar(&mut db, "entradas:crear-multiple", invalida).is_err());
    assert_eq!(
        inventario::ejecutar(&mut db, "entradas:listar", Value::Null).unwrap(),
        json!([])
    );
    inventario::ejecutar(
        &mut db,
        "entradas:crear-multiple",
        recepcion(vec![linea("A", "2099-01-01"), linea("B", "2099-02-01")]),
    )
    .unwrap();
    caja::ejecutar(&mut db, "caja:abrir", json!(10000)).unwrap();

    let venta = |cantidad| {
        json!({
            "articulos":[{"producto_id":producto["id"], "cantidad":cantidad}],
            "metodo_pago":"efectivo", "monto_recibido_centavos":20000
        })
    };
    assert!(ventas::ejecutar(&mut db, "ventas:crear", venta(7)).is_err());
    assert_eq!(
        ventas::ejecutar(&mut db, "ventas:listar", Value::Null).unwrap(),
        json!([])
    );
    let venta_registrada = ventas::ejecutar(&mut db, "ventas:crear", venta(4)).unwrap();
    let detalle =
        ventas::ejecutar(&mut db, "ventas:detalle", venta_registrada["id"].clone()).unwrap();
    assert_eq!(detalle[0]["cantidad_lote"], 3);
    assert_eq!(detalle[1]["cantidad_lote"], 1);
    assert_eq!(
        consultas::ejecutar(&db, "busqueda:global", json!("Para")).unwrap()[0]["stock_actual"],
        2
    );
    assert_eq!(
        consultas::ejecutar(&db, "dashboard:alertas", Value::Null).unwrap()[0]["tipo"],
        "stock_bajo"
    );
    assert_eq!(
        consultas::ejecutar(&db, "dashboard:resumen", Value::Null).unwrap()["ventas_hoy_centavos"],
        10000
    );
    assert_eq!(
        consultas::ejecutar(
            &db,
            "reportes:resumen",
            json!({"desde":db::hoy(), "hasta":db::hoy()})
        )
        .unwrap()["ventas"]["cantidad"],
        1
    );
    caja::ejecutar(
        &mut db,
        "caja:cerrar",
        json!({"efectivo_contado_centavos":19500}),
    )
    .unwrap();
    assert_eq!(
        caja::ejecutar(&mut db, "caja:historial", Value::Null).unwrap()[0]["diferencia_centavos"],
        -500
    );
    ventas::ejecutar(&mut db, "ventas:cancelar", venta_registrada["id"].clone()).unwrap();
    assert_eq!(
        ventas::ejecutar(&mut db, "ventas:productos", json!("Para")).unwrap()[0]["stock_actual"],
        6
    );
}

#[test]
fn respalda_y_recupera_datos_confirmados_en_wal() {
    let dir = tempfile::tempdir().unwrap();
    let activa = dir.path().join("activa.db");
    let respaldo = dir.path().join("respaldo.db");
    let mut db = db::abrir(&activa).unwrap();
    db.execute("INSERT INTO proveedores (nombre) VALUES ('Primero')", [])
        .unwrap();
    db::guardar_respaldo(&db, &respaldo).unwrap();
    db.execute("INSERT INTO proveedores (nombre) VALUES ('Segundo')", [])
        .unwrap();
    let copia = db::abrir_respaldo(&respaldo).unwrap();
    db::copiar(&copia, &mut db).unwrap();
    let filas = db::filas(&db, "SELECT nombre FROM proveedores", []).unwrap();
    assert_eq!(filas, vec![json!({"nombre":"Primero"})]);
    let ajeno = dir.path().join("otro.db");
    Connection::open(&ajeno)
        .unwrap()
        .execute("CREATE TABLE dato (id)", [])
        .unwrap();
    assert!(db::abrir_respaldo(&ajeno).is_err());
}

#[test]
fn importa_columnas_anteriores_sin_cambiar_el_archivo_original() {
    let dir = tempfile::tempdir().unwrap();
    let anterior = dir.path().join("electron.db");
    let original = db::abrir(&anterior).unwrap();
    original
        .execute_batch(
            "INSERT INTO proveedores (nombre) VALUES ('Distribuidora');
         ALTER TABLE proveedores DROP COLUMN direccion;
         ALTER TABLE movimientos DROP COLUMN cancelado;
         ALTER TABLE lotes DROP COLUMN fecha_llegada;",
        )
        .unwrap();
    let copia = db::abrir_respaldo(&anterior).unwrap();
    assert_eq!(
        db::fila(&copia, "SELECT nombre, direccion FROM proveedores", []).unwrap(),
        json!({"nombre":"Distribuidora", "direccion":null})
    );
    assert!(original
        .prepare("SELECT direccion FROM proveedores")
        .is_err());
    assert!(copia.prepare("SELECT cancelado FROM movimientos").is_ok());
    assert!(copia.prepare("SELECT fecha_llegada FROM lotes").is_ok());
}

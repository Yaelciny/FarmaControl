use crate::db::{datos, Result};
use rusqlite::{params, Connection};
use scrypt::{scrypt, Params};
use serde::Deserialize;
use serde_json::{json, Value};
use subtle::ConstantTimeEq;

fn validar(password: &str) -> Result<()> {
    if password.encode_utf16().count() < 6 {
        return Err("La contraseña debe tener al menos 6 caracteres".into());
    }
    Ok(())
}

fn derivar(password: &str, salt: &str) -> Result<[u8; 64]> {
    let mut hash = [0; 64];
    // Node scryptSync usaba N=16384, r=8, p=1 y el salt hexadecimal como texto.
    let parametros =
        Params::new(14, 8, 1, hash.len()).map_err(|_| "Parámetros de acceso inválidos")?;
    scrypt(password.as_bytes(), salt.as_bytes(), &parametros, &mut hash)
        .map_err(|_| "No se pudo verificar la contraseña")?;
    Ok(hash)
}

fn guardar(db: &Connection, password: &str) -> Result<()> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| "No se pudo preparar la contraseña")?;
    let salt = hex::encode(bytes);
    let hash = hex::encode(derivar(password, &salt)?);
    db.execute(
        "UPDATE usuarios SET password_hash = ?, password_salt = ? WHERE id = 1",
        params![hash, salt],
    )?;
    Ok(())
}

#[derive(Deserialize)]
struct Cambio {
    actual: String,
    nueva: String,
}

pub fn ejecutar(db: &Connection, operacion: &str, valor: Value) -> Result<Value> {
    let (hash, salt): (Option<String>, Option<String>) = db.query_row(
        "SELECT password_hash, password_salt FROM usuarios WHERE id = 1",
        [],
        |fila| Ok((fila.get(0)?, fila.get(1)?)),
    )?;
    let configurada = hash.as_ref().is_some_and(|hash| !hash.is_empty());
    let verificar = |password: &str| -> Result<()> {
        validar(password)?;
        let (Some(hash), Some(salt)) = (&hash, &salt) else {
            return Err("Primero configura la contraseña inicial".into());
        };
        let esperado = hex::decode(hash)?;
        if !bool::from(esperado.as_slice().ct_eq(&derivar(password, salt)?)) {
            return Err("La contraseña es incorrecta".into());
        }
        Ok(())
    };
    match operacion {
        "auth:estado" => Ok(json!({"configurada": configurada})),
        "auth:configurar" => {
            let password: String = datos(valor)?;
            validar(&password)?;
            if configurada {
                return Err("La contraseña inicial ya fue configurada".into());
            }
            guardar(db, &password)?;
            Ok(json!({"configurada": true}))
        }
        "auth:iniciar" => {
            verificar(&datos::<String>(valor)?)?;
            Ok(json!({"autenticado": true}))
        }
        "auth:cambiar" => {
            let cambio: Cambio = datos(valor)?;
            validar(&cambio.nueva)?;
            verificar(&cambio.actual)?;
            guardar(db, &cambio.nueva)?;
            Ok(json!({"cambiada": true}))
        }
        _ => Err("Operación de acceso no disponible".into()),
    }
}

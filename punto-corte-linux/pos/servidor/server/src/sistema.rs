//! Bitácora de cambios, conflictos de sincronización y respaldos (solo administrador).

use crate::auth::Claims;
use crate::comun::{exigir_rol, ApiError, Estado, Resultado};
use crate::entidad::Entidad;
use axum::extract::{Path, Query, State};
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::path::PathBuf;

// ---------------------------------------------------------------- bitácora

#[derive(Deserialize, Default)]
pub struct FiltroBitacora {
    pub usuario_id: Option<i32>,
    pub tabla: Option<String>,
    pub registro_id: Option<String>,
    pub desde: Option<String>,
    pub hasta: Option<String>,
    pub origen: Option<String>,
    pub limite: Option<i64>,
}

// GET /api/bitacora?usuario_id=&tabla=&registro_id=&desde=AAAA-MM-DD&hasta=AAAA-MM-DD&origen=&limite=
pub async fn listar_bitacora(State(st): State<Estado>, Extension(claims): Extension<Claims>, Query(f): Query<FiltroBitacora>) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &[])?;
    let filas = sqlx::query(
        "SELECT b.id, to_char(b.hora_real AT TIME ZONE current_setting('TimeZone'), 'YYYY-MM-DD HH24:MI:SS') AS hora_real,
                to_char(b.hora AT TIME ZONE current_setting('TimeZone'), 'YYYY-MM-DD HH24:MI:SS') AS hora,
                b.usuario_id, COALESCE(b.usuario, 'Sistema') AS usuario, b.origen, b.tabla, b.registro_id, b.accion, b.cambios
         FROM bitacora b
         WHERE ($1::int IS NULL OR b.usuario_id = $1)
           AND ($2::text IS NULL OR b.tabla = $2)
           AND ($3::text IS NULL OR b.registro_id = $3)
           AND ($4::date IS NULL OR b.hora_real >= $4::date)
           AND ($5::date IS NULL OR b.hora_real < $5::date + 1)
           AND ($6::text IS NULL OR b.origen = $6)
         ORDER BY b.hora_real DESC, b.id DESC
         LIMIT $7",
    )
    .bind(f.usuario_id)
    .bind(f.tabla.filter(|t| !t.is_empty()))
    .bind(f.registro_id.filter(|t| !t.is_empty()))
    .bind(f.desde.filter(|t| !t.is_empty()))
    .bind(f.hasta.filter(|t| !t.is_empty()))
    .bind(f.origen.filter(|t| !t.is_empty()))
    .bind(f.limite.unwrap_or(300).clamp(1, 2000))
    .fetch_all(&st.pool)
    .await?;
    let usuarios: Vec<Value> = sqlx::query("SELECT id, nombre FROM usuarios ORDER BY nombre")
        .fetch_all(&st.pool)
        .await?
        .iter()
        .map(|r| json!({ "id": r.get::<i32, _>("id"), "nombre": r.get::<String, _>("nombre") }))
        .collect();
    Ok(Json(json!({
        "usuarios": usuarios,
        "registros": filas.iter().map(|r| json!({
            "id": r.get::<i64, _>("id"), "hora_real": r.get::<String, _>("hora_real"), "hora": r.get::<String, _>("hora"),
            "usuario_id": r.get::<Option<i32>, _>("usuario_id"), "usuario": r.get::<String, _>("usuario"),
            "origen": r.get::<String, _>("origen"), "tabla": r.get::<String, _>("tabla"),
            "registro_id": r.get::<Option<String>, _>("registro_id"), "accion": r.get::<String, _>("accion"),
            "cambios": r.get::<Value, _>("cambios"),
        })).collect::<Vec<_>>(),
    })))
}

// ---------------------------------------------------------------- conflictos

fn entidad_de(tabla: &str) -> Option<&'static Entidad> {
    match tabla {
        "tickets" => Some(&crate::tickets::TICKETS),
        "materiales" => Some(&crate::catalogo::MATERIALES),
        "productos" => Some(&crate::catalogo::INVENTARIO),
        "proveedores_costos" => Some(&crate::catalogo::PROVEEDORES),
        "compras_faltantes" => Some(&crate::movimientos::COMPRAS),
        "gastos_consumos" => Some(&crate::movimientos::GASTOS),
        _ => None,
    }
}

// GET /api/conflictos
pub async fn listar_conflictos(State(st): State<Estado>, Extension(claims): Extension<Claims>) -> Resultado<Json<Vec<Value>>> {
    exigir_rol(&claims.roles, &["vendedor"])?;
    let filas = sqlx::query(
        "SELECT c.id, c.tabla, c.registro_id, c.campo, c.valor_servidor, c.valor_dispositivo, COALESCE(c.usuario, '') AS usuario,
                to_char(c.hora_real, 'YYYY-MM-DD HH24:MI') AS hora_real, to_char(c.creado_en, 'YYYY-MM-DD HH24:MI') AS creado_en,
                CASE WHEN c.tabla = 'tickets' THEN (SELECT folio FROM tickets t WHERE t.id = c.registro_id) END AS folio
         FROM conflictos c WHERE c.estado = 'pendiente' ORDER BY c.id DESC",
    )
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(
        filas
            .iter()
            .map(|r| {
                json!({
                    "id": r.get::<i32, _>("id"), "tabla": r.get::<String, _>("tabla"), "registro_id": r.get::<i32, _>("registro_id"),
                    "campo": r.get::<String, _>("campo"), "valor_servidor": r.get::<Option<Value>, _>("valor_servidor"),
                    "valor_dispositivo": r.get::<Option<Value>, _>("valor_dispositivo"), "usuario": r.get::<String, _>("usuario"),
                    "hora_real": r.get::<Option<String>, _>("hora_real"), "creado_en": r.get::<Option<String>, _>("creado_en"),
                    "folio": r.get::<Option<String>, _>("folio"),
                })
            })
            .collect(),
    ))
}

// POST /api/conflictos/:id/resolver  { usar: "servidor" | "dispositivo" }
pub async fn resolver_conflicto(
    State(st): State<Estado>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<i32>,
    Json(c): Json<Value>,
) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &["vendedor"])?;
    let usar = c.get("usar").and_then(|v| v.as_str()).unwrap_or("servidor");
    let r = sqlx::query("SELECT tabla, registro_id, campo, valor_dispositivo FROM conflictos WHERE id = $1 AND estado = 'pendiente'")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("El conflicto ya se resolvió"))?;
    if usar == "dispositivo" {
        let tabla: String = r.get("tabla");
        let entidad = entidad_de(&tabla).ok_or_else(|| ApiError::solicitud("Tipo de registro no reconocido"))?;
        let mut cambio = serde_json::Map::new();
        cambio.insert(r.get("campo"), r.get::<Option<Value>, _>("valor_dispositivo").unwrap_or(Value::Null));
        entidad.actualizar(&st.pool, r.get("registro_id"), &Value::Object(cambio), &[]).await?;
        if tabla == "tickets" {
            crate::placas::recalcular_reservas_ticket(&st.pool, r.get("registro_id")).await?;
        }
    }
    sqlx::query("UPDATE conflictos SET estado = $2, resuelto_por = $3, resuelto_en = now() WHERE id = $1")
        .bind(id)
        .bind(if usar == "dispositivo" { "dispositivo" } else { "servidor" })
        .bind(&claims.nombre)
        .execute(&st.pool)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------------------------------------------------------------- respaldos

const CAPAS: &[&str] = &["diario", "semanal", "mensual", "anual", "manual", "antes-de-actualizar", "antes-de-restaurar"];

fn carpeta_bd() -> Resultado<PathBuf> {
    std::env::var("BD_DIR")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| ApiError::interno("Falta BD_DIR en el .env (se escribe al iniciar el POS)"))
}

// GET /api/respaldos
pub async fn listar_respaldos(Extension(claims): Extension<Claims>) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &[])?;
    let base = carpeta_bd()?.join("respaldos");
    let mut lista = Vec::new();
    for capa in CAPAS {
        let Ok(dir) = std::fs::read_dir(base.join(capa)) else { continue };
        for e in dir.flatten() {
            let nombre = e.file_name().to_string_lossy().to_string();
            if !nombre.ends_with(".dump") {
                continue;
            }
            let meta = e.metadata().ok();
            // El nombre lleva la fecha (AAAA-MM-DD_HHMM.dump); si no, la fecha del archivo.
            let base = nombre.trim_end_matches(".dump");
            let fecha = chrono::NaiveDateTime::parse_from_str(base, "%Y-%m-%d_%H%M")
                .map(|f| f.format("%Y-%m-%d %H:%M").to_string())
                .ok()
                .or_else(|| {
                    meta.as_ref()
                        .and_then(|m| m.modified().ok())
                        .map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d %H:%M").to_string())
                })
                .unwrap_or_default();
            lista.push(json!({
                "capa": capa, "archivo": format!("{capa}/{nombre}"), "nombre": nombre,
                "tamano_kb": meta.map(|m| (m.len() as f64 / 1024.0).round()).unwrap_or(0.0), "fecha": fecha,
            }));
        }
    }
    lista.sort_by(|a, b| b["fecha"].as_str().cmp(&a["fecha"].as_str()));
    let estado = std::fs::read_to_string(base.join("estado.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .unwrap_or(json!({}));
    Ok(Json(json!({ "respaldos": lista, "estado": estado, "carpeta": base.display().to_string() })))
}

async fn ejecutar_script(script: &str, args: &[&str]) -> Resultado<String> {
    let salida = tokio::time::timeout(
        std::time::Duration::from_secs(900),
        crate::proceso::script(&carpeta_bd()?, script).args(args).output(),
    )
    .await
    .map_err(|_| ApiError::interno("El respaldo tardó demasiado"))?
    .map_err(|e| ApiError::interno(format!("No se pudo ejecutar {script}: {e}")))?;
    let texto = format!("{}{}", String::from_utf8_lossy(&salida.stdout), String::from_utf8_lossy(&salida.stderr));
    if salida.status.success() {
        Ok(texto)
    } else {
        Err(ApiError::interno(format!("Falló {script}:\n{}", texto.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"))))
    }
}

// POST /api/respaldos/ahora
pub async fn respaldar_ahora(Extension(claims): Extension<Claims>) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &[])?;
    let salida = ejecutar_script("respaldo-auto.fish", &["manual"]).await?;
    Ok(Json(json!({ "ok": true, "salida": salida })))
}

// POST /api/respaldos/restaurar  { archivo: "diario/2026-12-09_2330.dump" }
pub async fn restaurar(Extension(claims): Extension<Claims>, Json(c): Json<Value>) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &[])?;
    let archivo = c.get("archivo").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let valido = archivo.ends_with(".dump")
        && !archivo.contains("..")
        && CAPAS.iter().any(|capa| archivo.starts_with(&format!("{capa}/")))
        && archivo.matches('/').count() == 1;
    if !valido {
        return Err(ApiError::solicitud("Respaldo no válido"));
    }
    let ruta = carpeta_bd()?.join("respaldos").join(&archivo);
    if !ruta.is_file() {
        return Err(ApiError::no_encontrado("Ese respaldo ya no existe"));
    }
    // En Windows, PowerShell tomaría «--si» como opción: ahí se confirma con «SI».
    let confirmar = if cfg!(windows) { "SI" } else { "--si" };
    let salida = ejecutar_script("restaurar.fish", &[&ruta.to_string_lossy(), confirmar]).await?;
    Ok(Json(json!({ "ok": true, "salida": salida })))
}

// ---------------------------------------------------------------- máquinas

const TIPOS_MAQUINA: &[&str] = &["CO2", "Fibra / MOPA", "Láser de metal", "CNC", "Diodo", "Otro"];

fn nombre_normal(n: &str) -> String {
    n.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn error_repetida(e: sqlx::Error) -> ApiError {
    match &e {
        sqlx::Error::Database(d) if d.code().as_deref() == Some("23505") => ApiError::solicitud("Ya existe una máquina con ese nombre (no se repiten, aunque cambien mayúsculas o espacios)."),
        _ => e.into(),
    }
}

// GET /api/maquinas
pub async fn listar_maquinas(State(st): State<Estado>) -> Resultado<Json<Value>> {
    let filas = sqlx::query("SELECT id, nombre, tipo, COALESCE(notas, '') AS notas, activo FROM maquinas ORDER BY activo DESC, nombre")
        .fetch_all(&st.pool)
        .await?;
    Ok(Json(json!({
        "tipos": TIPOS_MAQUINA,
        "maquinas": filas.iter().map(|r| json!({
            "id": r.get::<i32, _>("id"), "nombre": r.get::<String, _>("nombre"), "tipo": r.get::<String, _>("tipo"),
            "notas": r.get::<String, _>("notas"), "activo": r.get::<bool, _>("activo"),
        })).collect::<Vec<_>>(),
    })))
}

// POST /api/maquinas  { nombre, tipo, notas }
pub async fn crear_maquina(State(st): State<Estado>, Extension(claims): Extension<Claims>, Json(c): Json<Value>) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &[])?;
    let nombre = nombre_normal(c.get("nombre").and_then(|v| v.as_str()).unwrap_or(""));
    if nombre.is_empty() {
        return Err(ApiError::solicitud("Escribe el nombre de la máquina"));
    }
    let tipo = c.get("tipo").and_then(|v| v.as_str()).unwrap_or("CO2").trim().to_string();
    let id: i32 = sqlx::query_scalar("INSERT INTO maquinas (nombre, tipo, notas) VALUES ($1, $2, $3) RETURNING id")
        .bind(&nombre)
        .bind(&tipo)
        .bind(c.get("notas").and_then(|v| v.as_str()).unwrap_or(""))
        .fetch_one(&st.pool)
        .await
        .map_err(error_repetida)?;
    Ok(Json(json!({ "id": id, "nombre": nombre, "tipo": tipo, "activo": true })))
}

// PATCH /api/maquinas/:id  { nombre, tipo, notas, activo }
pub async fn actualizar_maquina(
    State(st): State<Estado>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<i32>,
    Json(c): Json<Value>,
) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &[])?;
    if let Some(n) = c.get("nombre").and_then(|v| v.as_str()) {
        let n = nombre_normal(n);
        if n.is_empty() {
            return Err(ApiError::solicitud("El nombre no puede quedar vacío"));
        }
        sqlx::query("UPDATE maquinas SET nombre = $2 WHERE id = $1").bind(id).bind(n).execute(&st.pool).await.map_err(error_repetida)?;
    }
    if let Some(t) = c.get("tipo").and_then(|v| v.as_str()) {
        sqlx::query("UPDATE maquinas SET tipo = $2 WHERE id = $1").bind(id).bind(t.trim()).execute(&st.pool).await?;
    }
    if let Some(t) = c.get("notas").and_then(|v| v.as_str()) {
        sqlx::query("UPDATE maquinas SET notas = $2 WHERE id = $1").bind(id).bind(t).execute(&st.pool).await?;
    }
    if let Some(a) = c.get("activo").and_then(|v| v.as_bool()) {
        sqlx::query("UPDATE maquinas SET activo = $2 WHERE id = $1").bind(id).bind(a).execute(&st.pool).await?;
    }
    Ok(Json(json!({ "ok": true })))
}


/// Manda un archivo como descarga (sin cargarlo entero en memoria).
async fn mandar_archivo(ruta: PathBuf, nombre: &str, tipo: &str) -> Resultado<axum::response::Response> {
    use axum::response::IntoResponse;
    let f = tokio::fs::File::open(&ruta).await.map_err(|_| ApiError::no_encontrado("No existe"))?;
    let largo = f.metadata().await.map(|m| m.len()).unwrap_or(0);
    let cuerpo = axum::body::Body::from_stream(tokio_util::io::ReaderStream::new(f));
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, tipo.to_string()),
            (axum::http::header::CONTENT_LENGTH, largo.to_string()),
            (axum::http::header::CONTENT_DISPOSITION, format!("attachment; filename=\"{nombre}\"")),
        ],
        cuerpo,
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct ArchivoRespaldo {
    archivo: String,
}

// GET /api/respaldos/descargar?archivo=manual/2026-12-11_1130.dump  (para pasar los datos a otro servidor)
pub async fn descargar_respaldo(Extension(claims): Extension<Claims>, Query(q): Query<ArchivoRespaldo>) -> Resultado<axum::response::Response> {
    exigir_rol(&claims.roles, &[])?;
    let a = q.archivo.trim();
    let valido = a.ends_with(".dump") && !a.contains("..") && CAPAS.iter().any(|c| a.starts_with(&format!("{c}/"))) && a.matches('/').count() == 1;
    if !valido {
        return Err(ApiError::solicitud("Respaldo no válido"));
    }
    let nombre = a.rsplit('/').next().unwrap_or("respaldo.dump").to_string();
    mandar_archivo(carpeta_bd()?.join("respaldos").join(a), &nombre, "application/octet-stream").await
}

// GET /api/respaldos/archivos.tar: la carpeta de archivos (tickets, imágenes, placas…) sin la bandeja,
// para pasar los datos a otro servidor.
pub async fn descargar_archivos(State(st): State<Estado>, Extension(claims): Extension<Claims>) -> Resultado<axum::response::Response> {
    exigir_rol(&claims.roles, &[])?;
    let origen = st.cfg.storage_dir.clone();
    let destino = std::env::temp_dir().join(format!("punto-corte-archivos-{}.tar", std::process::id()));
    let d2 = destino.clone();
    tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        let mut t = tar::Builder::new(std::fs::File::create(&d2)?);
        t.follow_symlinks(false);
        if let Ok(dir) = std::fs::read_dir(&origen) {
            for e in dir.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n == "bandeja" || n == "mudanza" {
                    continue;
                }
                let p = e.path();
                if p.is_dir() {
                    t.append_dir_all(&n, &p)?;
                } else if p.is_file() {
                    t.append_path_with_name(&p, &n)?;
                }
            }
        }
        t.finish()
    })
    .await
    .map_err(|e| ApiError::interno(e.to_string()))?
    .map_err(|e| ApiError::interno(format!("No se pudieron juntar los archivos: {e}")))?;
    let r = mandar_archivo(destino.clone(), "archivos.tar", "application/x-tar").await;
    // El archivo temporal se borra después de un rato (cuando ya se mandó).
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        let _ = tokio::fs::remove_file(destino).await;
    });
    r
}

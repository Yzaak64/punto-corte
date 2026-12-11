//! Estado compartido, errores y utilidades comunes del servidor.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub struct Estado {
    pub pool: PgPool,
    pub cfg: Arc<Config>,
}

pub struct Config {
    /// Carpeta raíz de archivos: aquí van tickets/, acomodos/ y bandeja/.
    pub storage_dir: PathBuf,
    /// Carpeta donde los scripts de TraceDraw dejan los SVG.
    pub bandeja_dir: PathBuf,
    /// Ruta al programa `nestbolt`.
    pub nestbolt_bin: PathBuf,
    pub jwt_secret: String,
    pub max_upload_mb: usize,
}

// ---------------------------------------------------------------- errores

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub mensaje: String,
}

impl ApiError {
    pub fn new(status: StatusCode, mensaje: impl Into<String>) -> Self {
        Self { status, mensaje: mensaje.into() }
    }
    pub fn solicitud(m: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, m)
    }
    pub fn no_encontrado(m: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, m)
    }
    pub fn interno(m: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, m)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if self.status.is_server_error() {
            eprintln!("[error {}] {}", self.status.as_u16(), self.mensaje);
        }
        (self.status, Json(json!({ "error": self.mensaje }))).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        match &e {
            sqlx::Error::RowNotFound => ApiError::no_encontrado("No encontrado"),
            sqlx::Error::Database(db) => {
                // Errores de datos (restricciones, triggers con RAISE) se muestran tal cual al usuario.
                let codigo = db.code().map(|c| c.to_string()).unwrap_or_default();
                if codigo.starts_with("23") || codigo.starts_with("22") || codigo == "P0001" {
                    ApiError::solicitud(db.message().to_string())
                } else {
                    ApiError::interno(e.to_string())
                }
            }
            _ => ApiError::interno(e.to_string()),
        }
    }
}

impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        ApiError::interno(format!("Archivo: {e}"))
    }
}

pub type Resultado<T> = Result<T, ApiError>;

// ---------------------------------------------------------------- JSON

pub fn como_f64(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse::<f64>().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

pub fn como_i64(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)),
        Value::String(s) => s.trim().parse::<f64>().ok().map(|f| f.round() as i64),
        _ => None,
    }
}

pub fn como_texto(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

pub fn como_bool(v: Option<&Value>) -> Option<bool> {
    match v? {
        Value::Bool(b) => Some(*b),
        Value::String(s) => Some(matches!(s.trim().to_lowercase().as_str(), "true" | "1" | "si" | "sí" | "on")),
        Value::Number(n) => Some(n.as_f64().unwrap_or(0.0) != 0.0),
        _ => None,
    }
}

/// Nombre seguro para carpetas y archivos (sin acentos ni símbolos).
pub fn slug(texto: &str) -> String {
    let mut s = String::new();
    for c in texto.trim().chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            c => c,
        };
        if c.is_ascii_alphanumeric() || c == '.' {
            s.push(c);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "sin-nombre".into()
    } else {
        s.chars().take(60).collect()
    }
}

pub async fn notificar(pool: &PgPool, tipo: &str, titulo: &str, mensaje: &str, ticket_id: Option<i32>) {
    let _ = sqlx::query("INSERT INTO notificaciones (tipo, titulo, mensaje, ticket_id) VALUES ($1, $2, $3, $4)")
        .bind(tipo)
        .bind(titulo)
        .bind(mensaje)
        .bind(ticket_id)
        .execute(pool)
        .await;
}

pub async fn config_valor(pool: &PgPool, clave: &str, por_defecto: &str) -> String {
    sqlx::query_scalar::<_, String>("SELECT valor FROM configuracion WHERE clave = $1")
        .bind(clave)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| por_defecto.to_string())
}

pub async fn config_f64(pool: &PgPool, clave: &str, por_defecto: f64) -> f64 {
    config_valor(pool, clave, &por_defecto.to_string()).await.trim().parse().unwrap_or(por_defecto)
}

// ---------------------------------------------------------------- contexto de la petición

/// Quién hace la petición y cuándo se hizo realmente (sin conexión, la hora del dispositivo).
/// Se pasa a Postgres en cada conexión que se toma del pool para que la bitácora lo registre.
#[derive(Clone, Default)]
pub struct Contexto {
    pub usuario_id: Option<i32>,
    pub usuario: String,
    pub hora_real: String,
    pub origen: String,
}

tokio::task_local! {
    pub static CONTEXTO: Contexto;
}

pub fn contexto_actual() -> Contexto {
    CONTEXTO.try_with(|c| c.clone()).unwrap_or_default()
}

/// Ejecuta `SET` de las variables de sesión que lee la bitácora (se llama al tomar una conexión).
pub async fn aplicar_contexto(conn: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    let c = contexto_actual();
    sqlx::query(
        "SELECT set_config('app.usuario_id', $1, false), set_config('app.usuario', $2, false),
                set_config('app.hora_real', $3, false), set_config('app.origen', $4, false)",
    )
    .bind(c.usuario_id.map(|i| i.to_string()).unwrap_or_default())
    .bind(&c.usuario)
    .bind(&c.hora_real)
    .bind(&c.origen)
    .execute(conn)
    .await?;
    Ok(())
}

/// Roles efectivos: un usuario puede tener varios (por ejemplo vendedor y diseñador).
pub fn tiene_rol(roles: &[String], buscados: &[&str]) -> bool {
    roles.iter().any(|r| r == "admin" || buscados.contains(&r.as_str()))
}

pub fn exigir_rol(roles: &[String], buscados: &[&str]) -> Resultado<()> {
    if tiene_rol(roles, buscados) {
        Ok(())
    } else {
        Err(ApiError::new(StatusCode::FORBIDDEN, "Tu usuario no tiene permiso para esta sección"))
    }
}

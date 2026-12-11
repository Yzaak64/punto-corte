//! Inicio de sesión, creación de usuarios y protección de las rutas con el token.

use crate::comun::{exigir_rol, ApiError, Contexto, Estado, Resultado, CONTEXTO};
use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use axum::Json;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: i32,
    pub email: String,
    pub nombre: String,
    pub rol: String,
    #[serde(default)]
    pub roles: Vec<String>,
    pub exp: usize,
}

#[derive(Deserialize)]
pub struct LoginReq {
    #[serde(alias = "usuario", alias = "username")]
    pub email: String,
    pub password: String,
}

fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| ApiError::interno(e.to_string()))
}

/// Roles efectivos del usuario: la lista `roles` más el rol principal.
fn roles_de(rol: &str, roles: &[String]) -> Vec<String> {
    let mut v: Vec<String> = roles.iter().map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).collect();
    if !rol.is_empty() && !v.iter().any(|r| r == rol) {
        v.insert(0, rol.to_string());
    }
    v
}

const ROLES_VALIDOS: &[&str] = &["admin", "vendedor", "operador", "disenador"];

fn validar_roles(roles: &[String]) -> Resultado<Vec<String>> {
    let mut v: Vec<String> = Vec::new();
    for r in roles {
        let r = r.trim().to_lowercase().replace('ñ', "n");
        if !ROLES_VALIDOS.contains(&r.as_str()) {
            return Err(ApiError::solicitud(format!("Rol no válido: {r}")));
        }
        if !v.contains(&r) {
            v.push(r);
        }
    }
    if v.is_empty() {
        return Err(ApiError::solicitud("Elige al menos un rol"));
    }
    Ok(v)
}

/// El rol principal (columna `rol`) es el de más permisos de la lista.
fn rol_principal(roles: &[String]) -> &'static str {
    for r in ROLES_VALIDOS {
        if roles.iter().any(|x| x == r) {
            return r;
        }
    }
    "vendedor"
}

// POST /api/auth/login
pub async fn login(State(st): State<Estado>, Json(req): Json<LoginReq>) -> Resultado<Json<Value>> {
    let fila = sqlx::query(
        "SELECT id, nombre, email, password_hash, rol::text AS rol, COALESCE(roles, '{}') AS roles, COALESCE(activo, TRUE) AS activo
         FROM usuarios WHERE lower(email) = lower($1)",
    )
    .bind(req.email.trim())
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "Correo o contraseña incorrectos"))?;

    if !fila.get::<bool, _>("activo") {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "Cuenta desactivada"));
    }

    let id: i32 = fila.get("id");
    let guardado: String = fila.get("password_hash");
    let valida = match PasswordHash::new(&guardado) {
        Ok(h) => Argon2::default().verify_password(req.password.as_bytes(), &h).is_ok(),
        Err(_) => {
            // Contraseña guardada en texto plano (primer acceso o cambiada con cambiar-clave.fish): se acepta y se cifra.
            let coincide = !guardado.is_empty() && guardado == req.password;
            if coincide {
                if let Ok(nuevo) = hash_password(&req.password) {
                    let _ = sqlx::query("UPDATE usuarios SET password_hash = $1 WHERE id = $2")
                        .bind(nuevo)
                        .bind(id)
                        .execute(&st.pool)
                        .await;
                }
            }
            coincide
        }
    };
    if !valida {
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "Correo o contraseña incorrectos"));
    }

    let nombre: String = fila.get("nombre");
    let rol: String = fila.get("rol");
    let roles = roles_de(&rol, &fila.get::<Vec<String>, _>("roles"));
    let email: String = fila.get("email");
    let exp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as usize + 30 * 24 * 3600;
    let claims = Claims { sub: id, email: email.clone(), nombre: nombre.clone(), rol: rol.clone(), roles: roles.clone(), exp };
    let token = encode(&Header::default(), &claims, &EncodingKey::from_secret(st.cfg.jwt_secret.as_bytes()))
        .map_err(|e| ApiError::interno(e.to_string()))?;

    Ok(Json(json!({ "token": token, "usuario_id": id, "nombre": nombre, "email": email, "rol": rol, "roles": roles })))
}

// GET /api/auth/yo — datos y roles actuales (la app lo usa al volver la conexión).
pub async fn yo(axum::Extension(claims): axum::Extension<Claims>) -> Json<Value> {
    Json(json!({ "usuario_id": claims.sub, "nombre": claims.nombre, "email": claims.email, "rol": claims.rol, "roles": claims.roles, "activo": true }))
}

// ---------------------------------------------------------------- usuarios (solo admin)

fn usuario_json(r: &sqlx::postgres::PgRow) -> Value {
    let rol: String = r.get("rol");
    json!({
        "id": r.get::<i32, _>("id"),
        "nombre": r.get::<String, _>("nombre"),
        "email": r.get::<String, _>("email"),
        "rol": rol.clone(),
        "roles": roles_de(&rol, &r.get::<Vec<String>, _>("roles")),
        "activo": r.get::<bool, _>("activo"),
    })
}

// GET /api/admin/usuarios
pub async fn listar_usuarios(State(st): State<Estado>, axum::Extension(claims): axum::Extension<Claims>) -> Resultado<Json<Vec<Value>>> {
    exigir_rol(&claims.roles, &[])?;
    let filas = sqlx::query("SELECT id, nombre, email, rol::text AS rol, COALESCE(roles, '{}') AS roles, COALESCE(activo, TRUE) AS activo FROM usuarios ORDER BY id")
        .fetch_all(&st.pool)
        .await?;
    Ok(Json(filas.iter().map(usuario_json).collect()))
}

#[derive(Deserialize)]
pub struct NuevoUsuario {
    pub nombre: String,
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub rol: Option<String>,
    #[serde(default)]
    pub roles: Vec<String>,
}

// POST /api/admin/usuarios
pub async fn crear_usuario(
    State(st): State<Estado>,
    axum::Extension(claims): axum::Extension<Claims>,
    Json(req): Json<NuevoUsuario>,
) -> Resultado<(StatusCode, Json<Value>)> {
    exigir_rol(&claims.roles, &[])?;
    if req.password.len() < 6 {
        return Err(ApiError::solicitud("La contraseña debe tener al menos 6 caracteres"));
    }
    let mut lista = req.roles.clone();
    if let Some(r) = &req.rol {
        lista.push(r.clone());
    }
    let roles = validar_roles(&lista)?;
    let hash = hash_password(&req.password)?;
    let fila = sqlx::query(
        "INSERT INTO usuarios (nombre, email, password_hash, rol, roles) VALUES ($1, $2, $3, $4::text::rol_usuario, $5)
         RETURNING id, nombre, email, rol::text AS rol, roles, activo",
    )
    .bind(req.nombre.trim())
    .bind(req.email.trim())
    .bind(hash)
    .bind(rol_principal(&roles))
    .bind(&roles)
    .fetch_one(&st.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(usuario_json(&fila))))
}

// PATCH /api/admin/usuarios/:id  { nombre, email, roles, activo, password }
pub async fn actualizar_usuario(
    State(st): State<Estado>,
    axum::Extension(claims): axum::Extension<Claims>,
    axum::extract::Path(id): axum::extract::Path<i32>,
    Json(c): Json<Value>,
) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &[])?;
    let mut tx = st.pool.begin().await?;
    if let Some(n) = c.get("nombre").and_then(|v| v.as_str()).filter(|v| !v.trim().is_empty()) {
        sqlx::query("UPDATE usuarios SET nombre = $2 WHERE id = $1").bind(id).bind(n.trim()).execute(&mut *tx).await?;
    }
    if let Some(e) = c.get("email").and_then(|v| v.as_str()).filter(|v| !v.trim().is_empty()) {
        sqlx::query("UPDATE usuarios SET email = $2 WHERE id = $1").bind(id).bind(e.trim()).execute(&mut *tx).await?;
    }
    if let Some(lista) = c.get("roles").and_then(|v| v.as_array()) {
        let roles = validar_roles(&lista.iter().filter_map(|r| r.as_str().map(String::from)).collect::<Vec<_>>())?;
        if id == claims.sub && !roles.iter().any(|r| r == "admin") {
            return Err(ApiError::solicitud("No puedes quitarte a ti mismo el rol de administrador"));
        }
        sqlx::query("UPDATE usuarios SET roles = $2, rol = $3::text::rol_usuario WHERE id = $1")
            .bind(id)
            .bind(&roles)
            .bind(rol_principal(&roles))
            .execute(&mut *tx)
            .await?;
    }
    if let Some(a) = c.get("activo").and_then(|v| v.as_bool()) {
        if id == claims.sub && !a {
            return Err(ApiError::solicitud("No puedes desactivar tu propio usuario"));
        }
        sqlx::query("UPDATE usuarios SET activo = $2 WHERE id = $1").bind(id).bind(a).execute(&mut *tx).await?;
    }
    if let Some(p) = c.get("password").and_then(|v| v.as_str()).filter(|v| !v.is_empty()) {
        if p.len() < 6 {
            return Err(ApiError::solicitud("La contraseña debe tener al menos 6 caracteres"));
        }
        sqlx::query("UPDATE usuarios SET password_hash = $2 WHERE id = $1").bind(id).bind(hash_password(p)?).execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE usuarios SET actualizado_en = now() WHERE id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    let fila = sqlx::query("SELECT id, nombre, email, rol::text AS rol, COALESCE(roles, '{}') AS roles, COALESCE(activo, TRUE) AS activo FROM usuarios WHERE id = $1")
        .bind(id)
        .fetch_one(&st.pool)
        .await?;
    Ok(Json(usuario_json(&fila)))
}

pub fn leer_token(st: &Estado, token: &str) -> Option<Claims> {
    decode::<Claims>(token, &DecodingKey::from_secret(st.cfg.jwt_secret.as_bytes()), &Validation::default())
        .ok()
        .map(|d| d.claims)
}

/// Exige un token válido en todas las rutas /api salvo el login y el health check.
/// El token va en `Authorization: Bearer ...`; para enlaces directos (descargas) se acepta `?token=`.
/// Los roles y si la cuenta sigue activa se leen de la base en cada petición: si el administrador
/// quita un rol o desactiva la cuenta, el cambio aplica de inmediato.
/// Si la petición viene de la cola sin conexión (`X-Op-Id`), se aplica una sola vez.
pub async fn requerir_sesion(State(st): State<Estado>, mut req: Request, next: Next) -> Result<Response, ApiError> {
    let token = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.to_string())
        .or_else(|| {
            req.uri().query().and_then(|q| {
                q.split('&').find_map(|par| par.strip_prefix("token=").map(|t| t.to_string()))
            })
        });
    let mut claims = token
        .as_deref()
        .and_then(|t| leer_token(&st, t))
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "Sesión expirada o no iniciada"))?;

    let actual = sqlx::query("SELECT nombre, rol::text AS rol, COALESCE(roles, '{}') AS roles, COALESCE(activo, TRUE) AS activo FROM usuarios WHERE id = $1")
        .bind(claims.sub)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "El usuario ya no existe"))?;
    if !actual.get::<bool, _>("activo") {
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "Cuenta desactivada"));
    }
    claims.rol = actual.get("rol");
    claims.roles = roles_de(&claims.rol, &actual.get::<Vec<String>, _>("roles"));
    claims.nombre = actual.get("nombre");

    // Se leen las cabeceras sin dejar prestado `req` durante las esperas (el cuerpo no es Sync).
    let (hora_real, origen, op_id) = {
        let texto_cabecera = |n: &str| req.headers().get(n).and_then(|v| v.to_str().ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let hora_real = texto_cabecera("x-hora-real")
            .filter(|h| chrono::DateTime::parse_from_rfc3339(h).is_ok())
            .unwrap_or_default();
        let origen = if texto_cabecera("x-origen").as_deref() == Some("sin_conexion") { "sin_conexion" } else { "en_linea" };
        let op_id = texto_cabecera("x-op-id").filter(|_| req.method() != axum::http::Method::GET);
        (hora_real, origen, op_id)
    };
    let contexto = Contexto { usuario_id: Some(claims.sub), usuario: claims.nombre.clone(), hora_real, origen: origen.into() };
    req.extensions_mut().insert(claims);

    // Operación de la cola que ya se aplicó antes: se devuelve la misma respuesta sin repetirla.
    if let Some(op) = &op_id {
        if let Some(r) = sqlx::query("SELECT estado, COALESCE(respuesta, '') AS respuesta FROM operaciones_sync WHERE op_id = $1")
            .bind(op)
            .fetch_optional(&st.pool)
            .await?
        {
            let estado = StatusCode::from_u16(r.get::<i32, _>("estado") as u16).unwrap_or(StatusCode::OK);
            let cuerpo: String = r.get("respuesta");
            return Ok(Response::builder()
                .status(estado)
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-op-repetida", "1")
                .body(axum::body::Body::from(cuerpo))
                .unwrap());
        }
    }

    let respuesta = CONTEXTO.scope(contexto, next.run(req)).await;

    if let Some(op) = op_id {
        if respuesta.status().is_success() {
            let (partes, cuerpo) = respuesta.into_parts();
            let bytes = axum::body::to_bytes(cuerpo, 8 * 1024 * 1024).await.unwrap_or_default();
            let _ = sqlx::query("INSERT INTO operaciones_sync (op_id, estado, respuesta) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
                .bind(&op)
                .bind(partes.status.as_u16() as i32)
                .bind(String::from_utf8_lossy(&bytes).to_string())
                .execute(&st.pool)
                .await;
            return Ok(Response::from_parts(partes, axum::body::Body::from(bytes)));
        }
    }
    Ok(respuesta)
}

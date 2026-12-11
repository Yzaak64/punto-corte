//! Archivos de cada ticket, guardados en carpetas y registrados en la base:
//!
//! tickets/T-0123_juan-perez/
//!   00_referencia/                 imágenes pegadas o subidas
//!   01_tentativo/                  propuestas v1, v2, v3…
//!   02_produccion/<material>/      acomodo completo por placa
//!   02_produccion/<material>/<operación>/   un archivo por operación (corte, grabado…)

use crate::comun::{como_f64, como_i64, como_texto, slug, ApiError, Estado, Resultado};
use crate::configuracion;
use axum::body::Body;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::path::PathBuf;

pub const ETAPAS: &[&str] = &["referencia", "tentativo", "produccion"];
const EXT_IMAGEN: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];
const EXT_DISENO: &[&str] = &["svg", "dxf", "cdr", "ai", "pdf", "eps", "tdraw", "lbrn", "lbrn2", "plt", "cmx"];

pub fn carpeta_etapa(etapa: &str) -> &'static str {
    match etapa {
        "referencia" => "00_referencia",
        "tentativo" => "01_tentativo",
        _ => "02_produccion",
    }
}

pub async fn crear_carpetas_ticket(st: &Estado, carpeta: &str) -> Resultado<()> {
    for sub in ["00_referencia", "01_tentativo", "02_produccion"] {
        tokio::fs::create_dir_all(st.cfg.storage_dir.join(carpeta).join(sub)).await?;
    }
    Ok(())
}

pub async fn carpeta_ticket(st: &Estado, ticket_id: i32) -> Resultado<String> {
    let r = sqlx::query("SELECT folio, cliente_nombre, carpeta FROM tickets WHERE id = $1")
        .bind(ticket_id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado(format!("Ticket #{ticket_id} no existe")))?;
    let carpeta: Option<String> = r.get("carpeta");
    let carpeta = match carpeta.filter(|c| !c.is_empty()) {
        Some(c) => c,
        None => {
            let c = format!("tickets/{}_{}", r.get::<String, _>("folio"), slug(&r.get::<String, _>("cliente_nombre")));
            sqlx::query("UPDATE tickets SET carpeta = $2 WHERE id = $1").bind(ticket_id).bind(&c).execute(&st.pool).await?;
            c
        }
    };
    crear_carpetas_ticket(st, &carpeta).await?;
    Ok(carpeta)
}

pub async fn nombre_material(st: &Estado, material_id: Option<i32>) -> Resultado<String> {
    Ok(match material_id {
        Some(id) => sqlx::query_scalar::<_, String>("SELECT nombre FROM materiales WHERE id = $1")
            .bind(id)
            .fetch_optional(&st.pool)
            .await?
            .unwrap_or_else(|| format!("material-{id}")),
        None => "sin-material".into(),
    })
}

fn tipo_mime(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

pub struct NuevoArchivo<'a> {
    pub ticket_id: i32,
    pub etapa: &'a str,
    pub nombre: &'a str,
    pub datos: &'a [u8],
    pub material_id: Option<i32>,
    pub operacion: Option<&'a str>,
    pub acomodo_id: Option<i32>,
    pub subido_por: Option<&'a str>,
}

/// Guarda el archivo en la carpeta que le toca, lo registra y, si es SVG de diseño, lo analiza.
pub async fn guardar(st: &Estado, n: NuevoArchivo<'_>) -> Resultado<Value> {
    if !ETAPAS.contains(&n.etapa) {
        return Err(ApiError::solicitud(format!("Etapa no válida: {}", n.etapa)));
    }
    let nombre_limpio = n.nombre.rsplit(['/', '\\']).next().unwrap_or("archivo").to_string();
    let ext = nombre_limpio.rsplit('.').next().filter(|e| *e != nombre_limpio).unwrap_or("").to_lowercase();
    if n.etapa == "referencia" && !EXT_IMAGEN.contains(&ext.as_str()) {
        return Err(ApiError::solicitud(format!("«{nombre_limpio}» no es una imagen")));
    }
    if !EXT_IMAGEN.contains(&ext.as_str()) && !EXT_DISENO.contains(&ext.as_str()) {
        return Err(ApiError::solicitud(format!("Tipo de archivo no permitido: .{ext}")));
    }

    let carpeta = carpeta_ticket(st, n.ticket_id).await?;
    let mut relativa = PathBuf::from(&carpeta).join(carpeta_etapa(n.etapa));
    let mut version: Option<i32> = None;
    let base = slug(nombre_limpio.trim_end_matches(&format!(".{ext}")));
    let nombre_disco = match n.etapa {
        "tentativo" => {
            let v: i32 = sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) + 1 FROM archivos_ticket WHERE ticket_id = $1 AND etapa = 'tentativo'")
                .bind(n.ticket_id)
                .fetch_one(&st.pool)
                .await?;
            version = Some(v);
            format!("v{v}_{base}.{ext}")
        }
        "produccion" => {
            relativa = relativa.join(slug(&nombre_material(st, n.material_id).await?));
            if let Some(op) = n.operacion.filter(|o| *o != "acomodo") {
                relativa = relativa.join(slug(op));
            }
            format!("{base}.{ext}")
        }
        _ => format!("{}_{base}.{ext}", chrono::Local::now().format("%Y%m%d-%H%M%S")),
    };
    tokio::fs::create_dir_all(st.cfg.storage_dir.join(&relativa)).await?;
    // No se pisa un archivo existente: se agrega un número.
    let mut destino = relativa.join(&nombre_disco);
    let mut k = 2;
    while tokio::fs::try_exists(st.cfg.storage_dir.join(&destino)).await.unwrap_or(false) {
        destino = relativa.join(format!("{}-{k}.{ext}", nombre_disco.trim_end_matches(&format!(".{ext}"))));
        k += 1;
    }
    let absoluta = st.cfg.storage_dir.join(&destino);
    tokio::fs::write(&absoluta, n.datos).await?;

    let hash = format!("{:x}", Sha256::digest(n.datos));
    let analisis = if ext == "svg" && n.etapa != "referencia" {
        let colores = configuracion::cargar_colores(&st.pool).await?;
        match geometria::analizar_svg(n.datos, &colores) {
            Ok(a) => {
                configuracion::aprender_colores(&st.pool, &a).await;
                serde_json::to_value(a).ok()
            }
            Err(_) => None,
        }
    } else {
        None
    };
    let tipo = if n.etapa == "referencia" { "referencia" } else { "diseno" };
    let id: i32 = sqlx::query_scalar(
        "INSERT INTO archivos_ticket (ticket_id, tipo, nombre_original, ruta_disco, extension, hash_sha256, etapa, version,
                                      material_id, operacion, ruta_relativa, mime, tamano_bytes, analisis, acomodo_id, subido_por)
         VALUES ($1, $2::text::tipo_archivo, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16) RETURNING id",
    )
    .bind(n.ticket_id)
    .bind(tipo)
    .bind(&nombre_limpio)
    .bind(absoluta.to_string_lossy().to_string())
    .bind(&ext)
    .bind(&hash)
    .bind(n.etapa)
    .bind(version)
    .bind(n.material_id)
    .bind(n.operacion)
    .bind(destino.to_string_lossy().to_string())
    .bind(tipo_mime(&ext))
    .bind(n.datos.len() as i64)
    .bind(&analisis)
    .bind(n.acomodo_id)
    .bind(n.subido_por)
    .fetch_one(&st.pool)
    .await?;

    Ok(json!({
        "id": id, "nombre": nombre_limpio, "etapa": n.etapa, "version": version, "material_id": n.material_id,
        "operacion": n.operacion, "ruta": destino.to_string_lossy(), "analisis": analisis,
    }))
}

// POST /api/tickets/:id/archivos  (multipart: etapa, material_id, operacion, archivos...)
pub async fn subir(
    State(st): State<Estado>,
    Path(ticket_id): Path<i32>,
    axum::Extension(claims): axum::Extension<crate::auth::Claims>,
    mut multipart: Multipart,
) -> Resultado<(StatusCode, Json<Value>)> {
    let mut etapa = String::from("referencia");
    let mut material_id: Option<i32> = None;
    let mut operacion: Option<String> = None;
    let mut archivos: Vec<(String, Vec<u8>)> = Vec::new();
    while let Some(campo) = multipart.next_field().await.map_err(|e| ApiError::solicitud(e.to_string()))? {
        let nombre_campo = campo.name().unwrap_or("").to_string();
        match (nombre_campo.as_str(), campo.file_name().map(|s| s.to_string())) {
            (_, Some(nombre)) => {
                let datos = campo.bytes().await.map_err(|e| ApiError::solicitud(e.to_string()))?;
                if datos.len() > st.cfg.max_upload_mb * 1024 * 1024 {
                    return Err(ApiError::solicitud(format!("«{nombre}» pasa de {} MB", st.cfg.max_upload_mb)));
                }
                archivos.push((nombre, datos.to_vec()));
            }
            ("etapa", None) => etapa = campo.text().await.unwrap_or_default().trim().to_string(),
            ("material_id", None) => material_id = campo.text().await.ok().and_then(|t| t.trim().parse().ok()),
            ("operacion", None) => operacion = campo.text().await.ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()),
            _ => {}
        }
    }
    if archivos.is_empty() {
        return Err(ApiError::solicitud("No llegó ningún archivo"));
    }
    let mut guardados = Vec::new();
    for (nombre, datos) in &archivos {
        guardados.push(
            guardar(
                &st,
                NuevoArchivo {
                    ticket_id,
                    etapa: &etapa,
                    nombre,
                    datos,
                    material_id,
                    operacion: operacion.as_deref(),
                    acomodo_id: None,
                    subido_por: Some(&claims.nombre),
                },
            )
            .await?,
        );
    }
    Ok((StatusCode::CREATED, Json(json!({ "archivos": guardados }))))
}

#[derive(Deserialize)]
pub struct OpcionesDescarga {
    #[serde(default)]
    pub inline: Option<String>,
}

// GET /api/archivos/:id/descargar[?inline=1]
pub async fn descargar(State(st): State<Estado>, Path(id): Path<i32>, Query(op): Query<OpcionesDescarga>) -> Resultado<Response> {
    let r = sqlx::query("SELECT nombre_original, ruta_disco, ruta_relativa, extension FROM archivos_ticket WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Archivo no encontrado"))?;
    let relativa: Option<String> = r.get("ruta_relativa");
    let ruta = relativa.map(|p| st.cfg.storage_dir.join(p)).unwrap_or_else(|| PathBuf::from(r.get::<String, _>("ruta_disco")));
    let datos = tokio::fs::read(&ruta).await.map_err(|_| ApiError::no_encontrado("El archivo ya no está en la carpeta"))?;
    let nombre: String = r.get("nombre_original");
    let ext: String = r.get("extension");
    let disposicion = if op.inline.is_some() { "inline" } else { "attachment" };
    let nombre_seguro: String = nombre.chars().filter(|c| *c != '"' && !c.is_control()).collect();
    Response::builder()
        .header(header::CONTENT_TYPE, tipo_mime(&ext.to_lowercase()))
        .header(header::CONTENT_DISPOSITION, format!("{disposicion}; filename=\"{nombre_seguro}\""))
        .header(header::CACHE_CONTROL, "private, max-age=3600")
        .body(Body::from(datos))
        .map_err(|e| ApiError::interno(e.to_string()))
}

// DELETE /api/archivos/:id  — se quita del ticket y el archivo pasa a la carpeta _papelera
pub async fn borrar(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    let r = sqlx::query("DELETE FROM archivos_ticket WHERE id = $1 RETURNING ruta_relativa, ruta_disco")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Archivo no encontrado"))?;
    let relativa: Option<String> = r.get("ruta_relativa");
    let origen = relativa.clone().map(|p| st.cfg.storage_dir.join(p)).unwrap_or_else(|| PathBuf::from(r.get::<String, _>("ruta_disco")));
    let papelera = st.cfg.storage_dir.join("_papelera");
    tokio::fs::create_dir_all(&papelera).await?;
    let nombre = origen.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| format!("archivo-{id}"));
    let _ = tokio::fs::rename(&origen, papelera.join(format!("{id}_{nombre}"))).await;
    Ok(StatusCode::NO_CONTENT)
}

// GET /api/archivos/:id/analisis  — medidas por color del SVG
pub async fn analisis(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    let r = sqlx::query("SELECT analisis, ruta_relativa, ruta_disco, extension FROM archivos_ticket WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Archivo no encontrado"))?;
    if r.get::<String, _>("extension").to_lowercase() != "svg" {
        return Err(ApiError::solicitud("Solo los SVG se pueden medir por color"));
    }
    let relativa: Option<String> = r.get("ruta_relativa");
    let ruta = relativa.map(|p| st.cfg.storage_dir.join(p)).unwrap_or_else(|| PathBuf::from(r.get::<String, _>("ruta_disco")));
    let datos = tokio::fs::read(&ruta).await?;
    let colores = configuracion::cargar_colores(&st.pool).await?;
    let a = geometria::analizar_svg(&datos, &colores).map_err(ApiError::solicitud)?;
    configuracion::aprender_colores(&st.pool, &a).await;
    let valor = serde_json::to_value(&a).map_err(|e| ApiError::interno(e.to_string()))?;
    sqlx::query("UPDATE archivos_ticket SET analisis = $2 WHERE id = $1").bind(id).bind(&valor).execute(&st.pool).await?;
    Ok(Json(valor))
}

// POST /api/cotizar  { archivo_id, material_id, calidad, copias }  → estimado de costo
pub async fn cotizar(State(st): State<Estado>, Json(c): Json<Value>) -> Resultado<Json<Value>> {
    let archivo_id = como_i64(c.get("archivo_id")).ok_or_else(|| ApiError::solicitud("Falta archivo_id"))? as i32;
    let Json(analisis_v) = analisis(State(st.clone()), Path(archivo_id)).await?;
    let a: geometria::Analisis = serde_json::from_value(analisis_v.clone()).map_err(|e| ApiError::interno(e.to_string()))?;
    let material_id = match como_i64(c.get("material_id")) {
        Some(m) => Some(m as i32),
        None => sqlx::query_scalar("SELECT material_id FROM archivos_ticket WHERE id = $1").bind(archivo_id).fetch_one(&st.pool).await?,
    };
    let calidad = como_texto(c.get("calidad")).unwrap_or_else(|| "normal".into());
    let copias = como_f64(c.get("copias")).unwrap_or(1.0);
    let estimado = configuracion::estimar(&st.pool, &a, material_id, &calidad, copias).await?;
    Ok(Json(json!({ "analisis": analisis_v, "estimado": estimado })))
}

// PATCH /api/archivos/:id  { material_id }  — a qué material del ticket corresponde el diseño
pub async fn actualizar(State(st): State<Estado>, Path(id): Path<i32>, Json(c): Json<Value>) -> Resultado<Json<Value>> {
    let material_id = como_i64(c.get("material_id")).map(|m| m as i32);
    let n = sqlx::query("UPDATE archivos_ticket SET material_id = $2 WHERE id = $1")
        .bind(id)
        .bind(material_id)
        .execute(&st.pool)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(ApiError::no_encontrado("Archivo no encontrado"));
    }
    Ok(Json(json!({ "id": id, "material_id": material_id })))
}

/// Carpeta de descargas del usuario que corre el servidor (Descargas, Downloads o la casa).
fn carpeta_descargas() -> PathBuf {
    let casa = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    for d in ["Descargas", "Downloads"] {
        if casa.join(d).is_dir() {
            return casa.join(d);
        }
    }
    casa
}

// POST /api/archivos/:id/a-descargas  — copia el archivo a la carpeta Descargas de esta computadora
// (la app de escritorio corre junto al servidor; así la descarga no depende del navegador).
pub async fn a_descargas(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    let r = sqlx::query("SELECT nombre_original, ruta_disco, ruta_relativa FROM archivos_ticket WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Archivo no encontrado"))?;
    let relativa: Option<String> = r.get("ruta_relativa");
    let origen = relativa.map(|p| st.cfg.storage_dir.join(p)).unwrap_or_else(|| PathBuf::from(r.get::<String, _>("ruta_disco")));
    if !origen.is_file() {
        return Err(ApiError::no_encontrado("El archivo ya no está en la carpeta"));
    }
    let nombre: String = r.get("nombre_original");
    let limpio: String = nombre.chars().map(|c| if c == '/' || c == '\\' || c.is_control() { '_' } else { c }).collect();
    let limpio = if limpio.trim().is_empty() { format!("archivo-{id}") } else { limpio };
    let carpeta = carpeta_descargas();
    let (base, ext) = match limpio.rsplit_once('.') {
        Some((b, e)) if !b.is_empty() => (b.to_string(), format!(".{e}")),
        _ => (limpio.clone(), String::new()),
    };
    let mut destino = carpeta.join(&limpio);
    let mut n = 1;
    while destino.exists() {
        n += 1;
        destino = carpeta.join(format!("{base} ({n}){ext}"));
    }
    tokio::fs::copy(&origen, &destino).await?;
    Ok(Json(json!({ "ruta": destino.to_string_lossy() })))
}

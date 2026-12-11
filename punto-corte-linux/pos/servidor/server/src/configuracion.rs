//! Configuración editable desde el POS: colores de operación, valores generales,
//! tarifas por material y calidades de grabado. También el estimado de costo (opción C).

use crate::comun::{como_f64, como_i64, como_texto, config_f64, config_valor, ApiError, Estado, Resultado};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use geometria::{Analisis, ColorOperacion, ConfigColores, Medida};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};

fn medida_de_texto(t: &str) -> Medida {
    match t {
        "longitud" => Medida::Longitud,
        "area" => Medida::Area,
        "marca_taller" => Medida::MarcaTaller,
        "marca_cliente" => Medida::MarcaCliente,
        "zona_cortada" => Medida::ZonaCortada,
        _ => Medida::Ignorar,
    }
}

pub async fn cargar_colores(pool: &PgPool) -> Resultado<ConfigColores> {
    let filas = sqlx::query(
        "SELECT hex, operacion, medida, separa_material, quitar_al_exportar FROM config_colores WHERE activo ORDER BY orden, id",
    )
    .fetch_all(pool)
    .await?;
    if filas.is_empty() {
        return Ok(ConfigColores::default());
    }
    let colores: Vec<ColorOperacion> = filas
        .iter()
        .map(|r| ColorOperacion {
            hex: r.get("hex"),
            operacion: r.get("operacion"),
            medida: medida_de_texto(&r.get::<String, _>("medida")),
            separa_material: r.get("separa_material"),
            quitar_al_exportar: r.get("quitar_al_exportar"),
        })
        .collect();
    // Los colores que TraceDraw dijo qué son mandan: van primero (mismo color = misma operación).
    let mut primero: Vec<ColorOperacion> = Vec::new();
    for (hex, op) in colores_tracedraw(pool).await {
        if let Some(base) = colores.iter().find(|c| c.operacion == op) {
            primero.push(ColorOperacion { hex, ..base.clone() });
        }
    }
    // Si TraceDraw ya mandó su tabla, esa es la única: del POS solo quedan la guía y la zona
    // cortada, que son las marcas de las plantillas de placa que hace el mismo POS.
    if primero.is_empty() {
        primero = colores;
    } else {
        primero.extend(colores.into_iter().filter(|c| c.operacion == "guia" || c.operacion == "zona_cortada"));
    }
    Ok(ConfigColores {
        colores: primero,
        tolerancia: config_valor(pool, "tolerancia_color", "6").await.parse().unwrap_or(6),
    })
}

/// Colores que llegaron etiquetados desde TraceDraw: {"#ed1b24": "corte", ...}.
pub async fn colores_tracedraw(pool: &PgPool) -> Vec<(String, String)> {
    let texto = config_valor(pool, "colores_tracedraw", "{}").await;
    let mapa: serde_json::Map<String, Value> = serde_json::from_str(&texto).unwrap_or_default();
    let mut v: Vec<(String, String)> = mapa
        .into_iter()
        .filter_map(|(k, val)| val.as_str().map(|o| (k.to_lowercase(), o.to_string())))
        .collect();
    v.sort();
    v
}

/// Guarda lo que trae un SVG etiquetado por TraceDraw. Un color que cambia de operación en
/// TraceDraw se actualiza aquí la próxima vez que llega.
pub async fn aprender_colores(pool: &PgPool, a: &Analisis) {
    if a.colores_tracedraw.is_empty() {
        return;
    }
    let mut mapa: serde_json::Map<String, Value> = serde_json::from_str(&config_valor(pool, "colores_tracedraw", "{}").await).unwrap_or_default();
    let mut cambio = false;
    for (hex, op) in &a.colores_tracedraw {
        if mapa.get(hex).and_then(|v| v.as_str()) != Some(op.as_str()) {
            mapa.insert(hex.clone(), Value::String(op.clone()));
            cambio = true;
        }
    }
    for hex in &a.colores_sin_operacion_tracedraw {
        if mapa.remove(hex).is_some() {
            cambio = true;
        }
    }
    if cambio {
        let _ = sqlx::query("INSERT INTO configuracion (clave, valor, descripcion) VALUES ('colores_tracedraw', $1, 'Colores que TraceDraw etiquetó (los aprende el POS)') ON CONFLICT (clave) DO UPDATE SET valor = EXCLUDED.valor")
            .bind(Value::Object(mapa).to_string())
            .execute(pool)
            .await;
    }
}

// GET /api/config  — todo lo configurable en una respuesta
pub async fn obtener_config(State(st): State<Estado>) -> Resultado<Json<Value>> {
    let colores: Vec<Value> = sqlx::query("SELECT to_jsonb(c) AS f FROM config_colores c ORDER BY orden, id")
        .fetch_all(&st.pool)
        .await?
        .iter()
        .map(|r| r.get("f"))
        .collect();
    let generales: Vec<Value> = sqlx::query("SELECT to_jsonb(c) AS f FROM configuracion c ORDER BY clave")
        .fetch_all(&st.pool)
        .await?
        .iter()
        .map(|r| r.get("f"))
        .collect();
    let tarifas: Vec<Value> = sqlx::query(
        "SELECT to_jsonb(t) || jsonb_build_object('material', m.nombre) AS f FROM tarifas_operacion t
         LEFT JOIN materiales m ON m.id = t.material_id ORDER BY m.nombre NULLS FIRST, t.operacion",
    )
    .fetch_all(&st.pool)
    .await?
    .iter()
    .map(|r| r.get("f"))
    .collect();
    let calidades: Vec<Value> = sqlx::query("SELECT to_jsonb(c) AS f FROM calidades_grabado c ORDER BY orden")
        .fetch_all(&st.pool)
        .await?
        .iter()
        .map(|r| r.get("f"))
        .collect();
    let tracedraw: Vec<Value> = colores_tracedraw(&st.pool).await.into_iter().map(|(h, o)| json!({"hex": h, "operacion": o})).collect();
    Ok(Json(json!({ "colores": colores, "generales": generales, "tarifas": tarifas, "calidades": calidades, "colores_tracedraw": tracedraw })))
}

fn hex_valido(h: &str) -> bool {
    h.len() == 7 && h.starts_with('#') && h[1..].chars().all(|c| c.is_ascii_hexdigit())
}

// PUT /api/config/colores  [{operacion, hex, etiqueta, medida, separa_material, quitar_al_exportar, orden, activo}]
pub async fn guardar_colores(State(st): State<Estado>, Json(lista): Json<Vec<Value>>) -> Resultado<Json<Value>> {
    let mut tx = st.pool.begin().await?;
    let mut usados: Vec<String> = Vec::new();
    for c in &lista {
        let operacion = como_texto(c.get("operacion")).unwrap_or_default();
        let hex = como_texto(c.get("hex")).unwrap_or_default().to_lowercase();
        if operacion.is_empty() || !hex_valido(&hex) {
            return Err(ApiError::solicitud(format!("Color inválido para «{operacion}»: usa el formato #rrggbb")));
        }
        let activo = c.get("activo").and_then(|v| v.as_bool()).unwrap_or(true);
        if activo {
            if usados.contains(&hex) {
                return Err(ApiError::solicitud(format!("El color {hex} está asignado a dos operaciones")));
            }
            usados.push(hex.clone());
        }
        let medida = como_texto(c.get("medida")).unwrap_or_else(|| "longitud".into());
        sqlx::query(
            "INSERT INTO config_colores (operacion, hex, etiqueta, medida, separa_material, quitar_al_exportar, orden, activo)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (operacion) DO UPDATE SET hex = EXCLUDED.hex, etiqueta = EXCLUDED.etiqueta, medida = EXCLUDED.medida,
                separa_material = EXCLUDED.separa_material, quitar_al_exportar = EXCLUDED.quitar_al_exportar,
                orden = EXCLUDED.orden, activo = EXCLUDED.activo",
        )
        .bind(&operacion)
        .bind(&hex)
        .bind(como_texto(c.get("etiqueta")).unwrap_or_else(|| operacion.clone()))
        .bind(&medida)
        .bind(c.get("separa_material").and_then(|v| v.as_bool()).unwrap_or(false))
        .bind(c.get("quitar_al_exportar").and_then(|v| v.as_bool()).unwrap_or(false))
        .bind(como_i64(c.get("orden")).unwrap_or(0) as i32)
        .bind(activo)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    obtener_config(State(st)).await
}

// PUT /api/config/generales  {clave: valor, ...}
pub async fn guardar_generales(State(st): State<Estado>, Json(mapa): Json<Value>) -> Resultado<Json<Value>> {
    let obj = mapa.as_object().cloned().unwrap_or_default();
    for (clave, valor) in obj {
        let texto = como_texto(Some(&valor)).unwrap_or_default();
        sqlx::query("INSERT INTO configuracion (clave, valor) VALUES ($1, $2) ON CONFLICT (clave) DO UPDATE SET valor = EXCLUDED.valor")
            .bind(&clave)
            .bind(texto)
            .execute(&st.pool)
            .await?;
    }
    obtener_config(State(st)).await
}

// PUT /api/config/tarifas  [{material_id|null, operacion, precio_unidad, minutos_unidad}]
pub async fn guardar_tarifas(State(st): State<Estado>, Json(lista): Json<Vec<Value>>) -> Resultado<Json<Value>> {
    let mut tx = st.pool.begin().await?;
    for t in &lista {
        let operacion = como_texto(t.get("operacion")).unwrap_or_default();
        if operacion.is_empty() {
            continue;
        }
        let material_id = como_i64(t.get("material_id")).map(|v| v as i32);
        sqlx::query("DELETE FROM tarifas_operacion WHERE COALESCE(material_id, 0) = COALESCE($1, 0) AND operacion = $2")
            .bind(material_id)
            .bind(&operacion)
            .execute(&mut *tx)
            .await?;
        if t.get("borrar").and_then(|b| b.as_bool()).unwrap_or(false) {
            continue;
        }
        sqlx::query("INSERT INTO tarifas_operacion (material_id, operacion, precio_unidad, minutos_unidad) VALUES ($1, $2, $3, $4)")
            .bind(material_id)
            .bind(&operacion)
            .bind(como_f64(t.get("precio_unidad")).unwrap_or(0.0))
            .bind(como_f64(t.get("minutos_unidad")).unwrap_or(0.0))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    obtener_config(State(st)).await
}

// PUT /api/config/calidades  [{clave, etiqueta, multiplicador, orden}]
pub async fn guardar_calidades(State(st): State<Estado>, Json(lista): Json<Vec<Value>>) -> Resultado<Json<Value>> {
    for c in &lista {
        let clave = como_texto(c.get("clave")).unwrap_or_default();
        if clave.is_empty() {
            continue;
        }
        sqlx::query(
            "INSERT INTO calidades_grabado (clave, etiqueta, multiplicador, orden) VALUES ($1, $2, $3, $4)
             ON CONFLICT (clave) DO UPDATE SET etiqueta = EXCLUDED.etiqueta, multiplicador = EXCLUDED.multiplicador, orden = EXCLUDED.orden",
        )
        .bind(&clave)
        .bind(como_texto(c.get("etiqueta")).unwrap_or_else(|| clave.clone()))
        .bind(como_f64(c.get("multiplicador")).unwrap_or(1.0))
        .bind(como_i64(c.get("orden")).unwrap_or(0) as i32)
        .execute(&st.pool)
        .await?;
    }
    obtener_config(State(st)).await
}

// ---------------------------------------------------------------- estimado de costo

struct Tarifa {
    precio: f64,
    minutos: f64,
}

async fn tarifa(pool: &PgPool, material_id: Option<i32>, operacion: &str) -> Resultado<Option<Tarifa>> {
    let r = sqlx::query(
        "SELECT precio_unidad::float8 AS p, minutos_unidad::float8 AS m FROM tarifas_operacion
         WHERE operacion = $2 AND (material_id = $1 OR material_id IS NULL)
         ORDER BY material_id NULLS LAST LIMIT 1",
    )
    .bind(material_id)
    .bind(operacion)
    .fetch_optional(pool)
    .await?;
    Ok(r.map(|r| Tarifa { precio: r.get("p"), minutos: r.get("m") }))
}

/// Calcula el estimado: material + operaciones (por cm o cm²) + calidad + cargo mínimo.
pub async fn estimar(pool: &PgPool, analisis: &Analisis, material_id: Option<i32>, calidad: &str, copias: f64) -> Resultado<Value> {
    let copias = copias.max(1.0);
    let multiplicador: f64 = sqlx::query_scalar("SELECT multiplicador::float8 FROM calidades_grabado WHERE clave = $1")
        .bind(calidad)
        .fetch_optional(pool)
        .await?
        .unwrap_or(1.0);

    let (costo_cm2, nombre_material) = match material_id {
        Some(id) => {
            let r = sqlx::query(
                "SELECT nombre, CASE WHEN COALESCE(ancho_cm,0) > 0 AND COALESCE(alto_cm,0) > 0
                    THEN (costo_placa / (ancho_cm * alto_cm) * COALESCE(NULLIF(factor_multiplicador, 0), 2))::float8 ELSE 0 END AS cm2
                 FROM materiales WHERE id = $1",
            )
            .bind(id)
            .fetch_optional(pool)
            .await?;
            r.map(|r| (r.get::<f64, _>("cm2"), Some(r.get::<String, _>("nombre")))).unwrap_or((0.0, None))
        }
        None => (0.0, None),
    };
    let area_cm2 = analisis.area_piezas_mm2 / 100.0 * copias;
    let costo_material = area_cm2 * costo_cm2;

    let mut lineas = Vec::new();
    let mut total_operaciones = 0.0;
    let mut minutos = 0.0;
    let mut sin_tarifa = Vec::new();
    for op in &analisis.operaciones {
        let (cantidad, unidad) = match op.medida {
            Some(Medida::Longitud) => (op.longitud_mm / 10.0 * copias, "cm"),
            Some(Medida::Area) => (op.area_mm2 / 100.0 * copias, "cm²"),
            _ => continue,
        };
        if cantidad <= 0.0 {
            continue;
        }
        let es_grabado = op.operacion.starts_with("grabado");
        let mult = if es_grabado { multiplicador } else { 1.0 };
        let t = tarifa(pool, material_id, &op.operacion).await?;
        if t.is_none() {
            sin_tarifa.push(op.operacion.clone());
        }
        let t = t.unwrap_or(Tarifa { precio: 0.0, minutos: 0.0 });
        let importe = cantidad * t.precio * mult;
        let min = cantidad * t.minutos * mult;
        total_operaciones += importe;
        minutos += min;
        lineas.push(json!({
            "operacion": op.operacion, "cantidad": (cantidad * 100.0).round() / 100.0, "unidad": unidad,
            "precio_unidad": t.precio, "multiplicador": mult, "importe": (importe * 100.0).round() / 100.0,
            "minutos": (min * 100.0).round() / 100.0,
        }));
    }

    let cobrar_tiempo = config_valor(pool, "cobrar_tiempo_laser", "false").await == "true";
    let costo_minuto = config_f64(pool, "costo_minuto_laser", 0.0).await;
    let costo_tiempo = if cobrar_tiempo { minutos * costo_minuto } else { 0.0 };
    let cargo_minimo = config_f64(pool, "cargo_minimo", 0.0).await;
    let subtotal = costo_material + total_operaciones + costo_tiempo;
    let total = subtotal.max(cargo_minimo);
    let r2 = |v: f64| (v * 100.0).round() / 100.0;

    Ok(json!({
        "material_id": material_id, "material": nombre_material, "copias": copias, "calidad": calidad,
        "area_material_cm2": r2(area_cm2), "costo_cm2": costo_cm2, "costo_material": r2(costo_material),
        "operaciones": lineas, "costo_operaciones": r2(total_operaciones),
        "minutos_estimados": r2(minutos), "costo_tiempo": r2(costo_tiempo),
        "cargo_minimo": cargo_minimo, "subtotal": r2(subtotal), "total_sugerido": r2(total),
        "operaciones_sin_tarifa": sin_tarifa,
        "advertencias": analisis.advertencias,
    }))
}

// GET /api/config/tarifas/sugerencias  — compara tiempos estimados contra reales (opción C)
pub async fn sugerencias_tarifas(State(st): State<Estado>) -> Resultado<Json<Value>> {
    let filas = sqlx::query(
        "SELECT a.material_id, m.nombre, COUNT(*) AS cortes,
                SUM(a.minutos_estimados)::float8 AS estimado, SUM(a.minutos_reales)::float8 AS real
         FROM acomodos a JOIN materiales m ON m.id = a.material_id
         WHERE a.estado = 'cortado' AND COALESCE(a.minutos_estimados, 0) > 0 AND COALESCE(a.minutos_reales, 0) > 0
         GROUP BY a.material_id, m.nombre ORDER BY m.nombre",
    )
    .fetch_all(&st.pool)
    .await?;
    let lista: Vec<Value> = filas
        .iter()
        .map(|r| {
            let est: f64 = r.get("estimado");
            let real: f64 = r.get("real");
            let factor = if est > 0.0 { real / est } else { 1.0 };
            let cortes: i64 = r.get("cortes");
            json!({
                "material_id": r.get::<i32, _>("material_id"), "material": r.get::<String, _>("nombre"),
                "cortes": cortes, "minutos_estimados": est, "minutos_reales": real,
                "factor": (factor * 1000.0).round() / 1000.0,
                "sugerencia": if cortes < 3 { "Faltan datos: se recomienda al menos 3 cortes".to_string() }
                    else if (factor - 1.0).abs() < 0.1 { "Las tarifas de este material van bien".to_string() }
                    else if factor > 1.0 { format!("Los cortes tardan {:.0}% más de lo estimado: sube tiempos y precios", (factor - 1.0) * 100.0) }
                    else { format!("Los cortes tardan {:.0}% menos de lo estimado: puedes bajar tiempos y precios", (1.0 - factor) * 100.0) },
            })
        })
        .collect();
    Ok(Json(json!(lista)))
}

// POST /api/config/tarifas/ajustar/:material_id  { factor }
pub async fn aplicar_ajuste_tarifas(State(st): State<Estado>, Path(material_id): Path<i32>, Json(c): Json<Value>) -> Resultado<StatusCode> {
    let factor = como_f64(c.get("factor")).unwrap_or(1.0);
    if !(0.2..=5.0).contains(&factor) {
        return Err(ApiError::solicitud("El factor debe estar entre 0.2 y 5"));
    }
    // Si el material no tiene tarifas propias, se copian las generales antes de ajustarlas.
    sqlx::query(
        "INSERT INTO tarifas_operacion (material_id, operacion, precio_unidad, minutos_unidad)
         SELECT $1, g.operacion, g.precio_unidad, g.minutos_unidad FROM tarifas_operacion g
         WHERE g.material_id IS NULL AND NOT EXISTS (SELECT 1 FROM tarifas_operacion t WHERE t.material_id = $1 AND t.operacion = g.operacion)",
    )
    .bind(material_id)
    .execute(&st.pool)
    .await?;
    sqlx::query("UPDATE tarifas_operacion SET precio_unidad = precio_unidad * $2, minutos_unidad = minutos_unidad * $2, actualizado_en = now() WHERE material_id = $1")
        .bind(material_id)
        .bind(factor)
        .execute(&st.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- logo de la empresa (para el ticket impreso)

const LOGOS: [(&str, &str); 4] = [("png", "image/png"), ("jpg", "image/jpeg"), ("webp", "image/webp"), ("svg", "image/svg+xml")];

fn carpeta_marca(st: &Estado) -> std::path::PathBuf {
    st.cfg.storage_dir.join("marca")
}

// GET /api/config/logo  → la imagen, o 404 si no hay
pub async fn logo(State(st): State<Estado>) -> Resultado<axum::response::Response> {
    for (ext, mime) in LOGOS {
        let ruta = carpeta_marca(&st).join(format!("logo.{ext}"));
        if let Ok(datos) = tokio::fs::read(&ruta).await {
            return axum::response::Response::builder()
                .header(axum::http::header::CONTENT_TYPE, mime)
                .header(axum::http::header::CACHE_CONTROL, "no-cache")
                .body(axum::body::Body::from(datos))
                .map_err(|e| ApiError::interno(e.to_string()));
        }
    }
    Err(ApiError::no_encontrado("Sin logo"))
}

// PUT /api/config/logo  (cuerpo: la imagen; Content-Type image/png|jpeg|webp|svg+xml)
pub async fn guardar_logo(State(st): State<Estado>, cabeceras: axum::http::HeaderMap, datos: axum::body::Bytes) -> Resultado<StatusCode> {
    let tipo = cabeceras.get(axum::http::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    let ext = LOGOS
        .iter()
        .find(|(_, m)| tipo.starts_with(m))
        .map(|(e, _)| *e)
        .ok_or_else(|| ApiError::solicitud("El logo debe ser PNG, JPG, WEBP o SVG"))?;
    if datos.is_empty() {
        return Err(ApiError::solicitud("La imagen está vacía"));
    }
    let carpeta = carpeta_marca(&st);
    tokio::fs::create_dir_all(&carpeta).await?;
    for (e, _) in LOGOS {
        let _ = tokio::fs::remove_file(carpeta.join(format!("logo.{e}"))).await;
    }
    tokio::fs::write(carpeta.join(format!("logo.{ext}")), &datos).await?;
    Ok(StatusCode::NO_CONTENT)
}

// DELETE /api/config/logo
pub async fn borrar_logo(State(st): State<Estado>) -> Resultado<StatusCode> {
    for (e, _) in LOGOS {
        let _ = tokio::fs::remove_file(carpeta_marca(&st).join(format!("logo.{e}"))).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

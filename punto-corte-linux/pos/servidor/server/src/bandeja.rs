//! Bandeja de TraceDraw: los scripts exportan el SVG a una carpeta y el POS lo recoge.
//!
//! Nombre del archivo que deja el script:
//!   <folio>__<accion>__<material>__<fecha>.svg
//!   accion = tentativo | acomodar ; material puede ir vacío en tentativo (o "m<id>").
//! En "acomodar" se manda la página completa: la plantilla de la placa (contorno gris
//! "pos-placa-…") con las piezas ya acomodadas en TraceDraw.
//! Si en el dibujo había objetos seleccionados, el script los marca con el nombre "pos-sel"
//! y aquí se conserva solo esa selección.

use crate::acomodo;
use crate::archivos::{self, NuevoArchivo};
use crate::comun::{como_i64, como_texto, ApiError, Estado, Resultado};
use crate::tickets;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use sqlx::Row;
use std::path::PathBuf;

pub const MARCA_SELECCION: &str = "pos-sel";

struct Entrada {
    folio: String,
    accion: String,
    material: String,
    placa: Option<i32>,
}

fn leer_nombre(nombre: &str) -> Option<Entrada> {
    let base = nombre.strip_suffix(".svg").or_else(|| nombre.strip_suffix(".SVG"))?;
    let partes: Vec<&str> = base.split("__").collect();
    if partes.len() < 2 {
        return None;
    }
    Some(Entrada {
        folio: partes[0].trim().to_string(),
        accion: partes[1].trim().to_lowercase(),
        material: partes.get(2).map(|m| m.replace('_', " ").trim().to_string()).unwrap_or_default(),
        placa: partes.iter().find_map(|p| p.strip_prefix("placa-").and_then(|n| n.parse().ok())),
    })
}

/// Deja solo los elementos marcados como selección (con sus grupos padres). Si no hay marca, no cambia nada.
pub fn filtrar_seleccion(svg: &str) -> String {
    let Ok(doc) = usvg::roxmltree::Document::parse(svg) else { return svg.to_string() };
    let empieza = |n: &usvg::roxmltree::Node, prefijos: &[&str]| {
        ["data-name", "id"].iter().any(|a| n.attribute(*a).map(|v| prefijos.iter().any(|p| v.starts_with(p))).unwrap_or(false))
    };
    if !doc.descendants().any(|n| empieza(&n, &[MARCA_SELECCION])) {
        return svg.to_string();
    }
    // Se queda lo seleccionado y, si viene, la plantilla de la placa.
    let marcado = |n: &usvg::roxmltree::Node| empieza(n, &[MARCA_SELECCION, "pos-placa", "pos-zona", "pos-nota", "pos-fondo"]);
    let raiz = doc.root_element();
    let mut quitar: Vec<std::ops::Range<usize>> = Vec::new();
    for n in raiz.descendants().filter(|n| n.is_element()) {
        if n == raiz || matches!(n.tag_name().name(), "defs" | "style" | "title" | "clipPath" | "mask" | "linearGradient" | "radialGradient" | "pattern") {
            continue;
        }
        let ancestro_marcado = n.ancestors().any(|a| marcado(&a));
        let descendiente_marcado = n.descendants().any(|d| marcado(&d));
        if ancestro_marcado || descendiente_marcado {
            continue;
        }
        // Solo se quitan los nodos más altos (si el padre ya se quita, este va incluido).
        let padre_se_quita = n
            .parent_element()
            .map(|p| p != raiz && !p.ancestors().any(|a| marcado(&a)) && !p.descendants().any(|d| marcado(&d)))
            .unwrap_or(false);
        if !padre_se_quita {
            quitar.push(n.range());
        }
    }
    quitar.sort_by_key(|r| r.start);
    let mut salida = String::with_capacity(svg.len());
    let mut pos = 0;
    for r in quitar {
        if r.start < pos {
            continue;
        }
        salida.push_str(&svg[pos..r.start]);
        pos = r.end;
    }
    salida.push_str(&svg[pos..]);
    salida
}

/// Quita la plantilla (contorno de la placa, zonas ya cortadas y nota) para quedarse con las piezas.
pub fn quitar_plantilla(svg: &str) -> String {
    let Ok(doc) = usvg::roxmltree::Document::parse(svg) else { return svg.to_string() };
    let es_plantilla = |n: &usvg::roxmltree::Node| {
        ["id", "data-name"].iter().any(|a| {
            n.attribute(*a).map(|v| v.starts_with("pos-placa") || v.starts_with("pos-zona") || v.starts_with("pos-nota") || v.starts_with("pos-fondo")).unwrap_or(false)
        })
    };
    let mut quitar: Vec<std::ops::Range<usize>> = doc
        .descendants()
        .filter(|n| n.is_element() && es_plantilla(n) && !n.ancestors().skip(1).any(|a| es_plantilla(&a)))
        .map(|n| n.range())
        .collect();
    quitar.sort_by_key(|r| r.start);
    let mut salida = String::with_capacity(svg.len());
    let mut pos = 0;
    for r in quitar {
        if r.start < pos {
            continue;
        }
        salida.push_str(&svg[pos..r.start]);
        pos = r.end;
    }
    salida.push_str(&svg[pos..]);
    salida
}

// GET /api/bandeja
pub async fn listar(State(st): State<Estado>) -> Resultado<Json<Value>> {
    tokio::fs::create_dir_all(&st.cfg.bandeja_dir).await?;
    let mut lista = Vec::new();
    let mut dir = tokio::fs::read_dir(&st.cfg.bandeja_dir).await?;
    while let Some(e) = dir.next_entry().await? {
        let nombre = e.file_name().to_string_lossy().to_string();
        if !nombre.to_lowercase().ends_with(".svg") || nombre.contains("__elegir__") || nombre.contains("__varias__") {
            continue;
        }
        let meta = e.metadata().await?;
        let modificado = meta.modified().ok().map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d %H:%M").to_string());
        let info = leer_nombre(&nombre);
        let (ticket_id, material_id) = match &info {
            Some(i) => (tickets::buscar_por_folio(&st, &i.folio).await?, buscar_material(&st, &i.material).await?),
            None => (None, None),
        };
        lista.push(json!({
            "archivo": nombre, "tamano_bytes": meta.len(), "modificado": modificado,
            "folio": info.as_ref().map(|i| i.folio.clone()), "accion": info.as_ref().map(|i| i.accion.clone()),
            "material_texto": info.as_ref().map(|i| i.material.clone()),
            "ticket_id": ticket_id, "material_id": material_id,
        }));
    }
    lista.sort_by(|a, b| b["modificado"].as_str().cmp(&a["modificado"].as_str()));
    Ok(Json(json!(lista)))
}

async fn buscar_material(st: &Estado, texto: &str) -> Resultado<Option<i32>> {
    if let Some(id) = texto.trim().strip_prefix('m').and_then(|n| n.parse::<i32>().ok()) {
        return Ok(Some(id));
    }
    let t = texto.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let normal = t.to_lowercase().replace(' ', "");
    Ok(sqlx::query_scalar(
        "SELECT id FROM materiales WHERE COALESCE(activo, TRUE) AND NOT COALESCE(es_pedaceria, FALSE)
           AND (lower(replace(nombre, ' ', '')) = $1 OR lower(replace(COALESCE(codigo, ''), ' ', '')) = $1
                OR lower(replace(nombre, ' ', '')) LIKE '%' || $1 || '%')
         ORDER BY (lower(replace(nombre, ' ', '')) = $1) DESC, length(nombre) LIMIT 1",
    )
    .bind(normal)
    .fetch_optional(&st.pool)
    .await?)
}

fn ruta_en_bandeja(st: &Estado, archivo: &str) -> Resultado<PathBuf> {
    // Solo nombres simples: nada de rutas que salgan de la bandeja.
    if archivo.contains('/') || archivo.contains('\\') || archivo.contains("..") {
        return Err(ApiError::solicitud("Nombre de archivo inválido"));
    }
    Ok(st.cfg.bandeja_dir.join(archivo))
}

// POST /api/bandeja/procesar  { archivo, accion?, ticket_id?, material_id?, copias? }
pub async fn procesar(
    State(st): State<Estado>,
    axum::Extension(claims): axum::Extension<crate::auth::Claims>,
    Json(c): Json<Value>,
) -> Resultado<(StatusCode, Json<Value>)> {
    let respuesta = procesar_archivo(&st, &c, &claims.nombre).await?;
    Ok((StatusCode::CREATED, Json(respuesta)))
}

/// Procesa un archivo de la bandeja (desde el POS o solo, desde el vigilante).
pub async fn procesar_archivo(st: &Estado, c: &Value, quien: &str) -> Resultado<Value> {
    let st = st.clone();
    let archivo = como_texto(c.get("archivo")).ok_or_else(|| ApiError::solicitud("Falta el archivo"))?;
    let ruta = ruta_en_bandeja(&st, &archivo)?;
    let texto = tokio::fs::read_to_string(&ruta).await.map_err(|_| ApiError::no_encontrado("El archivo ya no está en la bandeja"))?;
    let info = leer_nombre(&archivo);
    let accion = como_texto(c.get("accion")).or_else(|| info.as_ref().map(|i| i.accion.clone())).unwrap_or_else(|| "tentativo".into());
    // La plantilla trae placa, folio y material; si no, se usan los del nombre del archivo.
    let (placa_plantilla, folio_plantilla, material_plantilla) = acomodo::datos_plantilla(&texto);
    let folio = folio_plantilla.or_else(|| info.as_ref().map(|i| i.folio.clone()));
    let ticket_id = match como_i64(c.get("ticket_id")) {
        Some(t) => Some(t as i32),
        None => match &folio {
            Some(f) => tickets::buscar_por_folio(&st, f).await?,
            None => None,
        },
    }
    .ok_or_else(|| ApiError::solicitud("No se encontró el ticket: elige uno"))?;
    let material_id = match como_i64(c.get("material_id")).map(|m| m as i32).or(material_plantilla) {
        Some(m) => Some(m),
        None => match &info {
            Some(i) => match i.material.strip_prefix('m').and_then(|n| n.parse::<i32>().ok()) {
                Some(id) => Some(id),
                None => buscar_material(&st, &i.material).await?,
            },
            None => None,
        },
    };

    let svg = filtrar_seleccion(&texto);
    let nombre = info
        .as_ref()
        .map(|i| format!("{}{}.svg", i.folio, if i.material.is_empty() { String::new() } else { format!("_{}", i.material) }))
        .unwrap_or_else(|| archivo.clone());

    let respuesta = match accion.as_str() {
        "acomodar" | "acomodo" => {
            let material_id = material_id.ok_or_else(|| ApiError::solicitud("Elige el material del acomodo"))?;
            // El panel marca solo lo que está sobre la placa: lo demás de la página no cuenta.
            let texto = svg.clone();
            let piezas = quitar_plantilla(&texto);
            let reg = archivos::guardar(
                &st,
                NuevoArchivo { ticket_id, etapa: "produccion", nombre: &format!("acomodo_{nombre}"), datos: piezas.as_bytes(), material_id: Some(material_id), operacion: Some("diseno"), acomodo_id: None, subido_por: Some(quien) },
            )
            .await?;
            let archivo_id = reg["id"].as_i64().unwrap_or(0) as i32;
            // La placa del nombre del archivo va antes que la primera del dibujo (puede haber varias).
            let placa_hint = como_i64(c.get("placa_id")).map(|p| p as i32).or(info.as_ref().and_then(|i| i.placa)).or(placa_plantilla);
            let (acomodo_id, valida) = acomodo::acomodo_manual(&st, ticket_id, material_id, archivo_id, texto.as_bytes(), placa_hint, quien).await?;
            json!({ "accion": "acomodar", "ticket_id": ticket_id, "archivo": reg, "acomodo_id": acomodo_id, "valida": valida })
        }
        _ => {
            let reg = archivos::guardar(
                &st,
                NuevoArchivo { ticket_id, etapa: "tentativo", nombre: &nombre, datos: svg.as_bytes(), material_id, operacion: None, acomodo_id: None, subido_por: Some(quien) },
            )
            .await?;
            json!({ "accion": "tentativo", "ticket_id": ticket_id, "archivo": reg })
        }
    };

    // Lo procesado se mueve a bandeja/procesados para no repetirlo.
    let procesados = st.cfg.bandeja_dir.join("procesados");
    tokio::fs::create_dir_all(&procesados).await?;
    let _ = tokio::fs::rename(&ruta, procesados.join(&archivo)).await;
    Ok(respuesta)
}

/// «Mandar acomodo» del panel: se procesa solo y el resultado queda en
/// para-tracedraw/<folio>__acomodo-resultado.txt para que el panel lo muestre.
pub async fn procesar_acomodos(st: &Estado) {
    let Ok(mut dir) = tokio::fs::read_dir(&st.cfg.bandeja_dir).await else { return };
    let mut lista = Vec::new();
    while let Ok(Some(e)) = dir.next_entry().await {
        let n = e.file_name().to_string_lossy().to_string();
        if n.contains("__acomodar__") && n.to_lowercase().ends_with(".svg") {
            lista.push(n);
        }
    }
    let carpeta = st.cfg.bandeja_dir.join("para-tracedraw");
    let _ = tokio::fs::create_dir_all(&carpeta).await;
    for nombre in lista {
        let folio = nombre.split("__").next().unwrap_or("").to_string();
        let texto = match procesar_archivo(st, &json!({ "archivo": nombre }), "TraceDraw").await {
            Ok(r) => {
                let id = r["acomodo_id"].as_i64().unwrap_or(0);
                let donde = crate::acomodo::describir_acomodo(st, id as i32).await;
                if r["valida"].as_bool().unwrap_or(false) {
                    format!("✓ Acomodo #{id} de {folio} guardado: cumple margen y separación.\n{donde}\nEn la placa se apartó lo que ocupan las piezas; el resto sigue libre.\nLo ves en el POS › Acomodos y cortes. Al pasar el ticket a Listo se cierra el corte (máquina y tiempo).")
                } else {
                    let problemas: Vec<String> = sqlx::query_scalar::<_, Value>("SELECT COALESCE(validacion->'problemas', '[]'::jsonb) FROM acomodos WHERE id = $1")
                        .bind(id as i32)
                        .fetch_optional(&st.pool)
                        .await
                        .ok()
                        .flatten()
                        .and_then(|v| v.as_array().cloned())
                        .unwrap_or_default()
                        .iter()
                        .map(|p| p.as_str().map(str::to_string).unwrap_or_else(|| p.to_string()))
                        .collect();
                    format!("✗ El acomodo #{id} de {folio} no cumple ({donde}):\n{}\nCorrígelo y vuelve a mandarlo, o en el POS usa «Ajustar con Nestbolt».", problemas.join("\n"))
                }
            }
            Err(e) => {
                let ruta = st.cfg.bandeja_dir.join(&nombre);
                let _ = tokio::fs::create_dir_all(st.cfg.bandeja_dir.join("procesados")).await;
                let _ = tokio::fs::rename(&ruta, st.cfg.bandeja_dir.join("procesados").join(&nombre)).await;
                format!("✗ No se pudo guardar el acomodo de {folio}:\n{}", e.mensaje)
            }
        };
        // Un resultado por archivo (con varias placas se mandan varios a la vez) y el de siempre por folio.
        let base = nombre.strip_suffix(".svg").or_else(|| nombre.strip_suffix(".SVG")).unwrap_or(&nombre).to_string();
        let _ = tokio::fs::write(carpeta.join(format!("{base}__resultado.txt")), texto.clone() + "\n").await;
        let _ = tokio::fs::write(carpeta.join(format!("{folio}__acomodo-resultado.txt")), texto + "\n").await;
    }
}

// DELETE /api/bandeja  { archivo }
pub async fn descartar(State(st): State<Estado>, Json(c): Json<Value>) -> Resultado<StatusCode> {
    let archivo = como_texto(c.get("archivo")).ok_or_else(|| ApiError::solicitud("Falta el archivo"))?;
    let ruta = ruta_en_bandeja(&st, &archivo)?;
    let descartados = st.cfg.bandeja_dir.join("descartados");
    tokio::fs::create_dir_all(&descartados).await?;
    tokio::fs::rename(&ruta, descartados.join(&archivo)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn materiales_para_scripts(State(st): State<Estado>) -> Resultado<Json<Value>> {
    let filas = sqlx::query("SELECT id, nombre FROM materiales WHERE COALESCE(activo, TRUE) AND NOT COALESCE(es_pedaceria, FALSE) ORDER BY nombre")
        .fetch_all(&st.pool)
        .await?;
    Ok(Json(json!(filas.iter().map(|r| json!({ "id": r.get::<i32, _>("id"), "nombre": r.get::<String, _>("nombre") })).collect::<Vec<_>>())))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn filtra_solo_lo_seleccionado() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><g id="1" data-name="Capa"><g id="2" data-name="pos-sel"><path d="M0 0L1 1"/></g><g id="3"><path d="M5 5L6 6"/></g></g></svg>"##;
        let f = filtrar_seleccion(svg);
        assert!(f.contains("M0 0"));
        assert!(!f.contains("M5 5"));
    }

    #[test]
    fn sin_marca_no_cambia() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0"/></svg>"#;
        assert_eq!(filtrar_seleccion(svg), svg);
    }

    #[test]
    fn lee_nombre_de_bandeja() {
        let e = leer_nombre("T-0012__acomodar__MDF_3mm__20261209-1400.svg").unwrap();
        assert_eq!(e.folio, "T-0012");
        assert_eq!(e.accion, "acomodar");
        assert_eq!(e.material, "MDF 3mm");
    }
}

/// «POS · Elegir placa» en TraceDraw deja <folio>__elegir__<material>__<fecha>.svg con las piezas
/// seleccionadas. Aquí se procesan solas: se buscan la pedacería o placa más adecuadas y se dejan
/// las plantillas en bandeja/para-tracedraw. Si algo falla, se deja <folio>__ERROR.txt.
pub async fn procesar_elecciones(st: &Estado) {
    let Ok(mut dir) = tokio::fs::read_dir(&st.cfg.bandeja_dir).await else { return };
    let mut pendientes = Vec::new();
    while let Ok(Some(e)) = dir.next_entry().await {
        let nombre = e.file_name().to_string_lossy().to_string();
        if (nombre.contains("__elegir__") || nombre.contains("__varias__")) && nombre.to_lowercase().ends_with(".svg") {
            pendientes.push(nombre);
        }
    }
    for nombre in pendientes {
        let ruta = st.cfg.bandeja_dir.join(&nombre);
        let procesados = st.cfg.bandeja_dir.join("procesados");
        let _ = tokio::fs::create_dir_all(&procesados).await;
        let carpeta = st.cfg.bandeja_dir.join("para-tracedraw");
        let _ = tokio::fs::create_dir_all(&carpeta).await;
        let info = leer_nombre(&nombre);
        let folio = info.as_ref().map(|i| i.folio.clone()).unwrap_or_default();
        // El panel ve que el POS ya tomó el pedido y lo está trabajando (Nestbolt puede tardar).
        let trabajando = carpeta.join(format!("{folio}__trabajando.txt"));
        let _ = tokio::fs::write(&trabajando, format!("El POS está buscando espacio para {folio} (desde las {}).\n", chrono::Local::now().format("%H:%M:%S"))).await;
        let resultado: Resultado<Vec<Value>> = async {
            let i = info.as_ref().ok_or_else(|| ApiError::solicitud("Nombre de archivo no reconocido"))?;
            let ticket_id = tickets::buscar_por_folio(st, &i.folio).await?.ok_or_else(|| ApiError::solicitud(format!("No existe el ticket {}", i.folio)))?;
            let material_id = buscar_material(st, &i.material).await?.ok_or_else(|| ApiError::solicitud(format!("No existe el material «{}» en el POS", i.material)))?;
            let texto = tokio::fs::read_to_string(&ruta).await?;
            let svg = filtrar_seleccion(&texto);
            let reg = archivos::guardar(
                st,
                NuevoArchivo { ticket_id, etapa: "produccion", nombre: &format!("seleccion_{}.svg", i.folio), datos: svg.as_bytes(), material_id: Some(material_id), operacion: Some("seleccion"), acomodo_id: None, subido_por: Some("TraceDraw") },
            )
            .await?;
            // «Varias pedacerías»: <folio>__varias__m<material>__max<N>__<fecha>.svg
            let varias = if i.accion == "varias" {
                Some(nombre.split("__").find_map(|x| x.strip_prefix("max").and_then(|n| n.parse::<usize>().ok())).unwrap_or(10))
            } else {
                None
            };
            acomodo::recomendar(st, ticket_id, material_id, reg["id"].as_i64().unwrap_or(0) as i32, varias).await
        }
        .await;
        let _ = tokio::fs::remove_file(carpeta.join(format!("{folio}__ERROR.txt"))).await;
        let _ = tokio::fs::remove_file(&trabajando).await;
        if let Err(e) = resultado {
            let _ = tokio::fs::write(carpeta.join(format!("{folio}__ERROR.txt")), format!("No se pudieron preparar las plantillas:\n{}\n", e.mensaje)).await;
            crate::comun::notificar(&st.pool, "plantillas", "No se pudieron preparar las plantillas", &format!("{folio}: {}", e.mensaje), None).await;
        }
        let _ = tokio::fs::rename(&ruta, procesados.join(&nombre)).await;
    }
}

// ---------------------------------------------------------------- panel de TraceDraw

/// Texto seguro para una línea de datos.txt (sin "|" ni saltos).
fn campo_txt(t: &str) -> String {
    t.replace(['|', '\n', '\r'], " ").trim().to_string()
}

/// Escribe bandeja/_pos/datos.txt para el panel de TraceDraw (las macros leen archivos, no la red):
///   T|folio|cliente|descripción|tentativos       tickets abiertos
///   M|folio|material_id|nombre|color|proveedor|lugar  materiales de cada ticket
///   N|material_id|placa_id|ancho_mm|alto_mm      una placa entera libre por material (para «Nuevo»)
pub async fn escribir_datos_tracedraw(st: &Estado) {
    let res: Resultado<String> = async {
        let tickets = sqlx::query(
            "SELECT t.id, t.folio, t.cliente_nombre, t.cliente_telefono, t.descripcion, t.datos_v2,
                    (SELECT COUNT(*) FROM archivos_ticket a WHERE a.ticket_id = t.id AND a.etapa = 'tentativo'
                        AND a.material_id IS NULL AND lower(a.extension) = 'svg') AS tentativos
             FROM tickets t
             WHERE t.estado_produccion::text <> 'entregado'
             ORDER BY t.id DESC LIMIT 400",
        )
        .fetch_all(&st.pool)
        .await?;
        let mats = sqlx::query("SELECT id, nombre, COALESCE(color_relleno, '#d9b38c') AS color, COALESCE(proveedor, '') AS proveedor, COALESCE(lugar, '') AS lugar FROM materiales")
            .fetch_all(&st.pool)
            .await?;
        let nombre_mat = |id: i64| mats.iter().find(|m| m.get::<i32, _>("id") as i64 == id).map(|m| (m.get::<String, _>("nombre"), m.get::<String, _>("color"), m.get::<String, _>("proveedor"), m.get::<String, _>("lugar")));
        let mut lineas = vec![format!("# POS Láser · datos para el panel de TraceDraw · {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"))];
        let mut usados: Vec<i64> = Vec::new();
        for t in &tickets {
            let folio: String = t.get("folio");
            let tel: Option<String> = t.get("cliente_telefono");
            let cliente = match tel.filter(|x| !x.trim().is_empty()) {
                Some(x) => format!("{} ({x})", t.get::<String, _>("cliente_nombre")),
                None => t.get::<String, _>("cliente_nombre"),
            };
            lineas.push(format!("T|{}|{}|{}|{}", campo_txt(&folio), campo_txt(&cliente), campo_txt(&t.get::<String, _>("descripcion")), t.get::<i64, _>("tentativos")));
            let datos: Value = t.get("datos_v2");
            let mut vistos: Vec<i64> = Vec::new();
            for f in datos.get("materiales").and_then(|m| m.as_array()).cloned().unwrap_or_default() {
                if f.get("material_uso").and_then(|v| v.as_str()) == Some("Extra") {
                    continue;
                }
                let Some(mid) = como_i64(f.get("material_id")) else { continue };
                if vistos.contains(&mid) {
                    continue;
                }
                vistos.push(mid);
                if let Some((nombre, color, proveedor, lugar)) = nombre_mat(mid) {
                    lineas.push(format!("M|{}|{mid}|{}|{}|{}|{}", campo_txt(&folio), campo_txt(&nombre), campo_txt(&color), campo_txt(&proveedor), campo_txt(&lugar)));
                    if !usados.contains(&mid) {
                        usados.push(mid);
                    }
                }
            }
        }
        for mid in usados {
            let fila = sqlx::query(
                "SELECT id, ancho_mm::float8 AS a, alto_mm::float8 AS h FROM placas
                 WHERE material_id = $1 AND tipo = 'placa' AND estado = 'disponible'
                   AND jsonb_array_length(zonas_cortadas) = 0 AND jsonb_array_length(zonas_grabadas) = 0
                   AND jsonb_array_length(zonas_apartadas) = 0 AND ancho_mm > 0 AND alto_mm > 0
                 ORDER BY id LIMIT 1",
            )
            .bind(mid as i32)
            .fetch_optional(&st.pool)
            .await?;
            if let Some(f) = fila {
                lineas.push(format!("N|{mid}|{}|{}|{}", f.get::<i32, _>("id"), f.get::<f64, _>("a"), f.get::<f64, _>("h")));
            }
        }
        // Configuración de materiales (para el apartado del panel):
        //   G|margen|separación|rotaciones|segundos          valores generales
        //   C|id|nombre|proveedor|lugar|margen|separación|rotaciones|segundos|color   (vacío = general)
        let g = |k: &'static str, d: &'static str| async move { crate::comun::config_valor(&st.pool, k, d).await };
        lineas.push(format!(
            "G|{}|{}|{}|{}",
            g("margen_borde_mm", "0.5").await,
            g("separacion_mm", "2").await,
            g("rotaciones", "90").await,
            g("segundos_acomodo", "30").await
        ));
        let todos = sqlx::query(
            "SELECT id, nombre, COALESCE(proveedor, '') AS proveedor, COALESCE(lugar, '') AS lugar,
                    margen_borde_mm::float8 AS m, separacion_mm::float8 AS s, COALESCE(rotaciones, '') AS r,
                    segundos_acomodo AS seg, COALESCE(color_relleno, '#d9b38c') AS color
             FROM materiales
             WHERE COALESCE(activo, TRUE) AND NOT COALESCE(es_pedaceria, FALSE) AND COALESCE(en_catalogo, TRUE)
             ORDER BY nombre, proveedor",
        )
        .fetch_all(&st.pool)
        .await?;
        let num = |v: Option<f64>| v.map(|x| format!("{x}")).unwrap_or_default();
        for m in &todos {
            lineas.push(format!(
                "C|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                m.get::<i32, _>("id"),
                campo_txt(&m.get::<String, _>("nombre")),
                campo_txt(&m.get::<String, _>("proveedor")),
                campo_txt(&m.get::<String, _>("lugar")),
                num(m.get("m")),
                num(m.get("s")),
                campo_txt(&m.get::<String, _>("r")),
                m.get::<Option<i32>, _>("seg").map(|x| x.to_string()).unwrap_or_default(),
                campo_txt(&m.get::<String, _>("color")),
            ));
        }
        Ok(lineas.join("\n") + "\n")
    }
    .await;
    if let Ok(texto) = res {
        let carpeta = st.cfg.bandeja_dir.join("_pos");
        let _ = tokio::fs::create_dir_all(&carpeta).await;
        let ruta = carpeta.join("datos.txt");
        if tokio::fs::read_to_string(&ruta).await.ok().map(|v| quitar_fecha(&v) != quitar_fecha(&texto)).unwrap_or(true) {
            let tmp = carpeta.join("datos.tmp");
            if tokio::fs::write(&tmp, &texto).await.is_ok() {
                let _ = tokio::fs::rename(&tmp, &ruta).await;
            }
        }
    }
}

fn quitar_fecha(t: &str) -> String {
    t.lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>().join("\n")
}

/// «Guardar tentativo» del panel: <folio>__tentativo__[reemplazar]__<fecha>.svg y .cdr.
/// Se suben solos: el SVG queda como versión (se mide) y el CDR con la misma versión, en la
/// carpeta del ticket. Con «reemplazar», las versiones anteriores se van a la papelera.
pub async fn procesar_tentativos(st: &Estado) {
    let Ok(mut dir) = tokio::fs::read_dir(&st.cfg.bandeja_dir).await else { return };
    let mut svgs = Vec::new();
    while let Ok(Some(e)) = dir.next_entry().await {
        let n = e.file_name().to_string_lossy().to_string();
        if n.contains("__tentativo__") && n.to_lowercase().ends_with(".svg") {
            svgs.push(n);
        }
    }
    let procesados = st.cfg.bandeja_dir.join("procesados");
    let _ = tokio::fs::create_dir_all(&procesados).await;
    for nombre in svgs {
        let ruta = st.cfg.bandeja_dir.join(&nombre);
        let base = nombre[..nombre.len() - 4].to_string();
        let ruta_cdr = st.cfg.bandeja_dir.join(format!("{base}.cdr"));
        // El CDR se escribe junto con el SVG; si aún no está completo, se espera a la siguiente vuelta.
        let folio = base.split("__").next().unwrap_or("").trim().to_string();
        let reemplazar = base.contains("__reemplazar__");
        let res: Resultado<()> = async {
            let ticket_id = tickets::buscar_por_folio(st, &folio).await?.ok_or_else(|| ApiError::solicitud(format!("No existe el ticket {folio}")))?;
            if reemplazar {
                let viejos: Vec<i32> = sqlx::query_scalar("SELECT id FROM archivos_ticket WHERE ticket_id = $1 AND etapa = 'tentativo' AND material_id IS NULL")
                    .bind(ticket_id)
                    .fetch_all(&st.pool)
                    .await?;
                for id in viejos {
                    let _ = archivos::borrar(State(st.clone()), axum::extract::Path(id)).await;
                }
            }
            let texto = tokio::fs::read_to_string(&ruta).await?;
            let svg = filtrar_seleccion(&texto);
            let reg = archivos::guardar(
                st,
                NuevoArchivo { ticket_id, etapa: "tentativo", nombre: &format!("{folio}.svg"), datos: svg.as_bytes(), material_id: None, operacion: None, acomodo_id: None, subido_por: Some("TraceDraw") },
            )
            .await?;
            let version = reg["version"].as_i64().unwrap_or(0) as i32;
            if let Ok(cdr) = tokio::fs::read(&ruta_cdr).await {
                let c = archivos::guardar(
                    st,
                    NuevoArchivo { ticket_id, etapa: "tentativo", nombre: &format!("{folio}.cdr"), datos: &cdr, material_id: None, operacion: None, acomodo_id: None, subido_por: Some("TraceDraw") },
                )
                .await?;
                // El CDR lleva la misma versión que su SVG.
                let cid = c["id"].as_i64().unwrap_or(0) as i32;
                if let Ok(Some(r)) = sqlx::query("SELECT ruta_relativa FROM archivos_ticket WHERE id = $1").bind(cid).fetch_optional(&st.pool).await {
                    let rel: Option<String> = r.get("ruta_relativa");
                    let mut nueva_rel = rel.clone();
                    if let Some(rel) = rel {
                        let p = std::path::Path::new(&rel);
                        let archivo = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                        if let Some((_, resto)) = archivo.split_once('_') {
                            let nuevo = p.with_file_name(format!("v{version}_{resto}"));
                            if !st.cfg.storage_dir.join(&nuevo).exists() && tokio::fs::rename(st.cfg.storage_dir.join(&rel), st.cfg.storage_dir.join(&nuevo)).await.is_ok() {
                                nueva_rel = Some(nuevo.to_string_lossy().to_string());
                            }
                        }
                    }
                    let _ = sqlx::query("UPDATE archivos_ticket SET version = $2, ruta_relativa = $3 WHERE id = $1").bind(cid).bind(version).bind(nueva_rel).execute(&st.pool).await;
                }
                let _ = tokio::fs::rename(&ruta_cdr, procesados.join(format!("{base}.cdr"))).await;
            }
            crate::comun::notificar(&st.pool, "tentativo", &format!("Diseño tentativo v{version} de {folio}"), "Llegó desde TraceDraw", Some(ticket_id)).await;
            Ok(())
        }
        .await;
        if let Err(e) = res {
            let carpeta = st.cfg.bandeja_dir.join("para-tracedraw");
            let _ = tokio::fs::create_dir_all(&carpeta).await;
            let _ = tokio::fs::write(carpeta.join(format!("{folio}__ERROR.txt")), format!("No se pudo guardar el tentativo:\n{}\n", e.mensaje)).await;
        }
        let _ = tokio::fs::rename(&ruta, procesados.join(&nombre)).await;
    }
}

/// «Configuración de materiales» del panel: <algo>__config-material__m<id>__<fecha>.txt con líneas
/// clave=valor (margen_borde_mm, separacion_mm, rotaciones, segundos_acomodo, color_relleno; vacío =
/// usar el valor general). El resultado queda en _pos/config-material-resultado.txt.
pub async fn procesar_config_materiales(st: &Estado) {
    let Ok(mut dir) = tokio::fs::read_dir(&st.cfg.bandeja_dir).await else { return };
    let mut lista = Vec::new();
    while let Ok(Some(e)) = dir.next_entry().await {
        let n = e.file_name().to_string_lossy().to_string();
        if n.contains("__config-material__") && n.ends_with(".txt") {
            lista.push(n);
        }
    }
    for nombre in lista {
        let ruta = st.cfg.bandeja_dir.join(&nombre);
        let texto = tokio::fs::read_to_string(&ruta).await.unwrap_or_default();
        let id: Option<i32> = nombre.split("__").find_map(|p| p.strip_prefix('m').and_then(|n| n.parse().ok()));
        let res: Resultado<String> = async {
            let id = id.ok_or_else(|| ApiError::solicitud("Falta el material"))?;
            let mut v = std::collections::HashMap::new();
            for l in texto.lines() {
                if let Some((k, x)) = l.split_once('=') {
                    v.insert(k.trim().to_string(), x.trim().to_string());
                }
            }
            let numero = |k: &str| -> Resultado<Option<f64>> {
                match v.get(k).map(|t| t.replace(',', ".")) {
                    None => Ok(None),
                    Some(t) if t.is_empty() => Ok(None),
                    Some(t) => t.parse::<f64>().map(Some).map_err(|_| ApiError::solicitud(format!("«{t}» no es un número ({k})"))),
                }
            };
            let margen = numero("margen_borde_mm")?;
            let separacion = numero("separacion_mm")?;
            let segundos = numero("segundos_acomodo")?.map(|x| x.round() as i32);
            let rot = v.get("rotaciones").cloned().filter(|t| !t.is_empty());
            let color = v.get("color_relleno").cloned().filter(|t| t.starts_with('#') && t.len() == 7);
            if margen.map(|x| x < 0.0).unwrap_or(false) || separacion.map(|x| x < 0.0).unwrap_or(false) {
                return Err(ApiError::solicitud("El margen y la separación no pueden ser negativos"));
            }
            let n = sqlx::query(
                "UPDATE materiales SET margen_borde_mm = $2, separacion_mm = $3, rotaciones = $4, segundos_acomodo = $5,
                        color_relleno = COALESCE($6, color_relleno) WHERE id = $1",
            )
            .bind(id)
            .bind(margen)
            .bind(separacion)
            .bind(rot)
            .bind(segundos)
            .bind(color)
            .execute(&st.pool)
            .await?
            .rows_affected();
            if n == 0 {
                return Err(ApiError::no_encontrado("Ese material ya no existe"));
            }
            let nombre_m: String = sqlx::query_scalar("SELECT nombre FROM materiales WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
            Ok(format!("✓ Guardado: {nombre_m}"))
        }
        .await;
        let mensaje = match res {
            Ok(m) => m,
            Err(e) => format!("✗ No se guardó: {}", e.mensaje),
        };
        let carpeta = st.cfg.bandeja_dir.join("_pos");
        let _ = tokio::fs::create_dir_all(&carpeta).await;
        let _ = tokio::fs::write(carpeta.join("config-material-resultado.txt"), mensaje + "\n").await;
        let procesados = st.cfg.bandeja_dir.join("procesados");
        let _ = tokio::fs::create_dir_all(&procesados).await;
        let _ = tokio::fs::rename(&ruta, procesados.join(&nombre)).await;
        escribir_datos_tracedraw(st).await;
    }
}

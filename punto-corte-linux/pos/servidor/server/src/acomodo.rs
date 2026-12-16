//! Acomodo de piezas en placas y retazos con Nestbolt, y cierre de corte.
//!
//! Flujo:
//! 1. `proponer`: toma el diseño (SVG), busca placas/retazos del MISMO material y le pide a Nestbolt
//!    el acomodo. Primero intenta solo con retazos y placas ya usadas; si no cabe, agrega placas nuevas.
//! 2. `validar`: revisa un acomodo ajustado a mano (sin encimar piezas ni salir del material).
//! 3. `confirmar`: genera el SVG final por placa (sin marcas cian/blanco/amarillo) en la carpeta del
//!    ticket y aparta esas placas.
//! 4. `previsualizar_cierre` / `cerrar`: al terminar de cortar, la placa guarda sus nuevos huecos,
//!    las regiones cian se vuelven retazos y lo demás suelto se ofrece como merma.
//!
//! Coordenadas: placas en mm con origen arriba a la izquierda (y hacia abajo). Nestbolt usa y hacia
//! arriba desde abajo a la izquierda; la conversión es y' = alto - y.

use crate::archivos::{self, NuevoArchivo};
use crate::comun::{como_f64, como_i64, config_f64, config_valor, notificar, ApiError, Estado, Resultado};
use crate::configuracion;
use crate::placas::{self, anillos_de, Anillos};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use geometria::{Diseno, Matriz};
use serde_json::{json, Value};
use sqlx::Row;
use std::path::{Path as RutaFs, PathBuf};

// ---------------------------------------------------------------- parámetros

/// «Varias pedacerías»: para cada pieza se ve en qué pedacerías cabe y se arma un grupo de
/// pedacerías (de las más chicas a las más grandes, como mucho `max`) donde quepan todas. Nestbolt
/// reparte las piezas en ese grupo usando las menos posibles. Devuelve el texto para el panel.
#[allow(clippy::too_many_arguments)]
async fn opciones_varias(
    st: &Estado,
    trabajo: &RutaFs,
    piezas: &[(String, i64)],
    diseno: &geometria::Diseno,
    p: &Parametros,
    ticket_id: i32,
    material_id: i32,
    nombre_material: &str,
    area_piezas: f64,
    max: usize,
    opciones: &mut Vec<(Vec<Placa>, Value)>,
) -> Resultado<String> {
    // (área, lado mayor, lado menor) de cada pieza.
    let dims: Vec<(f64, f64, f64)> = diseno
        .piezas
        .iter()
        .map(|pz| (area_contorno(&pz.contorno), pz.caja.ancho.max(pz.caja.alto), pz.caja.ancho.min(pz.caja.alto)))
        .collect();
    let chica = dims.iter().cloned().fold((f64::MAX, f64::MAX, f64::MAX), |a, b| if b.0 < a.0 { b } else { a });
    let cabe_pieza = |c: &Placa, d: &(f64, f64, f64)| c.area_util >= d.0 * 1.02 && c.ancho.max(c.alto) >= d.1 && c.ancho.min(c.alto) >= d.2;
    // Pedacerías (y placas ya usadas) donde cabe al menos la pieza más chica, de menor a mayor.
    let cands: Vec<Placa> = placas_candidatas_que_caben(st, material_id, ticket_id, chica.0 * 1.02, chica.1, chica.2)
        .await?
        .into_iter()
        .filter(|c| c.usada())
        .collect();
    if cands.is_empty() {
        return Err(ApiError::solicitud(format!("No hay pedacería de {nombre_material} donde quepa alguna de las piezas. Usa Elegir espacio.")));
    }
    let sin_lugar = dims.iter().filter(|d| !cands.iter().any(|c| cabe_pieza(c, d))).count();
    if sin_lugar > 0 {
        let grande = dims.iter().cloned().fold((0.0, 0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
        return Err(ApiError::solicitud(format!(
            "{sin_lugar} pieza(s) no caben en ninguna pedacería de {nombre_material} (la más grande mide {:.0} × {:.0} mm). Usa Elegir espacio o quítala de la selección.",
            grande.1, grande.2
        )));
    }
    let necesita = area_piezas * 1.15;
    let cubre = |h: &[Placa]| dims.iter().all(|d| h.iter().any(|c| cabe_pieza(c, d)));
    let suma = |h: &[Placa]| h.iter().map(|c| c.area_util).sum::<f64>();
    let mut grupos: Vec<Vec<Placa>> = Vec::new();
    let agregar = |h: Vec<Placa>, grupos: &mut Vec<Vec<Placa>>| {
        let mut ids: Vec<i32> = h.iter().map(|c| c.id).collect();
        ids.sort();
        if !h.is_empty() && h.len() <= max && cubre(&h) && suma(&h) >= area_piezas * 1.02
            && !grupos.iter().any(|g| { let mut o: Vec<i32> = g.iter().map(|c| c.id).collect(); o.sort(); o == ids }) {
            grupos.push(h);
        }
    };
    // 1) Pieza por pieza (de la más grande a la más chica): la pedacería más chica donde cabe;
    //    luego se completa con las más chicas que queden hasta que alcance el área (y una o dos más).
    let mut orden_piezas = dims.clone();
    orden_piezas.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut base: Vec<Placa> = Vec::new();
    for d in &orden_piezas {
        if base.iter().any(|c| cabe_pieza(c, d)) {
            continue;
        }
        if let Some(c) = cands.iter().find(|c| cabe_pieza(c, d) && !base.iter().any(|b| b.id == c.id)) {
            base.push(c.clone());
        }
    }
    for extra in 0..3 {
        let mut h = base.clone();
        let mut sobran = extra;
        for c in &cands {
            if h.iter().any(|b| b.id == c.id) {
                continue;
            }
            if suma(&h) >= necesita {
                if sobran == 0 {
                    break;
                }
                sobran -= 1;
            }
            h.push(c.clone());
        }
        h.sort_by(|a, b| a.area_util.partial_cmp(&b.area_util).unwrap_or(std::cmp::Ordering::Equal));
        agregar(h, &mut grupos);
    }
    // 2) Si con el límite no alcanzan las chicas: grupos de `max` seguidas, subiendo de tamaño.
    for ini in 0..cands.len() {
        if grupos.len() >= 4 {
            break;
        }
        let h: Vec<Placa> = cands.iter().skip(ini).take(max).cloned().collect();
        if h.len() < max.min(cands.len()) {
            break;
        }
        agregar(h, &mut grupos);
    }
    if grupos.is_empty() {
        return Err(ApiError::solicitud(format!(
            "Con {max} pedacería(s) como máximo no caben todas las piezas en la pedacería de {nombre_material}. Sube el número de pedacerías o usa Elegir espacio."
        )));
    }
    let largo = Parametros { margen_borde_mm: p.margen_borde_mm, separacion_mm: p.separacion_mm, rotaciones: p.rotaciones.clone(), segundos: p.segundos.clamp(4.0, 10.0) };
    for (n, hojas) in grupos.iter().take(4).enumerate() {
        let pedido: Vec<Value> = hojas.iter().map(|c| c.hoja_nestbolt()).collect();
        let Some((layout, _, _)) = anidar(st, trabajo, &format!("varias{n}"), piezas, &pedido, &largo, "all").await? else { continue };
        if layout["placements"].as_array().map(|a| a.len()).unwrap_or(0) < piezas.len() {
            continue;
        }
        let usadas: std::collections::BTreeSet<String> = layout["placements"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.get("sheet_id")?.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let por_placa = hoja_a_placa(&layout);
        let mut elegidas: Vec<Placa> = hojas.iter().filter(|c| por_placa.iter().any(|(h, id)| *id == c.id && usadas.contains(h))).cloned().collect();
        elegidas.sort_by(|a, b| a.area_util.partial_cmp(&b.area_util).unwrap_or(std::cmp::Ordering::Equal));
        let (min_c, max_c) = (cands.first().unwrap(), cands.last().unwrap());
        let info = format!(
            "Pedacerías de {nombre_material} donde cabe alguna pieza: {} (de {:.0}×{:.0} a {:.0}×{:.0} mm).\nSe usan {} de {} pedacería(s) probadas (máximo {max}), de las más chicas a las más grandes.",
            cands.len(), min_c.ancho, min_c.alto, max_c.ancho, max_c.alto, elegidas.len(), hojas.len()
        );
        opciones.push((elegidas, layout));
        return Ok(info);
    }
    Err(ApiError::solicitud(format!(
        "Nestbolt no pudo acomodar todas las piezas en {max} pedacería(s) como máximo de {nombre_material}. Sube el número de pedacerías, dale más tiempo al material o usa Elegir espacio."
    )))
}

/// Junta varias plantillas (cada una un <svg> en mm) en una sola, una al lado de la otra.
fn unir_plantillas(partes: &[(String, f64, f64)], hueco_mm: f64) -> String {
    let ancho: f64 = partes.iter().map(|p| p.1).sum::<f64>() + hueco_mm * (partes.len().saturating_sub(1)) as f64;
    let alto = partes.iter().map(|p| p.2).fold(0.0, f64::max);
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{ancho:.3}mm\" height=\"{alto:.3}mm\" viewBox=\"0 0 {ancho:.3} {alto:.3}\">\n<!-- Plantilla del POS con varias pedacerías: acomoda en cada una sus piezas. No muevas ni borres los contornos. -->\n"
    );
    let mut x = 0.0;
    for (svg, w, _) in partes {
        let dentro = svg.find("<svg").and_then(|i| svg[i..].find('>').map(|j| i + j + 1)).unwrap_or(0);
        let fin = svg.rfind("</svg>").unwrap_or(svg.len());
        out.push_str(&format!("<g transform=\"translate({x:.3} 0)\">\n{}\n</g>\n", svg[dentro..fin].trim()));
        x += w + hueco_mm;
    }
    out.push_str("</svg>\n");
    out
}

#[derive(Clone)]
struct Parametros {
    margen_borde_mm: f64,
    separacion_mm: f64,
    rotaciones: Value,
    segundos: f64,
}

async fn parametros(st: &Estado, material_id: i32) -> Resultado<(Parametros, String)> {
    let r = sqlx::query(
        "SELECT nombre, margen_borde_mm::float8 AS m, separacion_mm::float8 AS s, rotaciones, segundos_acomodo FROM materiales WHERE id = $1",
    )
    .bind(material_id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::no_encontrado("Material no encontrado"))?;
    let margen = match r.get::<Option<f64>, _>("m") {
        Some(v) => v,
        None => config_f64(&st.pool, "margen_borde_mm", 0.5).await,
    };
    let separacion = match r.get::<Option<f64>, _>("s") {
        Some(v) => v,
        None => config_f64(&st.pool, "separacion_mm", 2.0).await,
    };
    let rot = match r.get::<Option<String>, _>("rotaciones").filter(|t| !t.trim().is_empty()) {
        Some(t) => t,
        None => config_valor(&st.pool, "rotaciones", "90").await,
    };
    let segundos = match r.get::<Option<i32>, _>("segundos_acomodo") {
        Some(v) if v > 0 => v as f64,
        _ => config_f64(&st.pool, "segundos_acomodo", 30.0).await,
    };
    Ok((
        Parametros { margen_borde_mm: margen, separacion_mm: separacion, rotaciones: rotaciones_json(&rot), segundos: segundos.clamp(2.0, 600.0) },
        r.get("nombre"),
    ))
}

fn rotaciones_json(texto: &str) -> Value {
    let t = texto.trim().to_lowercase();
    if t == "libre" || t == "free" {
        return json!({ "kind": "free" });
    }
    if t.contains(',') {
        let lista: Vec<f64> = t.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        if !lista.is_empty() {
            return json!({ "kind": "list", "degrees": lista });
        }
    }
    match t.parse::<f64>() {
        Ok(g) if g > 0.0 && g <= 360.0 => json!({ "kind": "step", "degrees": g }),
        _ => json!({ "kind": "list", "degrees": [0.0] }),
    }
}

// ---------------------------------------------------------------- placas candidatas

#[derive(Clone)]
struct Placa {
    id: i32,
    tipo: String,
    ancho: f64,
    alto: f64,
    contorno: Anillos,
    cortadas: Anillos,
    grabadas: Anillos,
    /// Huellas de acomodos confirmados que aún no se cortan: (acomodo, anillos).
    apartadas: Vec<(i32, Anillos)>,
    area_util: f64,
}

fn apartadas_de(v: &Value) -> Vec<(i32, Anillos)> {
    v.as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|z| Some((z.get("acomodo_id")?.as_i64()? as i32, anillos_de(z.get("anillos")?))))
        .collect()
}

/// Nombre del archivo de cada placa o retazo: placa-001.svg
pub fn codigo_placa(id: i32) -> String {
    format!("placa-{id:03}")
}

impl Placa {
    fn todas_apartadas(&self) -> Anillos {
        self.apartadas.iter().flat_map(|(_, a)| a.clone()).collect()
    }

    fn apartadas_sin(&self, acomodo: i32) -> Anillos {
        self.apartadas.iter().filter(|(a, _)| *a != acomodo).flat_map(|(_, a)| a.clone()).collect()
    }

    fn de_fila(r: &sqlx::postgres::PgRow) -> Placa {
        Placa {
            id: r.get("id"),
            tipo: r.get("tipo"),
            ancho: r.get("ancho"),
            alto: r.get("alto"),
            contorno: anillos_de(&r.get::<Value, _>("contorno")),
            cortadas: anillos_de(&r.get::<Value, _>("zonas_cortadas")),
            grabadas: anillos_de(&r.get::<Value, _>("zonas_grabadas")),
            apartadas: apartadas_de(&r.get::<Value, _>("zonas_apartadas")),
            area_util: r.get("area"),
        }
    }

    fn usada(&self) -> bool {
        self.tipo == "retazo" || !self.cortadas.is_empty() || !self.grabadas.is_empty() || !self.apartadas.is_empty()
    }

    /// Hoja para Nestbolt (y hacia arriba).
    fn hoja_nestbolt(&self) -> Value {
        let voltear = |anillo: &Vec<[f64; 2]>| -> Vec<[f64; 2]> { anillo.iter().map(|q| [q[0], self.alto - q[1]]).collect() };
        let poligonos = |anillos: &Anillos| -> Vec<Value> {
            geometria::exterior_y_huecos(anillos)
                .iter()
                .map(|(ext, huecos)| json!({ "outer": voltear(ext), "holes": huecos.iter().map(voltear).collect::<Vec<_>>() }))
                .collect()
        };
        let mut defectos = poligonos(&self.cortadas);
        defectos.extend(poligonos(&self.grabadas));
        defectos.extend(poligonos(&self.todas_apartadas()));
        let es_rectangulo_completo = self.contorno.len() == 1 && self.contorno[0].len() == 4 && self.tipo == "placa";
        json!({
            "id": format!("placa-{}", self.id),
            "width_mm": self.ancho, "height_mm": self.alto, "count": 1,
            "outline_mm": if es_rectangulo_completo { json!([]) } else { json!(poligonos(&self.contorno)) },
            "defects_mm": defectos,
        })
    }

    fn json(&self) -> Value {
        json!({
            "placa_id": self.id, "tipo": self.tipo, "ancho_mm": self.ancho, "alto_mm": self.alto,
            "contorno": self.contorno, "zonas_cortadas": self.cortadas, "zonas_grabadas": self.grabadas,
            "area_util_cm2": (self.area_util / 100.0).round(),
        })
    }
}

async fn placas_candidatas(st: &Estado, material_id: i32, ticket_id: i32) -> Resultado<Vec<Placa>> {
    placas_candidatas_que_caben(st, material_id, ticket_id, 0.0, 0.0, 0.0).await
}

/// Placas y pedacería donde las piezas podrían caber (área y medidas), de la más chica a la más
/// grande. Se descarta en la base ANTES del límite: así, aunque haya cientos de recortes chicos,
/// siempre se revisan los que sí sirven.
async fn placas_candidatas_que_caben(
    st: &Estado,
    material_id: i32,
    ticket_id: i32,
    area_min: f64,
    lado_mayor: f64,
    lado_menor: f64,
) -> Resultado<Vec<Placa>> {
    let filas = sqlx::query(
        "SELECT id, tipo, ancho_mm::float8 AS ancho, alto_mm::float8 AS alto, contorno, zonas_cortadas, zonas_grabadas,
                zonas_apartadas, area_util_mm2::float8 AS area
         FROM placas
         WHERE material_id = $1 AND (estado = 'disponible' OR (estado = 'reservada' AND reservada_ticket_id = $2))
           AND ancho_mm > 0 AND alto_mm > 0 AND area_util_mm2 > 0
           AND area_util_mm2 >= $3
           AND GREATEST(ancho_mm, alto_mm) >= $4 AND LEAST(ancho_mm, alto_mm) >= $5
         ORDER BY area_util_mm2, id LIMIT 60",
    )
    .bind(material_id)
    .bind(ticket_id)
    .bind(area_min)
    .bind(lado_mayor)
    .bind(lado_menor)
    .fetch_all(&st.pool)
    .await?;
    Ok(filas.iter().map(Placa::de_fila).collect())
}

async fn placa_por_id(st: &Estado, id: i32) -> Resultado<Placa> {
    let r = sqlx::query(
        "SELECT id, tipo, ancho_mm::float8 AS ancho, alto_mm::float8 AS alto, contorno, zonas_cortadas, zonas_grabadas,
                zonas_apartadas, area_util_mm2::float8 AS area FROM placas WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::no_encontrado(format!("Placa #{id} no existe")))?;
    Ok(Placa::de_fila(&r))
}

// ---------------------------------------------------------------- Nestbolt

/// Tiempo máximo de una corrida de Nestbolt. Sin límite, un archivo que Nestbolt no termina de
/// resolver dejaba detenida la bandeja entera: ningún otro pedido de TraceDraw recibía respuesta.
const NESTBOLT_MAX_SEG: u64 = 180;

async fn ejecutar(st: &Estado, args: &[&str], carpeta: &RutaFs) -> Resultado<(bool, String)> {
    let hijo = crate::proceso::tokio_sin_ventana(&mut tokio::process::Command::new(&st.cfg.nestbolt_bin))
        .args(args)
        .current_dir(carpeta)
        .kill_on_drop(true)
        .output();
    let salida = match tokio::time::timeout(std::time::Duration::from_secs(NESTBOLT_MAX_SEG), hijo).await {
        Ok(r) => r.map_err(|e| ApiError::interno(format!("No se pudo ejecutar Nestbolt ({}): {e}", st.cfg.nestbolt_bin.display())))?,
        Err(_) => {
            return Err(ApiError::solicitud(format!(
                "Nestbolt tardó más de {} minutos y se detuvo. Revisa que las piezas sean curvas cerradas (sin textos ni imágenes) y vuelve a mandarlo.",
                NESTBOLT_MAX_SEG / 60
            )))
        }
    };
    let texto = format!("{}{}", String::from_utf8_lossy(&salida.stdout), String::from_utf8_lossy(&salida.stderr));
    Ok((salida.status.success(), texto))
}

async fn leer_json(ruta: &RutaFs) -> Resultado<Value> {
    let t = tokio::fs::read_to_string(ruta).await?;
    serde_json::from_str(&t).map_err(|e| ApiError::interno(format!("JSON inválido en {}: {e}", ruta.display())))
}

/// Pide el acomodo para un conjunto de hojas. Devuelve (layout, reporte, carpeta de la etapa).
async fn anidar(
    st: &Estado,
    trabajo: &RutaFs,
    etapa: &str,
    piezas: &[(String, i64)],
    hojas: &[Value],
    p: &Parametros,
    modo: &str,
) -> Resultado<Option<(Value, Value, PathBuf)>> {
    let dir = trabajo.join(etapa);
    let _ = tokio::fs::remove_dir_all(&dir).await;
    let request = json!({
        "parts": piezas.iter().map(|(id, q)| json!({ "id": id, "quantity": q, "rotations": p.rotaciones })).collect::<Vec<_>>(),
        "sheets": hojas,
        "spacing_mm": p.separacion_mm,
        "edge_spacing_mm": p.margen_borde_mm,
        "mode": modo,
    });
    let ruta_req = trabajo.join(format!("request-{etapa}.json"));
    tokio::fs::write(&ruta_req, serde_json::to_vec_pretty(&request).unwrap()).await?;
    let segundos = format!("{}", p.segundos);
    let (ok, texto) = ejecutar(
        st,
        &["nest", "--library", "library.json", "--request", &format!("request-{etapa}.json"), "--out-dir", etapa, "--seconds", &segundos, "--seed", "1"],
        trabajo,
    )
    .await?;
    if !ok || !dir.join("layout.json").exists() {
        eprintln!("[acomodo] etapa {etapa} sin resultado: {}", texto.lines().rev().take(6).collect::<Vec<_>>().join(" | "));
        return Ok(None);
    }
    Ok(Some((leer_json(&dir.join("layout.json")).await?, leer_json(&dir.join("report.json")).await.unwrap_or(json!({})), dir)))
}

// ---------------------------------------------------------------- transformaciones

/// Matriz que lleva el diseño original (mm) a la placa (mm, y hacia abajo) según la colocación de Nestbolt.
fn matriz_colocacion(transform: &Value, alto_hoja: f64, dx: f64, dy: f64) -> Matriz {
    let t = transform.get("translation").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let tx = t.first().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let ty = t.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let th = transform.get("rotation_radians").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let (s, c) = th.sin_cos();
    Matriz::desde_funcion(move |x, y| {
        // Diseño → biblioteca de Nestbolt (y hacia arriba) → hoja → placa (y hacia abajo).
        let (lx, ly) = (x + dx, -(y + dy));
        let qx = c * lx - s * ly + tx;
        let qy = s * lx + c * ly + ty;
        (qx, alto_hoja - qy)
    })
}

struct Contexto {
    diseno: Diseno,
    dx: f64,
    dy: f64,
    /// part_id de Nestbolt → número de pieza del diseño.
    partes: Vec<(String, usize)>,
}

async fn cargar_contexto(st: &Estado, trabajo: &RutaFs, archivo_id: i32) -> Resultado<Contexto> {
    let ruta: String = sqlx::query_scalar("SELECT COALESCE(ruta_relativa, ruta_disco) FROM archivos_ticket WHERE id = $1")
        .bind(archivo_id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("El diseño del acomodo ya no existe"))?;
    let absoluta = if RutaFs::new(&ruta).is_absolute() { PathBuf::from(&ruta) } else { st.cfg.storage_dir.join(&ruta) };
    let datos = tokio::fs::read(&absoluta).await?;
    let colores = configuracion::cargar_colores(&st.pool).await?;
    let diseno = geometria::leer_diseno(&datos, &colores).map_err(ApiError::solicitud)?;
    let (_, dx, dy) = diseno.svg_contornos();
    let biblioteca = leer_json(&trabajo.join("library.json")).await?;
    let partes = biblioteca
        .get("parts")
        .and_then(|p| p.as_array())
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|p| {
            let id = p.get("id")?.as_str()?.to_string();
            let fuente = p.get("source")?.as_str()?;
            let numero = fuente.rsplit("#pieza-").next()?.parse::<usize>().ok()?;
            Some((id, numero))
        })
        .collect();
    Ok(Contexto { diseno, dx, dy, partes })
}

impl Contexto {
    fn numero_de(&self, part_id: &str) -> Option<usize> {
        self.partes.iter().find(|(p, _)| p == part_id).map(|(_, n)| *n)
    }
}

fn hoja_a_placa(layout: &Value) -> Vec<(String, i32)> {
    layout
        .get("sheets")
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|s| {
            let id = s.get("id")?.as_str()?.to_string();
            let placa = s.get("stock_id")?.as_str()?.strip_prefix("placa-")?.parse().ok()?;
            Some((id, placa))
        })
        .collect()
}

/// Colocaciones agrupadas por placa: (placa_id, [(número de pieza, matriz, índice de colocación)]).
async fn colocaciones_por_placa(st: &Estado, ctx: &Contexto, layout: &Value) -> Resultado<Vec<(Placa, Vec<(usize, Matriz, usize)>)>> {
    let hojas = hoja_a_placa(layout);
    let mut res: Vec<(Placa, Vec<(usize, Matriz, usize)>)> = Vec::new();
    for (i, col) in layout.get("placements").and_then(|p| p.as_array()).cloned().unwrap_or_default().iter().enumerate() {
        let hoja = col.get("sheet_id").and_then(|s| s.as_str()).unwrap_or("");
        let Some((_, placa_id)) = hojas.iter().find(|(h, _)| h == hoja) else { continue };
        let Some(numero) = col.get("part_id").and_then(|p| p.as_str()).and_then(|p| ctx.numero_de(p)) else { continue };
        if !res.iter().any(|(p, _)| p.id == *placa_id) {
            res.push((placa_por_id(st, *placa_id).await?, Vec::new()));
        }
        let entrada = res.iter_mut().find(|(p, _)| p.id == *placa_id).unwrap();
        let (dx, dy) = ctx.diseno.desplazamiento(numero);
        let m = matriz_colocacion(col.get("transform").unwrap_or(&Value::Null), entrada.0.alto, dx, dy);
        entrada.1.push((numero, m, i));
    }
    Ok(res)
}

// ---------------------------------------------------------------- respuesta para la pantalla

async fn respuesta_acomodo(st: &Estado, acomodo_id: i32) -> Resultado<Value> {
    let a = sqlx::query(
        "SELECT a.estado, a.ticket_id, a.material_id, a.copias, a.archivo_id, a.carpeta_trabajo, a.layout, a.validacion, a.medidas,
                a.minutos_estimados::float8 AS minutos, t.folio, m.nombre AS material FROM acomodos a JOIN tickets t ON t.id = a.ticket_id
         JOIN materiales m ON m.id = a.material_id WHERE a.id = $1",
    )
    .bind(acomodo_id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::no_encontrado("Acomodo no encontrado"))?;
    let trabajo = PathBuf::from(a.get::<String, _>("carpeta_trabajo"));
    let archivo_id: Option<i32> = a.get("archivo_id");
    let layout: Option<Value> = a.get("layout");
    let ctx = cargar_contexto(st, &trabajo, archivo_id.unwrap_or(0)).await?;
    let mut placas_json = Vec::new();
    let mut colocaciones = Vec::new();
    if let Some(layout) = &layout {
        for (placa, cols) in colocaciones_por_placa(st, &ctx, layout).await? {
            placas_json.push(placa.json());
            for (numero, m, indice) in cols {
                let col = &layout["placements"][indice];
                colocaciones.push(json!({
                    "indice": indice, "placa_id": placa.id, "pieza": numero, "matriz": m,
                    "part_id": col["part_id"], "copy_index": col["copy_index"], "sheet_id": col["sheet_id"],
                    "transform": col["transform"],
                }));
            }
        }
    }
    let piezas: Vec<Value> = ctx
        .diseno
        .piezas
        .iter()
        .map(|p| {
            json!({
                "numero": p.numero, "contorno": p.contorno, "caja": p.caja,
                "dx": ctx.diseno.desplazamiento(p.numero).0, "dy": ctx.diseno.desplazamiento(p.numero).1,
                "elementos": p.elementos.iter().filter(|e| e.imagen.is_none()).map(|e| json!({ "d": e.d, "fill": e.relleno, "stroke": e.trazo })).collect::<Vec<_>>(),
                "regiones_taller": ctx.diseno.regiones_taller(p.numero).iter().map(|r| &r.poligonos).collect::<Vec<_>>(),
            })
        })
        .collect();
    let pedidas = ctx.diseno.piezas.len() as i64 * a.get::<i32, _>("copias") as i64;
    Ok(json!({
        "id": acomodo_id, "estado": a.get::<String, _>("estado"), "ticket_id": a.get::<i32, _>("ticket_id"),
        "folio": a.get::<String, _>("folio"), "material_id": a.get::<i32, _>("material_id"), "material": a.get::<String, _>("material"),
        "copias": a.get::<i32, _>("copias"), "archivo_id": archivo_id,
        "desplazamiento": { "dx": ctx.dx, "dy": ctx.dy },
        "piezas": piezas, "placas": placas_json, "colocaciones": colocaciones,
        "piezas_pedidas": pedidas, "piezas_colocadas": colocaciones.len(),
        "validacion": a.get::<Option<Value>, _>("validacion"), "medidas": a.get::<Option<Value>, _>("medidas"),
        "minutos_estimados": a.get::<Option<f64>, _>("minutos"),
        "advertencias": ctx.diseno.analisis.advertencias,
    }))
}

pub async fn ver(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    Ok(Json(respuesta_acomodo(&st, id).await?))
}

pub async fn listar_por_ticket(State(st): State<Estado>, Path(ticket_id): Path<i32>) -> Resultado<Json<Value>> {
    let filas = sqlx::query(
        "SELECT a.id, a.estado, a.copias, a.material_id, m.nombre AS material, a.creado_en::text AS creado_en,
                COALESCE((a.validacion->>'valida')::boolean, false) AS valida, a.validacion->'problemas' AS problemas,
                a.placa_elegida_id, a.minutos_reales::float8 AS minutos, q.nombre AS maquina,
                (a.medidas->>'area_piezas_cm2')::float8 AS area_cm2, (a.medidas->>'piezas_svg')::int AS piezas
         FROM acomodos a JOIN materiales m ON m.id = a.material_id LEFT JOIN maquinas q ON q.id = a.maquina_id
         WHERE a.ticket_id = $1 AND a.estado <> 'cancelado' ORDER BY a.id DESC",
    )
    .bind(ticket_id)
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(json!(filas
        .iter()
        .map(|r| json!({ "id": r.get::<i32, _>("id"), "estado": r.get::<String, _>("estado"), "copias": r.get::<i32, _>("copias"),
                         "material_id": r.get::<i32, _>("material_id"), "material": r.get::<String, _>("material"),
                         "creado_en": r.get::<Option<String>, _>("creado_en"), "valida": r.get::<bool, _>("valida"),
                         "problemas": r.get::<Option<Value>, _>("problemas"), "placa_id": r.get::<Option<i32>, _>("placa_elegida_id"),
                         "minutos_laser": r.get::<Option<f64>, _>("minutos"), "maquina": r.get::<Option<String>, _>("maquina"),
                         "area_cm2": r.get::<Option<f64>, _>("area_cm2"), "piezas": r.get::<Option<i32>, _>("piezas") }))
        .collect::<Vec<_>>())))
}

// ---------------------------------------------------------------- acomodo hecho en TraceDraw
//
// 1. En el POS se elige el espacio (placa nueva o pedacería del material) y se genera la plantilla.
// 2. En TraceDraw se acomodan las piezas sobre la plantilla.
// 3. El script manda el SVG a la bandeja; aquí se valida con Nestbolt (margen interior y
//    separación del material) y, si está bien, se guarda en producción y se aparta la placa.
// 4. Al pasar el ticket a Listo se cierra el corte (máquina y tiempo de láser).

/// Lee de la plantilla: id de placa, folio y material. El contorno se llama
/// "pos-placa-<placa>__<folio>__m<material>".
pub fn datos_plantilla(texto: &str) -> (Option<i32>, Option<String>, Option<i32>) {
    let Some(i) = texto.find("pos-placa-") else { return (None, None, None) };
    let resto = &texto[i + "pos-placa-".len()..];
    let fin = resto.find(|c: char| c == '"' || c == '\'' || c.is_whitespace()).unwrap_or(resto.len());
    let partes: Vec<&str> = resto[..fin].split("__").collect();
    let placa = partes.first().and_then(|p| p.parse().ok());
    let folio = partes.get(1).map(|f| f.to_string()).filter(|f| !f.is_empty());
    let material = partes.get(2).and_then(|m| m.strip_prefix('m')).and_then(|m| m.parse().ok());
    (placa, folio, material)
}

fn ruta_d(anillos: &Anillos) -> String {
    anillos
        .iter()
        .filter(|a| a.len() >= 3)
        .map(|a| {
            let mut d = format!("M{:.3} {:.3}", a[0][0], a[0][1]);
            for q in &a[1..] {
                d.push_str(&format!(" L{:.3} {:.3}", q[0], q[1]));
            }
            d.push_str(" Z");
            d
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn svg_plantilla(placa: &Placa, folio: &str, material_id: i32, material: &str, p: &Parametros, color: &str) -> String {
    let contorno = if placa.contorno.is_empty() {
        vec![vec![[0.0, 0.0], [placa.ancho, 0.0], [placa.ancho, placa.alto], [0.0, placa.alto]]]
    } else {
        placa.contorno.clone()
    };
    let mut zonas = placa.cortadas.clone();
    zonas.extend(placa.grabadas.iter().cloned());
    zonas.extend(placa.todas_apartadas());
    let nota = format!(
        "{folio} · {material} · {} #{} · margen {} mm · separación {} mm",
        if placa.tipo == "retazo" { "retazo" } else { "placa" },
        placa.id,
        p.margen_borde_mm,
        p.separacion_mm
    );
    let escapar = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">
<!-- Plantilla del POS: acomoda tus piezas dentro de la placa (color del material). No muevas ni borres el contorno. Lo amarillo ya está cortado o apartado. -->
<path id="pos-placa-{id}__{folio}__m{mid}" d="{d}" fill="{color}" fill-rule="evenodd" stroke="none"/>
{zonas}<text id="pos-nota" x="2" y="-2" font-size="4" fill="#808080">{nota}</text>
</svg>
"##,
        w = placa.ancho,
        h = placa.alto,
        id = placa.id,
        folio = escapar(folio),
        mid = material_id,
        d = ruta_d(&contorno),
        zonas = if zonas.is_empty() { String::new() } else { format!("<path id=\"pos-zona\" d=\"{}\" fill=\"#ffff00\" stroke=\"none\"/>\n", ruta_d(&zonas)) },
        nota = escapar(&nota),
        color = escapar(color),
    )
}

/// Color con el que se dibuja el material en TraceDraw.
pub async fn color_material(st: &Estado, material_id: i32) -> String {
    // Manda el color que en TraceDraw se asignó a «Material del negocio».
    if let Some((hex, _)) = crate::configuracion::colores_tracedraw(&st.pool).await.into_iter().find(|(_, op)| op == "material") {
        return hex;
    }
    sqlx::query_scalar::<_, Option<String>>("SELECT color_relleno FROM materiales WHERE id = $1")
        .bind(material_id)
        .fetch_optional(&st.pool)
        .await
        .ok()
        .flatten()
        .flatten()
        .filter(|c| c.starts_with('#') && c.len() == 7)
        .unwrap_or_else(|| "#d9b38c".into())
}

/// Área útil = contorno − (cortado ∪ apartado). Actualiza la placa y su archivo placa-XXX.svg.
pub async fn actualizar_placa(st: &Estado, placa_id: i32) -> Resultado<()> {
    let placa = placa_por_id(st, placa_id).await?;
    let ocupado = geometria::unir_poligonos(&placa.cortadas, &placa.todas_apartadas());
    let libre = geometria::restar_poligonos(&placa.contorno, &ocupado);
    let area = geometria::area_poligonos(&libre);
    sqlx::query("UPDATE placas SET area_util_mm2 = $2, actualizado_en = now() WHERE id = $1").bind(placa_id).bind(area).execute(&st.pool).await?;
    let (material_id, nombre): (i32, String) =
        sqlx::query_as("SELECT m.id, m.nombre FROM placas p JOIN materiales m ON m.id = p.material_id WHERE p.id = $1").bind(placa_id).fetch_one(&st.pool).await?;
    let mut tx = st.pool.begin().await?;
    placas::sincronizar_stock_material(&mut tx, material_id).await?;
    tx.commit().await?;
    escribir_archivo_placa(st, placa_id, material_id, &nombre).await
}

/// Archivo vivo de cada placa: archivos/placas/<material>/placa-XXX.svg. Se sobrescribe con cada
/// apartado, cancelación o cierre: muestra solo el material que queda (lo usado va en amarillo).
async fn escribir_archivo_placa(st: &Estado, placa_id: i32, material_id: i32, material: &str) -> Resultado<()> {
    let placa = placa_por_id(st, placa_id).await?;
    let (p, _) = parametros(st, material_id).await?;
    let color = color_material(st, material_id).await;
    let svg = svg_plantilla(&placa, "", material_id, material, &p, &color);
    let carpeta = st.cfg.storage_dir.join("placas").join(crate::comun::slug(material));
    tokio::fs::create_dir_all(&carpeta).await?;
    tokio::fs::write(carpeta.join(format!("{}.svg", codigo_placa(placa_id))), svg).await?;
    Ok(())
}

/// Plantilla con las piezas ya puestas donde las acomodó Nestbolt (se pueden mover en TraceDraw).
/// Lleva los colores originales (incluido el cian) para que el cierre sepa qué es pedacería.
fn svg_con_piezas(placa: &Placa, folio: &str, material_id: i32, material: &str, p: &Parametros, color: &str, diseno: &Diseno, cols: &[(usize, Matriz, usize)]) -> String {
    let base = svg_plantilla(placa, folio, material_id, material, p, color);
    let mut piezas = String::new();
    for (numero, m, _) in cols {
        let Some(pz) = diseno.pieza(*numero) else { continue };
        piezas.push_str(&format!("<g transform=\"matrix({} {} {} {} {} {})\">\n", m.a, m.b, m.c, m.d, m.e, m.f));
        for e in pz.elementos.iter().filter(|e| e.imagen.is_none()) {
            piezas.push_str(&format!(
                "  <path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.2\" fill-rule=\"{}\"/>\n",
                e.d,
                e.relleno.as_deref().unwrap_or("none"),
                e.trazo.as_deref().unwrap_or("none"),
                if e.regla_nonzero { "nonzero" } else { "evenodd" }
            ));
        }
        piezas.push_str("</g>\n");
    }
    base.replacen("</svg>", &format!("{piezas}</svg>"), 1)
}

fn area_contorno(c: &[[f64; 2]]) -> f64 {
    (0..c.len()).map(|i| c[i][0] * c[(i + 1) % c.len()][1] - c[(i + 1) % c.len()][0] * c[i][1]).sum::<f64>().abs() / 2.0
}

/// Elige dónde cortar las piezas seleccionadas en TraceDraw: primero la pedacería más chica donde
/// caben (para gastarla), luego placas usadas y al final una placa nueva. Deja hasta 3 plantillas
/// en bandeja/para-tracedraw con el nombre de la placa (placa-XXX), la primera es la recomendada.
/// `varias`: None = «Elegir espacio» (los mejores espacios, uno por opción). Some(máx) = «Varias
/// pedacerías»: las piezas se reparten en pedacerías, de las más chicas a las más grandes, usando
/// como mucho `máx` pedacerías.
pub async fn recomendar(st: &Estado, ticket_id: i32, material_id: i32, archivo_id: i32, varias: Option<usize>) -> Resultado<Vec<Value>> {
    let folio: String = sqlx::query_scalar("SELECT folio FROM tickets WHERE id = $1").bind(ticket_id).fetch_one(&st.pool).await?;
    let (p, nombre_material) = parametros(st, material_id).await?;
    let trabajo = st.cfg.storage_dir.join("recomendaciones").join(format!("{folio}-{}", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    tokio::fs::create_dir_all(&trabajo).await?;
    let ruta: String = sqlx::query_scalar("SELECT COALESCE(ruta_relativa, ruta_disco) FROM archivos_ticket WHERE id = $1").bind(archivo_id).fetch_one(&st.pool).await?;
    let absoluta = if RutaFs::new(&ruta).is_absolute() { PathBuf::from(&ruta) } else { st.cfg.storage_dir.join(&ruta) };
    let datos = tokio::fs::read(&absoluta).await?;
    let colores = configuracion::cargar_colores(&st.pool).await?;
    let diseno = geometria::leer_diseno(&datos, &colores).map_err(ApiError::solicitud)?;
    if diseno.piezas.is_empty() {
        return Err(ApiError::solicitud("La selección no tiene piezas con contorno de corte cerrado."));
    }
    let (svg_contornos, _, _) = diseno.svg_contornos();
    tokio::fs::write(trabajo.join("contornos.svg"), &svg_contornos).await?;
    // svg_contornos dibuja siempre las piezas en #ff0000.
    let corte = String::from("#ff0000");
    let _ = &colores;
    let (ok, salida) = ejecutar(st, &["import", "contornos.svg", "--output", "library.json", "--colors", &corte], &trabajo).await?;
    if !ok {
        return Err(ApiError::interno(format!("Nestbolt no pudo leer las piezas: {}", salida.lines().last().unwrap_or(""))));
    }
    let ctx = cargar_contexto(st, &trabajo, archivo_id).await?;
    let biblioteca = leer_json(&trabajo.join("library.json")).await?;
    let piezas: Vec<(String, i64)> = biblioteca["parts"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| Some((x.get("id")?.as_str()?.to_string(), 1))).collect();
    let area_piezas: f64 = diseno.piezas.iter().map(|pz| area_contorno(&pz.contorno)).sum();
    let (mayor, menor) = diseno.piezas.iter().fold((0.0f64, 0.0f64), |(a, b), pz| (a.max(pz.caja.ancho.max(pz.caja.alto)), b.max(pz.caja.ancho.min(pz.caja.alto))));

    let mut opciones: Vec<(Vec<Placa>, Value)> = Vec::new();
    let mut info = String::new();
    if let Some(max) = varias {
        info = opciones_varias(st, &trabajo, &piezas, &diseno, &p, ticket_id, material_id, &nombre_material, area_piezas, max.clamp(1, 20), &mut opciones).await?;
    } else {
    // Candidatas: pedacería y placas usadas (de menor a mayor) y luego placas nuevas.
    let todas = placas_candidatas_que_caben(st, material_id, ticket_id, area_piezas * 1.02, mayor, menor).await?;
    let cabe = |c: &Placa| c.area_util >= area_piezas * 1.02 && c.ancho.max(c.alto) >= mayor && c.ancho.min(c.alto) >= menor;
    let mut orden: Vec<Placa> = todas.iter().filter(|c| c.usada() && cabe(c)).cloned().collect();
    orden.extend(todas.iter().filter(|c| !c.usada() && cabe(c)).take(1).cloned());
    let rapido = Parametros { margen_borde_mm: p.margen_borde_mm, separacion_mm: p.separacion_mm, rotaciones: p.rotaciones.clone(), segundos: p.segundos.min(4.0) };
    // De dos en dos (Nestbolt usa mucho procesador: más a la vez haría lenta la computadora).
    let lista: Vec<Placa> = orden.iter().take(8).cloned().collect();
    for par in lista.chunks(2) {
        if opciones.len() >= 3 {
            break;
        }
        let probar = |c: &Placa| {
            let etapa = format!("op{}", c.id);
            let hoja = c.hoja_nestbolt();
            let (trabajo, piezas, rapido) = (&trabajo, &piezas, &rapido);
            async move { anidar(st, trabajo, &etapa, piezas, &[hoja], rapido, "all").await }
        };
        let resultados = if par.len() == 2 {
            let (r0, r1) = tokio::join!(probar(&par[0]), probar(&par[1]));
            vec![(par[0].clone(), r0), (par[1].clone(), r1)]
        } else {
            vec![(par[0].clone(), probar(&par[0]).await)]
        };
        for (c, r) in resultados {
            if let Some((layout, _, _)) = r? {
                if opciones.len() < 3 && layout["placements"].as_array().map(|a| a.len()).unwrap_or(0) >= piezas.len() {
                    opciones.push((vec![c], layout));
                }
            }
        }
    }
    // Siempre que haya, una placa nueva como alternativa.
    if !opciones.iter().any(|(c, _)| !c[0].usada()) {
        if let Some(nueva) = todas.iter().find(|c| !c.usada() && cabe(c)) {
            if let Some((layout, _, _)) = anidar(st, &trabajo, "op-nueva", &piezas, &[nueva.hoja_nestbolt()], &rapido, "all").await? {
                if layout["placements"].as_array().map(|a| a.len()).unwrap_or(0) >= piezas.len() {
                    opciones.push((vec![nueva.clone()], layout));
                }
            }
        }
    }
    }
    if opciones.is_empty() {
        return Err(ApiError::solicitud(format!(
            "Las piezas no caben en ninguna placa ni pedacería disponible de {nombre_material}. Registra una compra o agrega una pedacería a mano en el material › Placas y pedacería."
        )));
    }

    // Plantillas anteriores de este ticket y material se reemplazan.
    let carpeta = st.cfg.bandeja_dir.join("para-tracedraw");
    tokio::fs::create_dir_all(&carpeta).await?;
    let prefijo = format!("{folio}__m{material_id}__");
    if let Ok(mut dir) = tokio::fs::read_dir(&carpeta).await {
        while let Ok(Some(e)) = dir.next_entry().await {
            if e.file_name().to_string_lossy().starts_with(&prefijo) {
                let _ = tokio::fs::remove_file(e.path()).await;
            }
        }
    }
    let color = color_material(st, material_id).await;
    let mut res = Vec::new();
    for (i, (placas_op, layout)) in opciones.iter().enumerate() {
        let varias = placas_op.len() > 1;
        let por_placa = colocaciones_por_placa(st, &ctx, layout).await?;
        let mut archivos_op: Vec<String> = Vec::new();
        let mut etiquetas: Vec<String> = Vec::new();
        let mut util = 0.0;
        let mut juntas: Vec<(String, f64, f64)> = Vec::new();
        for placa in placas_op {
            let Some((_, cols)) = por_placa.iter().find(|(pl, _)| pl.id == placa.id) else { continue };
            let svg = svg_con_piezas(placa, &folio, material_id, &nombre_material, &p, &color, &diseno, cols);
            if varias {
                juntas.push((svg, placa.ancho, placa.alto));
            } else {
                let tipo = if placa.tipo == "retazo" { "pedaceria" } else if placa.usada() { "placa-usada" } else { "placa-nueva" };
                let nombre = format!("{prefijo}{}-{tipo}{}__{}.svg", i + 1, if i == 0 { "-recomendada" } else { "" }, codigo_placa(placa.id));
                tokio::fs::write(carpeta.join(&nombre), svg).await?;
                archivos_op.push(nombre);
            }
            // Lo que ve el panel: la etiqueta de la placa (12) o de la pedacería (12.1: salió de la placa 12).
            let etiqueta: String = sqlx::query_scalar("SELECT etiqueta_placa($1)").bind(placa.id).fetch_one(&st.pool).await.unwrap_or_else(|_| codigo_placa(placa.id));
            etiquetas.push(etiqueta);
            util += placa.area_util;
        }
        // Varias pedacerías: un solo archivo con las placas una al lado de la otra (el panel lo trae de una vez).
        if varias && !juntas.is_empty() {
            let ids: Vec<String> = placas_op.iter().map(|c| c.id.to_string()).collect();
            let nombre = format!("{prefijo}{}-varias-pedacerias{}__placas-{}.svg", i + 1, if i == 0 { "-recomendada" } else { "" }, ids.join("-"));
            tokio::fs::write(carpeta.join(&nombre), unir_plantillas(&juntas, 20.0)).await?;
            archivos_op.push(nombre);
        }
        if archivos_op.is_empty() {
            continue;
        }
        let placa = &placas_op[0];
        let tipo = if varias { "varias-pedacerias" } else if placa.tipo == "retazo" { "pedaceria" } else if placa.usada() { "placa-usada" } else { "placa-nueva" };
        res.push(json!({
            "opcion": res.len() + 1, "archivo": archivos_op.join(";"), "placa_id": placa.id,
            "placas_ids": placas_op.iter().map(|c| c.id).collect::<Vec<_>>(),
            "codigo": etiquetas.join(" + "), "tipo": tipo,
            "area_util_cm2": (util / 100.0).round(), "sobrante_cm2": ((util - area_piezas) / 100.0).round(),
        }));
    }
    let lineas: Vec<String> = res
        .iter()
        .map(|o| format!("{}. {} ({}) · le sobran {} cm²", o["opcion"], o["archivo"].as_str().unwrap_or(""), o["tipo"].as_str().unwrap_or(""), o["sobrante_cm2"]))
        .collect();
    // Para el panel de TraceDraw: una opción por línea (archivo|tipo|placa|cm² útiles|cm² que sobran).
    let opciones_txt: Vec<String> = res
        .iter()
        .map(|o| format!("{}|{}|{}|{}|{}", o["archivo"].as_str().unwrap_or(""), o["tipo"].as_str().unwrap_or(""), o["codigo"].as_str().unwrap_or(""), o["area_util_cm2"], o["sobrante_cm2"]))
        .collect();
    let _ = tokio::fs::write(carpeta.join(format!("{folio}__opciones.txt")), opciones_txt.join("\n") + "\n").await;
    let _ = tokio::fs::remove_file(carpeta.join(format!("{folio}__varias-info.txt"))).await;
    if !info.is_empty() {
        let _ = tokio::fs::write(carpeta.join(format!("{folio}__varias-info.txt")), info + "\n").await;
    }
    let _ = tokio::fs::write(
        carpeta.join(format!("{prefijo}LEEME.txt")),
        format!("Plantillas para {folio} · {nombre_material}\nAbre la opción 1 (recomendada) u otra, acomoda y corre «POS · Acomodar».\n\n{}\n", lineas.join("\n")),
    )
    .await;
    notificar(&st.pool, "plantillas", &format!("Plantillas listas: {folio} · {nombre_material}"), &lineas.join(" | "), Some(ticket_id)).await;
    Ok(res)
}

// GET /api/acomodos/espacios?material_id=&ticket_id=
// Placas enteras y pedacería del material donde se puede acomodar.
pub async fn espacios(
    State(st): State<Estado>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Resultado<Json<Value>> {
    let material_id: i32 = q.get("material_id").and_then(|v| v.parse().ok()).ok_or_else(|| ApiError::solicitud("Falta material_id"))?;
    let ticket_id: i32 = q.get("ticket_id").and_then(|v| v.parse().ok()).unwrap_or(0);
    let lista = placas_candidatas(&st, material_id, ticket_id).await?;
    Ok(Json(json!(lista
        .iter()
        .map(|p| json!({
            "placa_id": p.id, "tipo": p.tipo, "usada": p.usada(), "ancho_mm": p.ancho, "alto_mm": p.alto,
            "area_util_cm2": (p.area_util / 100.0).round(),
            "etiqueta": format!("{} #{} · {}×{} cm · útil {} cm²",
                if p.tipo == "retazo" { "Pedacería" } else if p.usada() { "Placa usada" } else { "Placa nueva" },
                p.id, (p.ancho / 10.0).round(), (p.alto / 10.0).round(), (p.area_util / 100.0).round()),
        }))
        .collect::<Vec<_>>())))
}

// POST /api/acomodos/plantilla  { ticket_id, material_id, placa_id }
// Genera la plantilla para TraceDraw y la deja en bandeja/para-tracedraw/.
pub async fn plantilla(State(st): State<Estado>, Json(c): Json<Value>) -> Resultado<Json<Value>> {
    let ticket_id = como_i64(c.get("ticket_id")).ok_or_else(|| ApiError::solicitud("Guarda el ticket primero"))? as i32;
    let material_id = como_i64(c.get("material_id")).ok_or_else(|| ApiError::solicitud("Falta el material"))? as i32;
    let placa_id = match como_i64(c.get("placa_id")) {
        Some(p) => p as i32,
        None => placas_candidatas(&st, material_id, ticket_id)
            .await?
            .into_iter()
            .filter(|p| !p.usada())
            .map(|p| p.id)
            .next()
            .ok_or_else(|| ApiError::solicitud("No hay placas nuevas de este material: elige pedacería o registra una compra."))?,
    };
    let fila = sqlx::query("SELECT material_id, estado, reservada_ticket_id FROM placas WHERE id = $1")
        .bind(placa_id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Esa placa ya no existe"))?;
    if fila.get::<i32, _>("material_id") != material_id {
        return Err(ApiError::solicitud("Esa placa es de otro material"));
    }
    let estado: String = fila.get("estado");
    if !(estado == "disponible" || (estado == "reservada" && fila.get::<Option<i32>, _>("reservada_ticket_id") == Some(ticket_id))) {
        return Err(ApiError::solicitud("Esa placa ya está apartada para otro ticket"));
    }
    let placa = placa_por_id(&st, placa_id).await?;
    let (p, nombre_material) = parametros(&st, material_id).await?;
    let folio: String = sqlx::query_scalar("SELECT folio FROM tickets WHERE id = $1").bind(ticket_id).fetch_one(&st.pool).await?;
    let color = color_material(&st, material_id).await;
    let svg = svg_plantilla(&placa, &folio, material_id, &nombre_material, &p, &color);
    let carpeta = st.cfg.bandeja_dir.join("para-tracedraw");
    tokio::fs::create_dir_all(&carpeta).await?;
    let nombre = format!("{folio}__{}__placa-{placa_id}.svg", crate::comun::slug(&nombre_material));
    let ruta = carpeta.join(&nombre);
    tokio::fs::write(&ruta, &svg).await?;
    Ok(Json(json!({ "archivo": nombre, "ruta": ruta.to_string_lossy(), "svg": svg, "placa_id": placa_id })))
}

/// Crea el acomodo con las piezas tal como quedaron en TraceDraw y lo valida con Nestbolt.
/// Si cumple margen y separación, se confirma solo (se guarda en producción y se aparta la placa).
pub async fn acomodo_manual(
    st: &Estado,
    ticket_id: i32,
    material_id: i32,
    archivo_id: i32,
    original: &[u8],
    placa_hint: Option<i32>,
    usuario: &str,
) -> Resultado<(i32, bool)> {
    let texto = String::from_utf8_lossy(original);
    // Con varias placas en el dibujo, la del nombre del archivo es la que manda.
    let placa_id = placa_hint
        .or(datos_plantilla(&texto).0)
        .ok_or_else(|| ApiError::solicitud("No encontré la placa en el archivo: acomoda sobre la plantilla del POS (📐 A TraceDraw) sin borrar el contorno gris."))?;
    let fila = sqlx::query("SELECT material_id, estado, reservada_ticket_id FROM placas WHERE id = $1")
        .bind(placa_id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado(format!("La placa #{placa_id} ya no existe")))?;
    if fila.get::<i32, _>("material_id") != material_id {
        return Err(ApiError::solicitud("La plantilla es de otro material"));
    }
    let estado_placa: String = fila.get("estado");
    if !(estado_placa == "disponible" || (estado_placa == "reservada" && fila.get::<Option<i32>, _>("reservada_ticket_id") == Some(ticket_id))) {
        return Err(ApiError::solicitud(format!("La placa #{placa_id} ya se usó o está apartada para otro ticket: genera otra plantilla.")));
    }
    let placa = placa_por_id(st, placa_id).await?;
    let caja_placa = geometria::caja_anillos(&placa.contorno).unwrap_or(geometria::Caja { x: 0.0, y: 0.0, ancho: placa.ancho, alto: placa.alto });
    // Dónde quedó la plantilla en el SVG de TraceDraw (por si cambió el origen de la página).
    // La placa del dibujo debe ser la misma del POS (tamaño y forma); si no, se usaría material
    // que no existe y el inventario de placas y pedacería dejaría de cuadrar.
    let nombre_tipo = if placa.tipo == "retazo" { "la pedacería" } else { "la placa" };
    // El contorno de ESTA placa (puede haber otras en el dibujo): "pos-placa-<id>__…".
    let id_placa = format!("pos-placa-{placa_id}__");
    let (ax, ay) = match geometria::caja_por_id(original, &id_placa).or_else(|| geometria::caja_por_id(original, "pos-placa-")) {
        Some((_, c)) => {
            let tolerancia = (caja_placa.ancho.max(caja_placa.alto) * 0.005).max(1.0);
            if (c.ancho - caja_placa.ancho).abs() > tolerancia || (c.alto - caja_placa.alto).abs() > tolerancia {
                return Err(ApiError::solicitud(format!(
                    "La placa del dibujo no coincide con {nombre_tipo} #{placa_id} del POS: mide {:.1} × {:.1} cm y en el POS es de {:.1} × {:.1} cm. \
                     Estás usando un tamaño que no existe en el material. Usa «Nuevo» o «Elegir espacio» y no escales, gires ni cambies el contorno de la placa.",
                    c.ancho / 10.0, c.alto / 10.0, caja_placa.ancho / 10.0, caja_placa.alto / 10.0
                )));
            }
            let area_pos = geometria::area_poligonos(&placa.contorno);
            if let Some(area_dibujo) = geometria::area_por_id(original, &id_placa).or_else(|| geometria::area_por_id(original, "pos-placa-")) {
                if area_pos > 0.0 && ((area_dibujo - area_pos).abs() / area_pos) > 0.01 {
                    return Err(ApiError::solicitud(format!(
                        "La forma de la placa del dibujo no coincide con {nombre_tipo} #{placa_id} del POS ({:.0} cm² en el dibujo, {:.0} cm² en el POS). \
                         Estás usando una forma que no existe en el material. Usa «Nuevo» o «Elegir espacio» y no cambies el contorno.",
                        area_dibujo / 100.0, area_pos / 100.0
                    )));
                }
            }
            (caja_placa.x - c.x, caja_placa.y - c.y)
        }
        None => {
            return Err(ApiError::solicitud(
                "No encontré el contorno de la placa en el dibujo. Usa «Nuevo» o «Elegir espacio» del panel y no borres el contorno de la placa.",
            ))
        }
    };

    let id: i32 = sqlx::query_scalar(
        "INSERT INTO acomodos (ticket_id, material_id, archivo_id, copias, carpeta_trabajo, origen, placa_elegida_id)
         VALUES ($1, $2, $3, 1, '', 'tracedraw', $4) RETURNING id",
    )
    .bind(ticket_id)
    .bind(material_id)
    .bind(archivo_id)
    .bind(placa_id)
    .fetch_one(&st.pool)
    .await?;
    let trabajo = st.cfg.storage_dir.join("acomodos").join(format!("acomodo-{id}"));
    tokio::fs::create_dir_all(&trabajo).await?;
    sqlx::query("UPDATE acomodos SET carpeta_trabajo = $2 WHERE id = $1").bind(id).bind(trabajo.to_string_lossy().to_string()).execute(&st.pool).await?;

    let ruta: String = sqlx::query_scalar("SELECT COALESCE(ruta_relativa, ruta_disco) FROM archivos_ticket WHERE id = $1").bind(archivo_id).fetch_one(&st.pool).await?;
    let absoluta = if RutaFs::new(&ruta).is_absolute() { PathBuf::from(&ruta) } else { st.cfg.storage_dir.join(&ruta) };
    let datos = tokio::fs::read(&absoluta).await?;
    let colores = configuracion::cargar_colores(&st.pool).await?;
    let diseno = geometria::leer_diseno(&datos, &colores).map_err(ApiError::solicitud)?;
    if diseno.piezas.is_empty() {
        return Err(ApiError::solicitud("No hay piezas con contorno de corte cerrado sobre la placa."));
    }
    let (svg_contornos, _, _) = diseno.svg_contornos();
    tokio::fs::write(trabajo.join("contornos.svg"), &svg_contornos).await?;
    // svg_contornos dibuja siempre las piezas en #ff0000.
    let corte = String::from("#ff0000");
    let _ = &colores;
    let (ok, salida) = ejecutar(st, &["import", "contornos.svg", "--output", "library.json", "--colors", &corte], &trabajo).await?;
    if !ok {
        return Err(ApiError::interno(format!("Nestbolt no pudo leer las piezas: {}", salida.lines().last().unwrap_or(""))));
    }
    let biblioteca = leer_json(&trabajo.join("library.json")).await?;
    let partes: Vec<String> = biblioteca["parts"].as_array().cloned().unwrap_or_default().iter().filter_map(|p| Some(p.get("id")?.as_str()?.to_string())).collect();
    // Cada parte viene de "#pieza-N": su desplazamiento propio en el SVG de contornos.
    let numero_de_parte = |pid: &str| -> usize {
        biblioteca["parts"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p.get("id").and_then(|v| v.as_str()) == Some(pid)))
            .and_then(|p| p.get("source")?.as_str()?.rsplit("#pieza-").next()?.parse().ok())
            .unwrap_or(0)
    };
    let (p, _) = parametros(st, material_id).await?;
    let request = json!({
        "parts": partes.iter().map(|id| json!({ "id": id, "quantity": 1, "rotations": p.rotaciones })).collect::<Vec<_>>(),
        "sheets": [placa.hoja_nestbolt()],
        "spacing_mm": p.separacion_mm,
        "edge_spacing_mm": p.margen_borde_mm,
        "mode": "all",
    });
    tokio::fs::write(trabajo.join("request-manual.json"), serde_json::to_vec_pretty(&request).unwrap()).await?;
    // Colocación tal cual quedó en TraceDraw: diseño (x, y) → placa (x + ax, y + ay).
    let layout = json!({
        "version": 1, "units": "mm",
        "sheets": [{ "id": "sheet-0", "stock_id": format!("placa-{placa_id}") }],
        "placements": partes.iter().map(|pid| {
            let (dx, dy) = diseno.desplazamiento(numero_de_parte(pid));
            json!({
                "part_id": pid, "copy_index": 0, "sheet_id": "sheet-0",
                "transform": { "translation": [ax - dx, placa.alto + dy - ay], "rotation_radians": 0.0, "mirrored": false },
            })
        }).collect::<Vec<_>>(),
    });
    let validacion = validar_layout(st, &trabajo, "manual", &layout).await?;
    let mut estimado = configuracion::estimar(&st.pool, &diseno.analisis, Some(material_id), "normal", 1.0).await?;
    // Material que usan las piezas según el SVG (contorno exterior de cada una).
    let area_mm2: f64 = diseno
        .piezas
        .iter()
        .map(|pz| {
            let c = &pz.contorno;
            (0..c.len()).map(|i| c[i][0] * c[(i + 1) % c.len()][1] - c[(i + 1) % c.len()][0] * c[i][1]).sum::<f64>().abs() / 2.0
        })
        .sum();
    if let Some(o) = estimado.as_object_mut() {
        o.insert("area_piezas_cm2".into(), json!((area_mm2 / 100.0 * 10.0).round() / 10.0));
        o.insert("piezas_svg".into(), json!(diseno.piezas.len()));
    }
    sqlx::query("UPDATE acomodos SET layout = $2, validacion = $3, medidas = $4, minutos_estimados = $5, actualizado_en = now() WHERE id = $1")
        .bind(id)
        .bind(&layout)
        .bind(&validacion)
        .bind(&estimado)
        .bind(como_f64(estimado.get("minutos_estimados")))
        .execute(&st.pool)
        .await?;
    let valida = validacion["valida"].as_bool().unwrap_or(false);
    if valida {
        confirmar_interno(st, id, usuario, &json!([])).await?;
    }
    Ok((id, valida))
}

// POST /api/acomodos/:id/ajustar — Nestbolt reacomoda las piezas en la misma placa respetando
// margen interior y separación. Deja una copia para revisarla en TraceDraw.
pub async fn ajustar(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    let (trabajo, estado, ticket_id, material_id, _, archivo_id, _) = datos_acomodo(&st, id).await?;
    if estado != "propuesto" {
        return Err(ApiError::solicitud(format!("Este acomodo ya está {estado}")));
    }
    let layout: Value = sqlx::query_scalar("SELECT layout FROM acomodos WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
    let placa_id = hoja_a_placa(&layout).first().map(|(_, p)| *p).ok_or_else(|| ApiError::solicitud("El acomodo no tiene placa"))?;
    let placa = placa_por_id(&st, placa_id).await?;
    let (p, _) = parametros(&st, material_id).await?;
    let biblioteca = leer_json(&trabajo.join("library.json")).await?;
    let piezas: Vec<(String, i64)> = biblioteca["parts"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| Some((x.get("id")?.as_str()?.to_string(), 1))).collect();
    let mut resultado = anidar(&st, &trabajo, "ajuste", &piezas, &[placa.hoja_nestbolt()], &p, "all").await?;
    if resultado.is_none() {
        resultado = anidar(&st, &trabajo, "ajuste", &piezas, &[placa.hoja_nestbolt()], &p, "fill_area").await?;
    }
    let colocadas = resultado.as_ref().and_then(|(l, _, _)| l["placements"].as_array().map(|a| a.len())).unwrap_or(0);
    let Some((nuevo, _, _)) = resultado.filter(|_| colocadas >= piezas.len()) else {
        return Err(ApiError::solicitud("No caben todas las piezas en esta placa con el margen y la separación del material. Usa otra placa o pedacería."));
    };
    let validacion = validar_layout(&st, &trabajo, "ajuste", &nuevo).await?;
    sqlx::query("UPDATE acomodos SET layout = $2, validacion = $3, actualizado_en = now() WHERE id = $1").bind(id).bind(&nuevo).bind(&validacion).execute(&st.pool).await?;
    // Copia para abrirla en TraceDraw.
    let ctx = cargar_contexto(&st, &trabajo, archivo_id.unwrap_or(0)).await?;
    let colores = configuracion::cargar_colores(&st.pool).await?;
    let folio: String = sqlx::query_scalar("SELECT folio FROM tickets WHERE id = $1").bind(ticket_id).fetch_one(&st.pool).await?;
    if let Some((pl, cols)) = colocaciones_por_placa(&st, &ctx, &nuevo).await?.into_iter().next() {
        let colocaciones: Vec<(usize, Matriz)> = cols.iter().map(|(n, m, _)| (*n, *m)).collect();
        let svg = geometria::componer_svg(&ctx.diseno, &colocaciones, pl.ancho, pl.alto, &colores, None, &format!("{folio} · ajustado"));
        let carpeta = st.cfg.bandeja_dir.join("para-tracedraw");
        tokio::fs::create_dir_all(&carpeta).await?;
        let _ = tokio::fs::write(carpeta.join(format!("{folio}__ajustado__acomodo-{id}.svg")), svg).await;
    }
    Ok(Json(respuesta_acomodo(&st, id).await?))
}

// ---------------------------------------------------------------- validar y confirmar

async fn datos_acomodo(st: &Estado, id: i32) -> Resultado<(PathBuf, String, i32, i32, i32, Option<i32>, String)> {
    let a = sqlx::query("SELECT carpeta_trabajo, estado, ticket_id, material_id, copias, archivo_id, validacion FROM acomodos WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Acomodo no encontrado"))?;
    let etapa = a
        .get::<Option<Value>, _>("validacion")
        .and_then(|v| v.get("etapa").and_then(|e| e.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "etapa2".into());
    Ok((
        PathBuf::from(a.get::<String, _>("carpeta_trabajo")),
        a.get("estado"),
        a.get("ticket_id"),
        a.get("material_id"),
        a.get("copias"),
        a.get("archivo_id"),
        etapa,
    ))
}

/// Aplica a la colocación los cambios hechos a mano: { indice, transform }.
fn aplicar_cambios(layout: &mut Value, cambios: &Value) {
    for cambio in cambios.as_array().cloned().unwrap_or_default() {
        let Some(i) = cambio.get("indice").and_then(|v| v.as_u64()) else { continue };
        if let (Some(t), Some(col)) = (cambio.get("transform"), layout["placements"].get_mut(i as usize)) {
            col["transform"]["translation"] = t["translation"].clone();
            col["transform"]["rotation_radians"] = t["rotation_radians"].clone();
            col["transform"]["mirrored"] = json!(false);
        }
    }
}

async fn validar_layout(st: &Estado, trabajo: &RutaFs, etapa: &str, layout: &Value) -> Resultado<Value> {
    let ruta = trabajo.join("layout-editado.json");
    tokio::fs::write(&ruta, serde_json::to_vec_pretty(layout).unwrap()).await?;
    let (_, texto) = ejecutar(
        st,
        &["validate", "--library", "library.json", "--request", &format!("request-{etapa}.json"), "--layout", "layout-editado.json"],
        trabajo,
    )
    .await?;
    // La salida empieza con el reporte JSON; lo que sigue (si falla) es el mensaje de error.
    let inicio = texto.find('{').unwrap_or(0);
    let mut profundidad = 0i32;
    let mut fin = texto.len();
    for (i, ch) in texto[inicio..].char_indices() {
        match ch {
            '{' => profundidad += 1,
            '}' => {
                profundidad -= 1;
                if profundidad == 0 {
                    fin = inicio + i + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    let reporte: Value = serde_json::from_str(&texto[inicio..fin]).unwrap_or(json!({ "valid": false, "violations": [{ "message": texto }] }));
    let mensajes: Vec<String> = reporte["violations"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.get("message").and_then(|m| m.as_str()).map(traducir_violacion))
        .collect();
    Ok(json!({ "valida": reporte["valid"].as_bool().unwrap_or(false), "problemas": mensajes, "etapa": etapa, "reporte": reporte }))
}

fn traducir_violacion(m: &str) -> String {
    let n = m
        .split(':')
        .next()
        .and_then(|t| t.trim().strip_prefix("placement "))
        .and_then(|i| i.trim().parse::<usize>().ok())
        .map(|i| format!("Pieza {}", i + 1))
        .unwrap_or_else(|| "Una pieza".into());
    if m.contains("outside usable sheet") {
        format!("{n}: queda fuera del material útil")
    } else if m.contains("edge/defect clearance") {
        format!("{n}: muy pegada a la orilla o a una zona ya cortada")
    } else if m.contains("overlap") {
        format!("{n}: se encima con otra pieza")
    } else if m.contains("spacing") || m.contains("clearance") {
        format!("{n}: no respeta la separación entre piezas")
    } else {
        m.to_string()
    }
}

// POST /api/acomodos/:id/validar  { cambios: [{indice, transform}] }
pub async fn validar(State(st): State<Estado>, Path(id): Path<i32>, Json(c): Json<Value>) -> Resultado<Json<Value>> {
    let (trabajo, _, _, _, _, _, etapa) = datos_acomodo(&st, id).await?;
    let mut layout: Value = sqlx::query_scalar("SELECT layout FROM acomodos WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
    aplicar_cambios(&mut layout, c.get("cambios").unwrap_or(&json!([])));
    Ok(Json(validar_layout(&st, &trabajo, &etapa, &layout).await?))
}

// POST /api/acomodos/:id/confirmar  { cambios }
pub async fn confirmar(
    State(st): State<Estado>,
    Path(id): Path<i32>,
    axum::Extension(claims): axum::Extension<crate::auth::Claims>,
    Json(c): Json<Value>,
) -> Resultado<Json<Value>> {
    Ok(Json(confirmar_interno(&st, id, &claims.nombre, c.get("cambios").unwrap_or(&json!([]))).await?))
}

/// Guarda el SVG final por material (completo y uno por operación) en producción y aparta la placa.
async fn confirmar_interno(st: &Estado, id: i32, usuario: &str, cambios: &Value) -> Resultado<Value> {
    let st = st.clone();
    let (trabajo, estado, ticket_id, material_id, _copias, archivo_id, etapa) = datos_acomodo(&st, id).await?;
    if estado != "propuesto" {
        return Err(ApiError::solicitud(format!("Este acomodo ya está {estado}")));
    }
    let mut layout: Value = sqlx::query_scalar("SELECT layout FROM acomodos WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
    aplicar_cambios(&mut layout, cambios);
    let validacion = validar_layout(&st, &trabajo, &etapa, &layout).await?;
    if !validacion["valida"].as_bool().unwrap_or(false) {
        return Err(ApiError::solicitud(format!("El acomodo tiene problemas: {}", validacion["problemas"])));
    }

    let ctx = cargar_contexto(&st, &trabajo, archivo_id.unwrap_or(0)).await?;
    let colores = configuracion::cargar_colores(&st.pool).await?;
    let folio: String = sqlx::query_scalar("SELECT folio FROM tickets WHERE id = $1").bind(ticket_id).fetch_one(&st.pool).await?;
    let por_placa = colocaciones_por_placa(&st, &ctx, &layout).await?;
    let mut archivos_generados = Vec::new();
    let operaciones: Vec<String> = ctx
        .diseno
        .analisis
        .operaciones
        .iter()
        .filter(|o| matches!(o.medida, Some(geometria::Medida::Longitud) | Some(geometria::Medida::Area)))
        .map(|o| o.operacion.clone())
        .collect();

    for (placa, cols) in &por_placa {
        let colocaciones: Vec<(usize, Matriz)> = cols.iter().map(|(n, m, _)| (*n, *m)).collect();
        let base = format!("{}_acomodo{}_{}{}", folio, id, if placa.tipo == "retazo" { "retazo" } else { "placa" }, placa.id);
        let titulo = format!("{folio} · acomodo {id} · {} #{}", placa.tipo, placa.id);
        // Archivo completo (todas las operaciones) y uno por operación.
        let completo = geometria::componer_svg(&ctx.diseno, &colocaciones, placa.ancho, placa.alto, &colores, None, &titulo);
        let reg = archivos::guardar(
            &st,
            NuevoArchivo { ticket_id, etapa: "produccion", nombre: &format!("{base}.svg"), datos: completo.as_bytes(), material_id: Some(material_id), operacion: Some("acomodo"), acomodo_id: Some(id), subido_por: Some(usuario) },
        )
        .await?;
        archivos_generados.push(reg);
        for op in &operaciones {
            let svg = geometria::componer_svg(&ctx.diseno, &colocaciones, placa.ancho, placa.alto, &colores, Some(op), &titulo);
            archivos::guardar(
                &st,
                NuevoArchivo { ticket_id, etapa: "produccion", nombre: &format!("{base}_{op}.svg"), datos: svg.as_bytes(), material_id: Some(material_id), operacion: Some(op), acomodo_id: Some(id), subido_por: Some(usuario) },
            )
            .await?;
        }
    }

    // Se aparta solo la huella de las piezas (como si ya estuvieran cortadas); el resto de la placa
    // sigue libre para otros trabajos.
    let ids: Vec<i32> = por_placa.iter().map(|(p, _)| p.id).collect();
    let mut huellas_acomodo: Vec<Value> = Vec::new();
    let mut tx = st.pool.begin().await?;
    for (placa, cols) in &por_placa {
        let mut huellas: Anillos = Vec::new();
        for (numero, m, _) in cols {
            if let Some(p) = ctx.diseno.pieza(*numero) {
                huellas.extend(geometria::transformar_anillos(&[p.contorno.clone()], m));
            }
        }
        let huellas = geometria::unir_poligonos(&huellas, &[]);
        huellas_acomodo.push(json!({ "placa_id": placa.id, "anillos": huellas }));
        sqlx::query(
            "UPDATE placas SET zonas_apartadas = COALESCE(zonas_apartadas, '[]'::jsonb) || jsonb_build_array(jsonb_build_object('acomodo_id', $2, 'ticket_id', $3, 'anillos', $4)),
                actualizado_en = now() WHERE id = $1",
        )
        .bind(placa.id)
        .bind(id)
        .bind(ticket_id)
        .bind(json!(huellas))
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("UPDATE acomodos SET estado = 'confirmado', layout = $2, validacion = $3, placas_ids = $4, huellas = $5, actualizado_en = now() WHERE id = $1")
        .bind(id)
        .bind(&layout)
        .bind(&validacion)
        .bind(&ids)
        .bind(json!(huellas_acomodo))
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE tickets SET estado_produccion = 'por_cortar'::estado_produccion WHERE id = $1 AND estado_produccion::text IN ('pendiente', 'cotizacion', 'por_disenar')")
        .bind(ticket_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    for pid in &ids {
        actualizar_placa(&st, *pid).await?;
    }
    // Lo apartado en la placa reemplaza al apartado por área de ese material.
    placas::recalcular_reservas_ticket(&st.pool, ticket_id).await?;
    let mut resp = respuesta_acomodo(&st, id).await?;
    resp["archivos_generados"] = json!(archivos_generados);
    Ok(resp)
}

// POST /api/acomodos/:id/cancelar
pub async fn cancelar(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    let mut tx = st.pool.begin().await?;
    let estado: String = sqlx::query_scalar("SELECT estado FROM acomodos WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Acomodo no encontrado"))?;
    if estado == "cortado" {
        return Err(ApiError::solicitud("Este acomodo ya se cortó; no se puede cancelar."));
    }
    sqlx::query("UPDATE placas SET estado = 'disponible', reservada_ticket_id = NULL, reservada_acomodo_id = NULL WHERE reservada_acomodo_id = $1 AND estado = 'reservada'")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let tocadas: Vec<i32> = sqlx::query_scalar(
        "UPDATE placas SET zonas_apartadas = COALESCE((SELECT jsonb_agg(z) FROM jsonb_array_elements(zonas_apartadas) z WHERE (z->>'acomodo_id')::int <> $1), '[]'::jsonb)
         WHERE zonas_apartadas @> jsonb_build_array(jsonb_build_object('acomodo_id', $1)) RETURNING id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query("UPDATE acomodos SET estado = 'cancelado', actualizado_en = now() WHERE id = $1").bind(id).execute(&mut *tx).await?;
    let ticket_id: i32 = sqlx::query_scalar("SELECT ticket_id FROM acomodos WHERE id = $1").bind(id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    for pid in tocadas {
        actualizar_placa(&st, pid).await?;
    }
    placas::recalcular_reservas_ticket(&st.pool, ticket_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- cierre de corte

struct PlanCierre {
    placas: Vec<PlanPlaca>,
}

struct PlanPlaca {
    placa: Placa,
    /// Lo que deja de servir en la placa (huecos nuevos + todo lo que ya no está unido a la placa).
    nuevas_cortadas: Anillos,
    piezas_sueltas: Vec<PiezaSuelta>,
    area_util_restante: f64,
}

/// Medida a partir de la cual un pedazo de este material ya es merma (se configura en cada
/// material; vacío = todo se guarda como pedacería: hay materiales caros donde lo chico sirve).
#[derive(Clone, Copy, Default)]
struct UmbralMerma {
    lado_mm: Option<f64>,
    area_mm2: Option<f64>,
}

async fn umbral_merma(st: &Estado, material_id: i32) -> UmbralMerma {
    let fila = sqlx::query("SELECT tamano_merma_mm::float8 AS lado, merma_area_cm2::float8 AS area FROM materiales WHERE id = $1")
        .bind(material_id)
        .fetch_optional(&st.pool)
        .await
        .ok()
        .flatten();
    match fila {
        Some(f) => UmbralMerma {
            lado_mm: f.get::<Option<f64>, _>("lado").filter(|v| *v > 0.0),
            area_mm2: f.get::<Option<f64>, _>("area").filter(|v| *v > 0.0).map(|v| v * 100.0),
        },
        None => UmbralMerma::default(),
    }
}

/// ¿Se guarda como pedacería un pedazo suelto, o se propone como merma? (se puede cambiar en el cierre).
fn sirve_como_pedaceria(anillos: &Anillos, area: f64, u: UmbralMerma) -> bool {
    if area <= 0.0 {
        return false;
    }
    if u.area_mm2.map(|a| area < a).unwrap_or(false) {
        return false;
    }
    match (u.lado_mm, geometria::caja_anillos(anillos)) {
        (Some(l), Some(c)) => c.ancho.min(c.alto) >= l,
        _ => true,
    }
}

struct PiezaSuelta {
    id: String,
    origen: &'static str, // "taller" (cian) | "hueco" (dentro de una pieza) | "placa" (parte de la placa que quedó separada)
    anillos: Anillos,
    grabadas: Anillos,
    guardar_por_defecto: bool,
    area: f64,
}

async fn planear_cierre(st: &Estado, id: i32) -> Resultado<(PlanCierre, i32, i32)> {
    let (trabajo, estado, ticket_id, material_id, _, archivo_id, _) = datos_acomodo(st, id).await?;
    if estado != "confirmado" {
        return Err(ApiError::solicitud(match estado.as_str() {
            "propuesto" => "Primero confirma el acomodo".to_string(),
            "cortado" => "Este corte ya se cerró".to_string(),
            otro => format!("Este acomodo está {otro}"),
        }));
    }
    let layout: Value = sqlx::query_scalar("SELECT layout FROM acomodos WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
    let ctx = cargar_contexto(st, &trabajo, archivo_id.unwrap_or(0)).await?;
    let umbral = umbral_merma(st, material_id).await;
    let mut plan = PlanCierre { placas: Vec::new() };
    for (placa, cols) in colocaciones_por_placa(st, &ctx, &layout).await? {
        let mut huellas: Anillos = Vec::new();
        let mut sueltas = Vec::new();
        for (numero, m, indice) in &cols {
            let Some(p) = ctx.diseno.pieza(*numero) else { continue };
            // Todo lo que está dentro del contorno exterior sale de la placa.
            huellas.extend(geometria::transformar_anillos(&[p.contorno.clone()], m));
            for (k, r) in ctx.diseno.regiones_taller(*numero).iter().enumerate() {
                let anillos = geometria::transformar_anillos(&r.poligonos, m);
                sueltas.push(PiezaSuelta {
                    id: format!("t{indice}-{k}"),
                    origen: "taller",
                    area: geometria::area_poligonos(&anillos),
                    grabadas: geometria::transformar_anillos(&r.zonas_grabadas, m),
                    anillos,
                    guardar_por_defecto: true,
                });
            }
        }
        // Lo que queda dentro de los cortes interiores (el triángulo de una A) también es material del
        // taller: se guarda como pedacería aparte, porque ya no se puede volver a poner en su lugar.
        for (numero, m, indice) in &cols {
            for (k, r) in ctx.diseno.huecos_pieza(*numero).iter().enumerate() {
                let anillos = geometria::transformar_anillos(&r.poligonos, m);
                // Si Nestbolt metió otra pieza en el hueco, esa parte no queda libre.
                let otras: Anillos = cols
                    .iter()
                    .filter(|(_, _, i)| i != indice)
                    .filter_map(|(n, mm, _)| ctx.diseno.pieza(*n).map(|p| geometria::transformar_anillos(&[p.contorno.clone()], mm)))
                    .flatten()
                    .collect();
                let libre = if otras.is_empty() { anillos } else { geometria::restar_poligonos(&anillos, &otras) };
                for (j, comp) in geometria::separar_componentes(&libre).into_iter().enumerate() {
                    let area = geometria::area_poligonos(&comp);
                    if area < 100.0 {
                        continue; // barrenos y detalles: no se listan
                    }
                    sueltas.push(PiezaSuelta {
                        id: format!("h{indice}-{k}-{j}"),
                        origen: "hueco",
                        guardar_por_defecto: sirve_como_pedaceria(&comp, area, umbral),
                        area,
                        grabadas: Vec::new(),
                        anillos: comp,
                    });
                }
            }
        }
        let cortadas = geometria::unir_poligonos(&placa.cortadas, &huellas);
        let resto = geometria::restar_poligonos(&placa.contorno, &cortadas);
        let componentes = geometria::separar_componentes(&resto);
        // La parte más grande sigue siendo la placa; lo demás que quedó separado es suelto.
        let (principal, separados) = match componentes.split_first() {
            Some((p, s)) => (p.clone(), s.to_vec()),
            None => (Vec::new(), Vec::new()),
        };
        for (k, comp) in separados.into_iter().enumerate() {
            let area = geometria::area_poligonos(&comp);
            if area < 100.0 {
                continue;
            }
            sueltas.push(PiezaSuelta {
                id: format!("p{}-{k}", placa.id),
                origen: "placa",
                guardar_por_defecto: sirve_como_pedaceria(&comp, area, umbral),
                area,
                anillos: comp,
                grabadas: Vec::new(),
            });
        }
        let nuevas_cortadas = if principal.is_empty() { placa.contorno.clone() } else { geometria::restar_poligonos(&placa.contorno, &principal) };
        // Lo apartado por otros trabajos sigue sin estar libre.
        let area_util_restante = if principal.is_empty() {
            0.0
        } else {
            geometria::area_poligonos(&geometria::restar_poligonos(&principal, &placa.apartadas_sin(id)))
        };
        plan.placas.push(PlanPlaca { placa, nuevas_cortadas, piezas_sueltas: sueltas, area_util_restante });
    }
    Ok((plan, ticket_id, material_id))
}

// GET /api/acomodos/:id/cierre
pub async fn previsualizar_cierre(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    let (plan, _, _) = planear_cierre(&st, id).await?;
    let minutos: Option<f64> = sqlx::query_scalar("SELECT minutos_estimados::float8 FROM acomodos WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
    Ok(Json(json!({
        "acomodo_id": id,
        "minutos_estimados": minutos,
        "placas": plan.placas.iter().map(|p| json!({
            "placa_id": p.placa.id, "tipo": p.placa.tipo, "ancho_mm": p.placa.ancho, "alto_mm": p.placa.alto,
            "contorno": p.placa.contorno, "zonas_cortadas": p.nuevas_cortadas, "zonas_grabadas": p.placa.grabadas,
            "area_util_restante_cm2": (p.area_util_restante / 100.0).round(),
            "piezas_sueltas": p.piezas_sueltas.iter().map(|s| json!({
                "id": s.id, "origen": s.origen, "anillos": s.anillos, "zonas_grabadas": s.grabadas,
                "area_cm2": (s.area / 100.0 * 10.0).round() / 10.0, "caja": geometria::caja_anillos(&s.anillos),
                "guardar": s.guardar_por_defecto,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })))
}

// POST /api/acomodos/:id/cierre  { piezas: [{id, guardar}], minutos_reales }
pub async fn cerrar(State(st): State<Estado>, Path(id): Path<i32>, Json(c): Json<Value>) -> Resultado<Json<Value>> {
    let (plan, ticket_id, material_id) = planear_cierre(&st, id).await?;
    let decisiones = c.get("piezas").and_then(|p| p.as_array()).cloned().unwrap_or_default();
    let decide = |pid: &str, defecto: bool| -> bool {
        decisiones
            .iter()
            .find(|d| d.get("id").and_then(|v| v.as_str()) == Some(pid))
            .and_then(|d| d.get("guardar").and_then(|g| g.as_bool()))
            .unwrap_or(defecto)
    };
    let minutos_reales = como_f64(c.get("minutos_reales"))
        .filter(|m| *m > 0.0)
        .ok_or_else(|| ApiError::solicitud("Escribe el tiempo de láser (minutos)"))?;
    let maquina_id = como_i64(c.get("maquina_id")).ok_or_else(|| ApiError::solicitud("Elige la máquina con la que se hizo"))? as i32;
    let activa: Option<bool> = sqlx::query_scalar("SELECT activo FROM maquinas WHERE id = $1").bind(maquina_id).fetch_optional(&st.pool).await?;
    if activa != Some(true) {
        return Err(ApiError::solicitud("Esa máquina no existe o está desactivada"));
    }
    let mut tx = st.pool.begin().await?;
    let mut nuevos_retazos = Vec::new();
    let mut mermas = 0;
    for pp in &plan.placas {
        let area = pp.area_util_restante;
        let estado = if area < 100.0 { "agotada" } else { "disponible" };
        sqlx::query(
            "UPDATE placas SET zonas_cortadas = $2, area_util_mm2 = $3, estado = $4, reservada_ticket_id = NULL,
                reservada_acomodo_id = NULL, actualizado_en = now(),
                zonas_apartadas = COALESCE((SELECT jsonb_agg(z) FROM jsonb_array_elements(zonas_apartadas) z WHERE (z->>'acomodo_id')::int <> $5), '[]'::jsonb)
             WHERE id = $1",
        )
        .bind(pp.placa.id)
        .bind(json!(pp.nuevas_cortadas))
        .bind(area)
        .bind(estado)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        for s in &pp.piezas_sueltas {
            if !decide(&s.id, s.guardar_por_defecto) || s.area < 1.0 {
                mermas += 1;
                continue;
            }
            let (anillos, ox, oy) = geometria::llevar_a_origen(&s.anillos);
            let grabadas: Anillos = s.grabadas.iter().map(|a| a.iter().map(|q| [q[0] - ox, q[1] - oy]).collect()).collect();
            let caja = geometria::caja_anillos(&anillos).unwrap();
            let nuevo = placas::crear_placa(
                &mut tx,
                material_id,
                "retazo",
                caja.ancho,
                caja.alto,
                &anillos,
                &grabadas,
                "corte",
                json!({ "placa_padre_id": pp.placa.id, "ticket_origen_id": ticket_id }),
            )
            .await?;
            nuevos_retazos.push(json!({ "id": nuevo, "ancho_mm": (caja.ancho * 10.0).round() / 10.0, "alto_mm": (caja.alto * 10.0).round() / 10.0 }));
        }
    }
    sqlx::query("UPDATE acomodos SET estado = 'cortado', minutos_reales = $2, maquina_id = $3, actualizado_en = now() WHERE id = $1")
        .bind(id)
        .bind(minutos_reales)
        .bind(maquina_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE reservas_material SET estado = 'consumida', actualizado_en = now() WHERE ticket_id = $1 AND material_id = $2 AND estado = 'reservada'")
        .bind(ticket_id)
        .bind(material_id)
        .execute(&mut *tx)
        .await?;
    placas::sincronizar_stock_material(&mut tx, material_id).await?;
    tx.commit().await?;
    let nombre_material: String = sqlx::query_scalar("SELECT nombre FROM materiales WHERE id = $1").bind(material_id).fetch_one(&st.pool).await?;
    for pp in &plan.placas {
        escribir_archivo_placa(&st, pp.placa.id, material_id, &nombre_material).await?;
    }
    for r in &nuevos_retazos {
        if let Some(rid) = r["id"].as_i64() {
            escribir_archivo_placa(&st, rid as i32, material_id, &nombre_material).await?;
        }
    }

    let folio: String = sqlx::query_scalar("SELECT folio FROM tickets WHERE id = $1").bind(ticket_id).fetch_one(&st.pool).await?;
    notificar(
        &st.pool,
        "corte_cerrado",
        &format!("Corte cerrado en {folio}"),
        &format!("{} retazo(s) nuevos en pedacería, {} pieza(s) como merma.", nuevos_retazos.len(), mermas),
        Some(ticket_id),
    )
    .await;
    Ok(Json(json!({ "acomodo_id": id, "retazos_nuevos": nuevos_retazos, "mermas": mermas })))
}


// ---------------------------------------------------------------- historial de placas

/// Huella de un acomodo en cada placa: la guardada al confirmar o, en acomodos viejos, recalculada.
async fn huellas_de(st: &Estado, id: i32) -> Resultado<Vec<(i32, Anillos)>> {
    let r = sqlx::query("SELECT huellas, layout, archivo_id, carpeta_trabajo FROM acomodos WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Acomodo no encontrado"))?;
    if let Some(h) = r.get::<Option<Value>, _>("huellas") {
        let lista: Vec<(i32, Anillos)> = h
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|x| Some((como_i64(x.get("placa_id"))? as i32, serde_json::from_value(x.get("anillos")?.clone()).ok()?)))
            .collect();
        if !lista.is_empty() {
            return Ok(lista);
        }
    }
    let layout: Option<Value> = r.get("layout");
    let archivo_id: Option<i32> = r.get("archivo_id");
    let (Some(layout), Some(archivo_id)) = (layout, archivo_id) else { return Ok(Vec::new()) };
    let trabajo = PathBuf::from(r.get::<String, _>("carpeta_trabajo"));
    let Ok(ctx) = cargar_contexto(st, &trabajo, archivo_id).await else { return Ok(Vec::new()) };
    let mut res = Vec::new();
    for (placa, cols) in colocaciones_por_placa(st, &ctx, &layout).await? {
        let mut h: Anillos = Vec::new();
        for (numero, m, _) in cols {
            if let Some(p) = ctx.diseno.pieza(numero) {
                h.extend(geometria::transformar_anillos(&[p.contorno.clone()], &m));
            }
        }
        res.push((placa.id, geometria::unir_poligonos(&h, &[])));
    }
    Ok(res)
}

// GET /api/placas/:id/historial — cada uso de la placa (ticket, fecha, máquina) con su huella.
pub async fn historial_placa(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    let placa = placa_por_id(&st, id).await?;
    let filas = sqlx::query(
        "SELECT a.id, a.estado, a.ticket_id, t.folio, a.creado_en::text AS creado, a.actualizado_en::text AS actualizado,
                a.revertido_en::text AS revertido, a.minutos_reales::float8 AS minutos, mq.nombre AS maquina
         FROM acomodos a JOIN tickets t ON t.id = a.ticket_id LEFT JOIN maquinas mq ON mq.id = a.maquina_id
         WHERE $1 = ANY(a.placas_ids) OR a.placa_elegida_id = $1
         ORDER BY a.id DESC",
    )
    .bind(id)
    .fetch_all(&st.pool)
    .await?;
    let mut eventos = Vec::new();
    for f in &filas {
        let aid: i32 = f.get("id");
        let estado: String = f.get("estado");
        if estado == "propuesto" {
            continue;
        }
        let huella: Anillos = huellas_de(&st, aid).await?.into_iter().filter(|(p, _)| *p == id).flat_map(|(_, a)| a).collect();
        let hijos: Vec<Value> = sqlx::query("SELECT id, estado, area_util_mm2::float8 AS area FROM placas WHERE placa_padre_id = $1 AND ticket_origen_id = $2")
            .bind(id)
            .bind(f.get::<i32, _>("ticket_id"))
            .fetch_all(&st.pool)
            .await?
            .iter()
            .map(|h| json!({ "id": h.get::<i32, _>("id"), "estado": h.get::<String, _>("estado"), "area_cm2": (h.get::<f64, _>("area") / 100.0).round() }))
            .collect();
        eventos.push(json!({
            "acomodo_id": aid, "estado": estado, "ticket_id": f.get::<i32, _>("ticket_id"), "folio": f.get::<String, _>("folio"),
            "creado": f.get::<Option<String>, _>("creado"), "actualizado": f.get::<Option<String>, _>("actualizado"),
            "revertido": f.get::<Option<String>, _>("revertido"),
            "maquina": f.get::<Option<String>, _>("maquina"), "minutos": f.get::<Option<f64>, _>("minutos"),
            "huella": huella, "area_huella_cm2": (geometria::area_poligonos(&huella) / 100.0).round(),
            "retazos_hijos": hijos,
        }));
    }
    let bajas: Vec<Value> = sqlx::query(
        "SELECT motivo, area_mm2, costo::float8 AS costo, usuario, creado_en::text AS fecha, restaurado_en::text AS restaurado
         FROM placas_bajas WHERE placa_id = $1 ORDER BY id DESC",
    )
    .bind(id)
    .fetch_all(&st.pool)
    .await?
    .iter()
    .map(|b| {
        json!({
            "motivo": b.get::<String, _>("motivo"), "area_cm2": (b.get::<f64, _>("area_mm2") / 100.0).round(),
            "costo": b.get::<f64, _>("costo"), "usuario": b.get::<Option<String>, _>("usuario"),
            "fecha": b.get::<Option<String>, _>("fecha"), "restaurado": b.get::<Option<String>, _>("restaurado"),
        })
    })
    .collect();
    let estado: String = sqlx::query_scalar("SELECT estado FROM placas WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
    Ok(Json(json!({ "placa": placa.json(), "estado": estado, "eventos": eventos, "bajas": bajas })))
}

// POST /api/acomodos/:id/revertir — deshace un corte cerrado: la huella vuelve a ser material
// (se «rellena» lo cortado), los retazos que salieron de ese corte se dan de baja y el acomodo
// queda «revertido». Sirve para corregir un corte que en realidad no se hizo en esa placa.
pub async fn revertir(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    let a = sqlx::query("SELECT estado, ticket_id, material_id FROM acomodos WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Acomodo no encontrado"))?;
    let estado: String = a.get("estado");
    let ticket_id: i32 = a.get("ticket_id");
    let material_id: i32 = a.get("material_id");
    if estado == "confirmado" || estado == "propuesto" {
        return Err(ApiError::solicitud("Este acomodo aún no se corta: usa «Cancelar acomodo»."));
    }
    if estado != "cortado" {
        return Err(ApiError::solicitud(format!("Este acomodo está {estado}: no hay corte que revertir.")));
    }
    let huellas = huellas_de(&st, id).await?;
    if huellas.is_empty() {
        return Err(ApiError::solicitud("No pude reconstruir la huella de este corte (falta su diseño). Ajusta la placa a mano."));
    }
    // Los retazos que salieron de este corte deben seguir sin usar.
    let mut hijos: Vec<i32> = Vec::new();
    for (pid, _) in &huellas {
        let filas = sqlx::query("SELECT id, estado FROM placas WHERE placa_padre_id = $1 AND ticket_origen_id = $2")
            .bind(pid)
            .bind(ticket_id)
            .fetch_all(&st.pool)
            .await?;
        for f in filas {
            let e: String = f.get("estado");
            let hid: i32 = f.get("id");
            if e == "reservada" || e == "agotada" {
                return Err(ApiError::solicitud(format!(
                    "El retazo #{hid} que salió de este corte ya se usó en otro trabajo. Revierte o cancela ese trabajo primero."
                )));
            }
            hijos.push(hid);
        }
    }
    let mut tx = st.pool.begin().await?;
    for (pid, huella) in &huellas {
        let placa = placa_por_id(&st, *pid).await?;
        let nuevas = geometria::restar_poligonos(&placa.cortadas, huella);
        sqlx::query("UPDATE placas SET zonas_cortadas = $2, estado = CASE WHEN estado = 'agotada' THEN 'disponible' ELSE estado END, actualizado_en = now() WHERE id = $1")
            .bind(pid)
            .bind(json!(nuevas))
            .execute(&mut *tx)
            .await?;
    }
    for hid in &hijos {
        sqlx::query("UPDATE placas SET estado = 'baja', actualizado_en = now(), notas = COALESCE(notas, '') || ' (corte revertido)' WHERE id = $1")
            .bind(hid)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE acomodos SET estado = 'revertido', revertido_en = now(), actualizado_en = now() WHERE id = $1").bind(id).execute(&mut *tx).await?;
    placas::sincronizar_stock_material(&mut tx, material_id).await?;
    tx.commit().await?;
    for (pid, _) in &huellas {
        actualizar_placa(&st, *pid).await?;
    }
    Ok(Json(json!({ "placas": huellas.iter().map(|(p, _)| p).collect::<Vec<_>>(), "retazos_dados_de_baja": hijos })))
}

// POST /api/placas/:id/eliminar — quita un retazo o placa que ya no existe (fantasma). Si estaba
// apartada para algún trabajo sin cortar, ese acomodo se cancela antes. Queda en estado «baja».
pub async fn eliminar_placa(
    State(st): State<Estado>,
    Path(id): Path<i32>,
    axum::Extension(claims): axum::Extension<crate::auth::Claims>,
    cuerpo: Option<Json<Value>>,
) -> Resultado<Json<Value>> {
    let motivo = cuerpo.as_ref().and_then(|c| crate::comun::como_texto(c.get("motivo"))).unwrap_or_default();
    let estado_antes: String = sqlx::query_scalar("SELECT estado FROM placas WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::no_encontrado("Placa no encontrada"))?;
    if estado_antes == "baja" {
        return Err(ApiError::solicitud("Esta placa ya está dada de baja."));
    }
    let placa = placa_por_id(&st, id).await?;
    let mut cancelados: Vec<i32> = placa.apartadas.iter().map(|(a, _)| *a).collect();
    let reservada: Option<i32> = sqlx::query_scalar("SELECT reservada_acomodo_id FROM placas WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
    if let Some(a) = reservada {
        if !cancelados.contains(&a) {
            cancelados.push(a);
        }
    }
    for a in &cancelados {
        let e: Option<String> = sqlx::query_scalar("SELECT estado FROM acomodos WHERE id = $1").bind(a).fetch_optional(&st.pool).await?;
        if matches!(e.as_deref(), Some("propuesto") | Some("confirmado")) {
            cancelar(State(st.clone()), Path(*a)).await?;
        }
    }
    let material_id: i32 = sqlx::query_scalar(
        "UPDATE placas SET estado = 'baja', reservada_ticket_id = NULL, reservada_acomodo_id = NULL, zonas_apartadas = '[]'::jsonb, actualizado_en = now()
         WHERE id = $1 RETURNING material_id",
    )
    .bind(id)
    .fetch_one(&st.pool)
    .await?;
    // Lo que se pierde: el área útil que quedaba, al costo por cm² del material.
    let area: f64 = sqlx::query_scalar("SELECT area_util_mm2::float8 FROM placas WHERE id = $1").bind(id).fetch_one(&st.pool).await?;
    let costo_cm2: f64 = sqlx::query_scalar(
        "SELECT CASE WHEN COALESCE(ancho_cm, 0) * COALESCE(alto_cm, 0) > 0 THEN COALESCE(costo_placa, 0)::float8 / (ancho_cm * alto_cm)::float8 ELSE 0 END
         FROM materiales WHERE id = $1",
    )
    .bind(material_id)
    .fetch_one(&st.pool)
    .await?;
    let costo = ((area / 100.0) * costo_cm2 * 100.0).round() / 100.0;
    sqlx::query("INSERT INTO placas_bajas (placa_id, material_id, motivo, area_mm2, costo, usuario) VALUES ($1, $2, $3, $4, $5, $6)")
        .bind(id)
        .bind(material_id)
        .bind(&motivo)
        .bind(area)
        .bind(costo)
        .bind(&claims.nombre)
        .execute(&st.pool)
        .await?;
    let mut tx = st.pool.begin().await?;
    placas::sincronizar_stock_material(&mut tx, material_id).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "acomodos_cancelados": cancelados, "costo": costo, "area_cm2": (area / 100.0).round() })))
}

// POST /api/placas/:id/restaurar — una placa dada de baja (o en merma) vuelve a estar disponible;
// su pérdida deja de contar en el balance.
pub async fn restaurar_placa(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    let material_id: i32 = sqlx::query_scalar(
        "UPDATE placas SET estado = CASE WHEN area_util_mm2 < 100 THEN 'agotada' ELSE 'disponible' END, actualizado_en = now()
         WHERE id = $1 AND estado IN ('baja', 'merma') RETURNING material_id",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::solicitud("Esa placa no está dada de baja ni en merma"))?;
    sqlx::query("UPDATE placas_bajas SET restaurado_en = now() WHERE placa_id = $1 AND restaurado_en IS NULL").bind(id).execute(&st.pool).await?;
    let mut tx = st.pool.begin().await?;
    placas::sincronizar_stock_material(&mut tx, material_id).await?;
    tx.commit().await?;
    actualizar_placa(&st, id).await?;
    Ok(Json(json!({ "id": id })))
}

// ---------------------------------------------------------------- lista de acomodos (apartado «Acomodos y cortes»)

#[derive(serde::Deserialize)]
pub struct FiltroAcomodos {
    pub buscar: Option<String>,
    pub limite: Option<i64>,
}

/// GET /api/acomodos?buscar=&limite= — lo que se mandó a cortar: ticket, material, en qué placa o
/// pedacería (con su etiqueta: 12, 12.1, 12.1.1), cuántas piezas, estado y la pedacería que salió.
pub async fn listar_acomodos(
    State(st): State<Estado>,
    axum::extract::Query(f): axum::extract::Query<FiltroAcomodos>,
) -> Resultado<Json<Vec<Value>>> {
    let buscar = f.buscar.map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
    let limite = f.limite.unwrap_or(300).clamp(1, 2000);
    let filas = sqlx::query(
        "SELECT jsonb_build_object(
            'id', a.id, 'fecha', to_char(a.creado_en, 'YYYY-MM-DD HH24:MI'), 'estado', a.estado, 'origen', a.origen,
            'ticket_id', t.id, 'folio', t.folio, 'cliente', t.cliente_nombre, 'material', m.nombre,
            'placa_id', pl.id, 'placa_tipo', pl.tipo, 'etiqueta', etiqueta_placa(pl.id),
            'placa_padre_id', pl.placa_padre_id,
            'ancho_mm', pl.ancho_mm, 'alto_mm', pl.alto_mm,
            'piezas', COALESCE(CASE WHEN jsonb_typeof(a.layout->'placements') = 'array' THEN jsonb_array_length(a.layout->'placements') END,
                               (a.medidas->>'piezas_svg')::int, 0),
            'valida', (a.validacion->>'valida')::boolean,
            'minutos_estimados', a.minutos_estimados, 'minutos_reales', a.minutos_reales,
            'maquina', mq.nombre,
            'pedaceria', COALESCE((
                SELECT jsonb_agg(jsonb_build_object('id', h.id, 'etiqueta', etiqueta_placa(h.id), 'estado', h.estado,
                                                    'area_cm2', round((h.area_util_mm2 / 100)::numeric, 1)) ORDER BY h.id)
                FROM placas h WHERE h.placa_padre_id = pl.id AND h.ticket_origen_id = a.ticket_id), '[]'::jsonb)
         ) AS fila
         FROM acomodos a
         JOIN tickets t ON t.id = a.ticket_id
         JOIN materiales m ON m.id = a.material_id
         LEFT JOIN placas pl ON pl.id = COALESCE(a.placa_elegida_id, a.placas_ids[1])
         LEFT JOIN maquinas mq ON mq.id = a.maquina_id
         WHERE ($1::text IS NULL OR t.folio ILIKE '%' || $1 || '%' OR COALESCE(t.cliente_nombre, '') ILIKE '%' || $1 || '%'
                OR m.nombre ILIKE '%' || $1 || '%' OR etiqueta_placa(pl.id) = $1 OR a.id::text = $1)
         ORDER BY a.id DESC
         LIMIT $2",
    )
    .bind(&buscar)
    .bind(limite)
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(filas.iter().map(|r| r.get::<Value, _>("fila")).collect()))
}

/// Para el mensaje que recibe TraceDraw: «la placa 12» o «la pedacería 12.1» y cuántas piezas.
pub async fn describir_acomodo(st: &Estado, id: i32) -> String {
    let fila = sqlx::query(
        "SELECT pl.tipo, etiqueta_placa(pl.id) AS etiqueta, m.nombre AS material,
                COALESCE(CASE WHEN jsonb_typeof(a.layout->'placements') = 'array' THEN jsonb_array_length(a.layout->'placements') END,
                         (a.medidas->>'piezas_svg')::int, 0) AS piezas
         FROM acomodos a JOIN materiales m ON m.id = a.material_id
         LEFT JOIN placas pl ON pl.id = COALESCE(a.placa_elegida_id, a.placas_ids[1])
         WHERE a.id = $1",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await
    .ok()
    .flatten();
    let Some(f) = fila else { return String::new() };
    let tipo: Option<String> = f.get("tipo");
    let etiqueta: Option<String> = f.get("etiqueta");
    let piezas: i32 = f.get("piezas");
    let material: String = f.get("material");
    let donde = match (tipo.as_deref(), etiqueta) {
        (Some("retazo"), Some(e)) => format!("pedacería {e}"),
        (_, Some(e)) => format!("placa {e}"),
        _ => "placa".into(),
    };
    format!("{piezas} pieza(s) en la {donde} de {material}.")
}

#[cfg(test)]
mod pruebas_merma {
    use super::*;

    fn rect(w: f64, h: f64) -> Anillos {
        vec![vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]]
    }

    #[test]
    fn sin_medida_de_merma_todo_se_guarda() {
        let u = UmbralMerma::default();
        assert!(sirve_como_pedaceria(&rect(5.0, 5.0), 25.0, u));
        assert!(!sirve_como_pedaceria(&rect(5.0, 5.0), 0.0, u));
    }

    #[test]
    fn la_medida_del_material_decide() {
        let u = UmbralMerma { lado_mm: Some(30.0), area_mm2: Some(4000.0) };
        assert!(!sirve_como_pedaceria(&rect(200.0, 20.0), 4000.0, u)); // muy angosto
        assert!(!sirve_como_pedaceria(&rect(50.0, 50.0), 2500.0, u)); // poca área
        assert!(sirve_como_pedaceria(&rect(80.0, 60.0), 4800.0, u));
    }
}

//! Lectura de diseños SVG por colores para el taller de corte láser.
//!
//! - Mide cada operación según el color configurado: longitud (corte, marcado, medio corte)
//!   o área (grabado de relleno, grabado de foto).
//! - Arma las regiones que separan las líneas de corte y decide, por el relleno visible,
//!   si cada región se la lleva el cliente o se queda en el taller (relleno cian por defecto).
//! - El grabado no divide regiones: solo se anota como dato de la región donde cae.
//! - Quita del SVG final las marcas que no son operaciones del láser (cian, blanco, amarillo).
//!
//! Todas las medidas salen en milímetros.

use clipper2_rust::{FillRule, Path as PathD, PathsD, Point};
use serde::{Deserialize, Serialize};

pub type Pt = Point<f64>;

const PX_A_MM: f64 = 25.4 / 96.0;
const TOLERANCIA_CURVA_MM: f64 = 0.05;
const PRECISION: i32 = 4;

// ---------------------------------------------------------------- configuración

/// Qué se mide en cada operación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Medida {
    /// Longitud de línea (corte, marcado, medio corte).
    Longitud,
    /// Área (grabado de relleno o foto).
    Area,
    /// Marca de relleno: la región se queda en el taller.
    MarcaTaller,
    /// Marca de relleno: anula la marca del taller (la región vuelve a ser del cliente).
    MarcaCliente,
    /// Zona ya cortada de una placa (no usar).
    ZonaCortada,
    /// No se mide ni se manda al láser como operación (guías).
    Ignorar,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorOperacion {
    /// Color en formato "#rrggbb".
    pub hex: String,
    /// Clave de la operación: "corte", "grabado_relleno", "marcado", "taller"...
    pub operacion: String,
    pub medida: Medida,
    /// Si es la operación que separa material y define regiones.
    #[serde(default)]
    pub separa_material: bool,
    /// Si se quita del SVG que va al láser.
    #[serde(default)]
    pub quitar_al_exportar: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigColores {
    pub colores: Vec<ColorOperacion>,
    /// Diferencia máxima por canal (0-255) para considerar dos colores iguales.
    #[serde(default = "tolerancia_por_defecto")]
    pub tolerancia: u8,
}

fn tolerancia_por_defecto() -> u8 {
    6
}

impl Default for ConfigColores {
    fn default() -> Self {
        let c = |hex: &str, op: &str, medida, separa, quitar| ColorOperacion {
            hex: hex.into(),
            operacion: op.into(),
            medida,
            separa_material: separa,
            quitar_al_exportar: quitar,
        };
        ConfigColores {
            colores: vec![
                c("#ff0000", "corte", Medida::Longitud, true, false),
                c("#0000ff", "grabado_relleno", Medida::Area, false, false),
                c("#00ff00", "marcado", Medida::Longitud, false, false),
                c("#000000", "grabado_foto", Medida::Area, false, false),
                c("#ff00ff", "medio_corte", Medida::Longitud, false, false),
                c("#808080", "guia", Medida::Ignorar, false, true),
                c("#00ffff", "taller", Medida::MarcaTaller, false, true),
                c("#ffffff", "cliente", Medida::MarcaCliente, false, true),
                c("#ffff00", "zona_cortada", Medida::ZonaCortada, false, true),
            ],
            tolerancia: tolerancia_por_defecto(),
        }
    }
}

fn rgb_de_hex(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim().trim_start_matches('#');
    let h = if h.len() == 3 {
        h.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        h.to_string()
    };
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(&h, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

pub fn hex_de_rgb(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl ConfigColores {
    pub fn buscar(&self, hex: &str) -> Option<&ColorOperacion> {
        let (r, g, b) = rgb_de_hex(hex)?;
        let tol = self.tolerancia as i32;
        self.colores
            .iter()
            .filter_map(|c| {
                let (cr, cg, cb) = rgb_de_hex(&c.hex)?;
                let d = (cr as i32 - r as i32)
                    .abs()
                    .max((cg as i32 - g as i32).abs())
                    .max((cb as i32 - b as i32).abs());
                (d <= tol).then_some((d, c))
            })
            .min_by_key(|(d, _)| *d)
            .map(|(_, c)| c)
    }

    fn medida_de(&self, hex: &Option<String>) -> Option<&ColorOperacion> {
        hex.as_deref().and_then(|h| self.buscar(h))
    }
}

// ---------------------------------------------------------------- resultado

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MedidaOperacion {
    pub operacion: String,
    pub color: String,
    pub medida: Option<Medida>,
    pub longitud_mm: f64,
    pub area_mm2: f64,
    pub elementos: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Destino {
    Cliente,
    Taller,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Caja {
    pub x: f64,
    pub y: f64,
    pub ancho: f64,
    pub alto: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Region {
    pub numero: usize,
    /// Número de la región exterior (la pieza) a la que pertenece esta región.
    pub pieza: usize,
    #[serde(skip)]
    contorno_idx: usize,
    /// 0 = contorno exterior de una pieza; 1 = dentro de otra región; etc.
    pub nivel: usize,
    pub padre: Option<usize>,
    pub destino: Destino,
    /// true si el destino lo puso una marca (cian o blanco); false si es el de siempre.
    #[serde(default)]
    pub destino_marcado: bool,
    pub area_mm2: f64,
    pub caja: Caja,
    pub tiene_grabado: bool,
    /// Contornos de la región (exterior y huecos) en mm.
    pub poligonos: Vec<Vec<[f64; 2]>>,
    /// Partes grabadas dentro de la región (se guardan como zona marcada si es pedacería).
    pub zonas_grabadas: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Analisis {
    pub ancho_documento_mm: f64,
    pub alto_documento_mm: f64,
    /// Caja que encierra todo lo que se corta o graba.
    pub caja_trabajo: Option<Caja>,
    pub operaciones: Vec<MedidaOperacion>,
    pub colores_desconocidos: Vec<String>,
    pub regiones: Vec<Region>,
    /// Número de piezas (contornos exteriores de corte).
    pub piezas: usize,
    /// Área de los contornos exteriores: material que ocupa el trabajo.
    pub area_piezas_mm2: f64,
    /// Área de las regiones que regresan al taller como pedacería.
    pub area_taller_mm2: f64,
    pub hay_marcas_taller: bool,
    pub advertencias: Vec<String>,
    /// Colores que traían etiqueta de TraceDraw: (color tal cual, operación). El POS los aprende
    /// para leer igual los SVG que se suban a mano sin etiquetas.
    #[serde(default)]
    pub colores_tracedraw: Vec<(String, String)>,
    /// En un SVG que sí viene etiquetado, los colores que TraceDraw dejó sin operación.
    #[serde(default)]
    pub colores_sin_operacion_tracedraw: Vec<String>,
}

impl Analisis {
    pub fn operacion(&self, clave: &str) -> Option<&MedidaOperacion> {
        self.operaciones.iter().find(|o| o.operacion == clave)
    }
}

// ---------------------------------------------------------------- lectura del SVG

#[derive(Debug, Clone)]
struct Subtrazo {
    puntos: Vec<Pt>,
    cerrado: bool,
}

#[derive(Debug, Clone)]
struct Elemento {
    relleno: Option<String>,
    trazo: Option<String>,
    /// Operación que puso TraceDraw en el nombre de la figura ("op-t-corte", "op-r-taller").
    op_trazo: Option<String>,
    op_relleno: Option<String>,
    grupo: Option<String>,
    regla_nonzero: bool,
    subtrazos: Vec<Subtrazo>,
    es_imagen: bool,
    /// Imagen embebida como data URL (solo para imágenes).
    imagen: Option<String>,
}

fn color_de_paint(p: &usvg::Paint) -> Option<String> {
    match p {
        usvg::Paint::Color(c) => Some(hex_de_rgb(c.red, c.green, c.blue)),
        _ => None,
    }
}

fn aplanar_cubica(p0: Pt, p1: Pt, p2: Pt, p3: Pt, salida: &mut Vec<Pt>) {
    let largo = dist(p0, p1) + dist(p1, p2) + dist(p2, p3);
    let n = ((largo / TOLERANCIA_CURVA_MM).sqrt().ceil() as usize).clamp(2, 400);
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        let x = u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
        let y = u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
        salida.push(Pt::new(x, y));
    }
}

/// Distancia de un punto a un segmento.
fn dist_segmento(q: Pt, a: Pt, b: Pt) -> f64 {
    let (vx, vy) = (b.x - a.x, b.y - a.y);
    let l2 = vx * vx + vy * vy;
    if l2 <= 1e-12 {
        return dist(q, a);
    }
    let t = (((q.x - a.x) * vx + (q.y - a.y) * vy) / l2).clamp(0.0, 1.0);
    dist(q, Pt::new(a.x + t * vx, a.y + t * vy))
}

fn dist(a: Pt, b: Pt) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

fn subtrazos_de_path(path: &usvg::Path) -> Vec<Subtrazo> {
    let t = path.abs_transform();
    let mapear = |p: usvg::tiny_skia_path::Point| {
        let mut q = p;
        t.map_point(&mut q);
        Pt::new(q.x as f64 * PX_A_MM, q.y as f64 * PX_A_MM)
    };
    let mut res = Vec::new();
    let mut actual: Vec<Pt> = Vec::new();
    let cerrar = |actual: &mut Vec<Pt>, cerrado: bool, res: &mut Vec<Subtrazo>| {
        if actual.len() >= 2 {
            res.push(Subtrazo { puntos: std::mem::take(actual), cerrado });
        } else {
            actual.clear();
        }
    };
    for seg in path.data().segments() {
        use usvg::tiny_skia_path::PathSegment as S;
        match seg {
            S::MoveTo(p) => {
                cerrar(&mut actual, false, &mut res);
                actual.push(mapear(p));
            }
            S::LineTo(p) => actual.push(mapear(p)),
            S::QuadTo(c, p) => {
                let p0 = *actual.last().unwrap_or(&mapear(c));
                let c = mapear(c);
                let p = mapear(p);
                // Cuadrática como cúbica equivalente.
                let c1 = Pt::new(p0.x + 2.0 / 3.0 * (c.x - p0.x), p0.y + 2.0 / 3.0 * (c.y - p0.y));
                let c2 = Pt::new(p.x + 2.0 / 3.0 * (c.x - p.x), p.y + 2.0 / 3.0 * (c.y - p.y));
                aplanar_cubica(p0, c1, c2, p, &mut actual);
            }
            S::CubicTo(c1, c2, p) => {
                let p0 = *actual.last().unwrap_or(&mapear(c1));
                aplanar_cubica(p0, mapear(c1), mapear(c2), mapear(p), &mut actual);
            }
            S::Close => {
                let inicio = actual.first().copied();
                cerrar(&mut actual, true, &mut res);
                if let Some(p) = inicio {
                    actual.push(p);
                }
            }
        }
    }
    // Un trazo que termina donde empezó cuenta como cerrado.
    if actual.len() >= 3 && dist(actual[0], *actual.last().unwrap()) < 0.01 {
        cerrar(&mut actual, true, &mut res);
    } else {
        cerrar(&mut actual, false, &mut res);
    }
    res
}

fn data_url_imagen(kind: &usvg::ImageKind) -> Option<String> {
    let (mime, datos) = match kind {
        usvg::ImageKind::PNG(d) => ("image/png", d),
        usvg::ImageKind::JPEG(d) => ("image/jpeg", d),
        usvg::ImageKind::GIF(d) => ("image/gif", d),
        usvg::ImageKind::WEBP(d) => ("image/webp", d),
        usvg::ImageKind::SVG(_) => return None,
    };
    Some(format!("data:{mime};base64,{}", base64(datos)))
}

fn base64(datos: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(datos.len() * 4 / 3 + 4);
    for c in datos.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

/// Etiquetas de operación en el id (nombre de la figura en TraceDraw):
/// "op-t-<operación>" para el contorno y "op-r-<operación>" para el relleno, separadas por "__".
#[derive(Clone, Default)]
struct Etiqueta {
    trazo: Option<String>,
    relleno: Option<String>,
    /// "pos-grp-N": lo que TraceDraw manda como una sola unidad (grupo o figuras soldadas).
    grupo: Option<String>,
}

impl Etiqueta {
    fn con_id(&self, id: &str) -> Etiqueta {
        let mut e = self.clone();
        for parte in id.split("__") {
            if let Some(op) = parte.strip_prefix("op-t-") {
                e.trazo = Some(op.trim().to_string());
            } else if let Some(op) = parte.strip_prefix("op-r-") {
                e.relleno = Some(op.trim().to_string());
            } else if parte.starts_with("pos-grp-") {
                e.grupo = Some(parte.trim().to_string());
            }
        }
        e
    }
}

fn recorrer(grupo: &usvg::Group, elementos: &mut Vec<Elemento>, textos: &mut usize) {
    recorrer_con(grupo, elementos, textos, &Etiqueta::default());
}

fn recorrer_con(grupo: &usvg::Group, elementos: &mut Vec<Elemento>, textos: &mut usize, heredada: &Etiqueta) {
    for nodo in grupo.children() {
        match nodo {
            usvg::Node::Group(g) => recorrer_con(g, elementos, textos, &heredada.con_id(g.id())),
            usvg::Node::Path(p) => {
                // El fondo de color del material (lo pone el POS o el panel de TraceDraw) no se mide.
                if !p.is_visible() || p.id().starts_with("pos-fondo") || p.id().starts_with("pos-placa") {
                    continue;
                }
                let relleno = p.fill().and_then(|f| color_de_paint(f.paint()));
                let regla_nonzero = p.fill().map(|f| f.rule() == usvg::FillRule::NonZero).unwrap_or(true);
                let trazo = p.stroke().and_then(|s| color_de_paint(s.paint()));
                if relleno.is_none() && trazo.is_none() {
                    continue;
                }
                let etiqueta = heredada.con_id(p.id());
                elementos.push(Elemento {
                    relleno,
                    trazo,
                    op_trazo: etiqueta.trazo,
                    op_relleno: etiqueta.relleno,
                    grupo: etiqueta.grupo,
                    regla_nonzero,
                    subtrazos: subtrazos_de_path(p),
                    es_imagen: false,
                    imagen: None,
                });
            }
            usvg::Node::Image(img) => {
                let r = img.abs_bounding_box();
                let (x0, y0) = (r.left() as f64 * PX_A_MM, r.top() as f64 * PX_A_MM);
                let (x1, y1) = (r.right() as f64 * PX_A_MM, r.bottom() as f64 * PX_A_MM);
                elementos.push(Elemento {
                    relleno: None,
                    trazo: None,
                    op_trazo: None,
                    op_relleno: None,
                    grupo: heredada.grupo.clone(),
                    regla_nonzero: true,
                    subtrazos: vec![Subtrazo {
                        puntos: vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)],
                        cerrado: true,
                    }],
                    es_imagen: true,
                    imagen: data_url_imagen(img.kind()),
                });
            }
            #[allow(unreachable_patterns)]
            _ => *textos += 1,
        }
    }
}

// ---------------------------------------------------------------- geometría auxiliar

fn longitud(st: &Subtrazo) -> f64 {
    let mut l: f64 = st.puntos.windows(2).map(|w| dist(w[0], w[1])).sum();
    if st.cerrado && st.puntos.len() > 2 {
        l += dist(*st.puntos.last().unwrap(), st.puntos[0]);
    }
    l
}

fn area_firmada(poly: &[Pt]) -> f64 {
    let n = poly.len();
    if n < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        a += p.x * q.y - q.x * p.y;
    }
    a / 2.0
}

fn area_paths(paths: &PathsD) -> f64 {
    paths.iter().map(|p| area_firmada(p)).sum::<f64>().abs()
}

/// Número de vueltas de `poly` alrededor de `pt`.
fn winding(pt: Pt, poly: &[Pt]) -> i32 {
    let mut w = 0;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if a.y <= pt.y {
            if b.y > pt.y && (b.x - a.x) * (pt.y - a.y) - (pt.x - a.x) * (b.y - a.y) > 0.0 {
                w += 1;
            }
        } else if b.y <= pt.y && (b.x - a.x) * (pt.y - a.y) - (pt.x - a.x) * (b.y - a.y) < 0.0 {
            w -= 1;
        }
    }
    w
}

fn dentro_de_paths(pt: Pt, paths: &[Vec<Pt>], nonzero: bool) -> bool {
    let w: i32 = paths.iter().map(|p| winding(pt, p)).sum();
    if nonzero {
        w != 0
    } else {
        w % 2 != 0
    }
}

fn caja_de(puntos: impl Iterator<Item = Pt>) -> Option<Caja> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut alguno = false;
    for p in puntos {
        alguno = true;
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    alguno.then(|| Caja { x: x0, y: y0, ancho: x1 - x0, alto: y1 - y0 })
}

/// Busca un punto que esté dentro de la región (dentro del contorno y fuera de sus huecos).
fn punto_interior(region: &PathsD) -> Option<Pt> {
    let caja = caja_de(region.iter().flatten().copied())?;
    for n in [12usize, 40, 120] {
        // Se prueba primero el centro de cada celda, del centro hacia afuera.
        let mut candidatos = Vec::with_capacity(n * n);
        for i in 0..n {
            for j in 0..n {
                let x = caja.x + caja.ancho * (i as f64 + 0.5) / n as f64;
                let y = caja.y + caja.alto * (j as f64 + 0.5) / n as f64;
                candidatos.push(Pt::new(x, y));
            }
        }
        let cx = caja.x + caja.ancho / 2.0;
        let cy = caja.y + caja.alto / 2.0;
        candidatos.sort_by(|a, b| {
            let da = (a.x - cx).powi(2) + (a.y - cy).powi(2);
            let db = (b.x - cx).powi(2) + (b.y - cy).powi(2);
            da.partial_cmp(&db).unwrap()
        });
        // Se busca un punto con algo de margen respecto a los bordes.
        let margen = (caja.ancho.min(caja.alto) / (n as f64 * 4.0)).max(0.01);
        let interior = clipper2_rust::inflate_paths_d(
            region,
            -margen,
            clipper2_rust::JoinType::Miter,
            clipper2_rust::EndType::Polygon,
            2.0,
            PRECISION,
            0.0,
        );
        let base = if area_paths(&interior) > 0.0 { &interior } else { region };
        if let Some(p) = candidatos.into_iter().find(|p| dentro_de_paths(*p, base, false)) {
            return Some(p);
        }
    }
    None
}

fn a_lista(paths: &PathsD) -> Vec<Vec<[f64; 2]>> {
    paths
        .iter()
        .map(|p| p.iter().map(|q| [round3(q.x), round3(q.y)]).collect())
        .collect()
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

// ---------------------------------------------------------------- análisis

pub fn analizar_svg(datos: &[u8], config: &ConfigColores) -> Result<Analisis, String> {
    procesar(datos, config).map(|p| p.analisis)
}

struct Procesado {
    analisis: Analisis,
    elementos: Vec<Elemento>,
    /// Contorno exterior de cada pieza, indexado por el número de su región.
    contornos_pieza: Vec<(usize, Vec<Pt>)>,
}

/// TraceDraw guarda el nombre de cada figura en `data-name` (el `id` es un número). Para leerlo,
/// el nombre se copia al `id` de cada elemento que lo tenga.
pub fn nombres_a_id(svg: &str) -> String {
    let mut salida = String::with_capacity(svg.len() + 256);
    let mut resto = svg;
    while let Some(i) = resto.find("data-name=") {
        let comilla = resto[i + 10..].chars().next().unwrap_or('"');
        let inicio_valor = i + 11;
        let Some(fin_rel) = resto[inicio_valor..].find(comilla) else { break };
        let nombre = &resto[inicio_valor..inicio_valor + fin_rel];
        // Etiqueta que contiene este atributo.
        let inicio_tag = resto[..i].rfind('<').unwrap_or(0);
        let fin_tag = resto[i..].find('>').map(|f| i + f).unwrap_or(resto.len());
        let etiqueta = &resto[inicio_tag..fin_tag];
        let nueva = if let Some(pid) = etiqueta.find(" id=\"").or_else(|| etiqueta.find(" id='")) {
            let q = etiqueta.as_bytes()[pid + 4] as char;
            let fin_id = etiqueta[pid + 5..].find(q).map(|f| pid + 5 + f).unwrap_or(etiqueta.len());
            format!("{} id=\"{}\"{}", &etiqueta[..pid], nombre, &etiqueta[fin_id + 1..])
        } else {
            let corte = etiqueta.find(char::is_whitespace).unwrap_or(etiqueta.len());
            format!("{} id=\"{}\"{}", &etiqueta[..corte], nombre, &etiqueta[corte..])
        };
        salida.push_str(&resto[..inicio_tag]);
        salida.push_str(&nueva);
        resto = &resto[fin_tag..];
    }
    salida.push_str(resto);
    salida
}

fn procesar(datos: &[u8], config: &ConfigColores) -> Result<Procesado, String> {
    let opciones = usvg::Options::default();
    let texto = nombres_a_id(&String::from_utf8_lossy(datos));
    let datos = texto.as_bytes();
    let arbol = usvg::Tree::from_data(datos, &opciones, &usvg::Resolvers::default())
        .map_err(|e| format!("No se pudo leer el SVG: {e}"))?;

    let mut elementos = Vec::new();
    let mut textos = 0usize;
    recorrer(arbol.root(), &mut elementos, &mut textos);

    // La operación que eligió TraceDraw manda sobre el color: se usa el color de referencia de esa
    // operación, así no importa el tono exacto con el que se exportó.
    let mut advertencias = Vec::new();
    let mut etiquetas_desconocidas: Vec<String> = Vec::new();
    let referencia = |op: &str| config.colores.iter().find(|c| c.operacion == op).map(|c| c.hex.clone());
    let mut colores_tracedraw: Vec<(String, String)> = Vec::new();
    for el in elementos.iter() {
        for (color, op) in [(&el.trazo, &el.op_trazo), (&el.relleno, &el.op_relleno)] {
            if let (Some(c), Some(o)) = (color, op) {
                let par = (c.to_lowercase(), o.clone());
                if !colores_tracedraw.contains(&par) {
                    colores_tracedraw.push(par);
                }
            }
        }
    }
    let mut colores_sin_operacion_tracedraw: Vec<String> = Vec::new();
    if !colores_tracedraw.is_empty() {
        for el in elementos.iter() {
            for (color, op) in [(&el.trazo, &el.op_trazo), (&el.relleno, &el.op_relleno)] {
                if let (Some(c), None) = (color, op) {
                    let c = c.to_lowercase();
                    if !colores_sin_operacion_tracedraw.contains(&c) && !colores_tracedraw.iter().any(|(h, _)| *h == c) {
                        colores_sin_operacion_tracedraw.push(c);
                    }
                }
            }
        }
    }
    for el in elementos.iter_mut() {
        if let (Some(op), true) = (el.op_trazo.as_deref(), el.trazo.is_some()) {
            match referencia(op) {
                Some(hex) => el.trazo = Some(hex),
                None if !etiquetas_desconocidas.contains(&op.to_string()) => etiquetas_desconocidas.push(op.to_string()),
                None => {}
            }
        }
        if let (Some(op), true) = (el.op_relleno.as_deref(), el.relleno.is_some()) {
            match referencia(op) {
                Some(hex) => el.relleno = Some(hex),
                None if !etiquetas_desconocidas.contains(&op.to_string()) => etiquetas_desconocidas.push(op.to_string()),
                None => {}
            }
        }
    }
    if !etiquetas_desconocidas.is_empty() {
        advertencias.push(format!("Operaciones de TraceDraw que el POS no conoce: {}", etiquetas_desconocidas.join(", ")));
    }
    if textos > 0 {
        advertencias.push(format!(
            "Hay {textos} texto(s) sin convertir a curvas; no se midieron. Conviértelos a curvas antes de exportar."
        ));
    }

    let mut medidas: Vec<MedidaOperacion> = config
        .colores
        .iter()
        .map(|c| MedidaOperacion {
            operacion: c.operacion.clone(),
            color: c.hex.clone(),
            medida: Some(c.medida),
            ..Default::default()
        })
        .collect();
    let mut areas_por_op: Vec<PathsD> = vec![Vec::new(); medidas.len()];
    let mut desconocidos: Vec<String> = Vec::new();
    let indice_op = |op: &ColorOperacion| config.colores.iter().position(|c| c.operacion == op.operacion);

    // Contornos que separan material y marcas de relleno, en orden de pintado.
    let mut contornos_corte: Vec<Vec<Pt>> = Vec::new();
    let mut marcas: Vec<(usize, Medida, Vec<Vec<Pt>>, bool)> = Vec::new();
    let mut zonas_cortadas: PathsD = Vec::new();
    let mut lineas_grabado: Vec<Pt> = Vec::new();
    let mut puntos_trabajo: Vec<Pt> = Vec::new();

    for (orden, el) in elementos.iter().enumerate() {
        let cerrados: Vec<Vec<Pt>> = el
            .subtrazos
            .iter()
            .filter(|s| s.cerrado && s.puntos.len() >= 3)
            .map(|s| s.puntos.clone())
            .collect();

        if el.es_imagen {
            if let Some(i) = config.colores.iter().position(|c| c.operacion == "grabado_foto") {
                medidas[i].elementos += 1;
                areas_por_op[i].extend(cerrados.iter().cloned());
                puntos_trabajo.extend(cerrados.iter().flatten().copied());
            }
            continue;
        }

        // Trazo (línea).
        if let Some(op) = config.medida_de(&el.trazo) {
            if let Some(i) = indice_op(op) {
                medidas[i].elementos += 1;
                match op.medida {
                    Medida::Longitud => {
                        medidas[i].longitud_mm += el.subtrazos.iter().map(longitud).sum::<f64>();
                        puntos_trabajo.extend(el.subtrazos.iter().flat_map(|s| s.puntos.iter().copied()));
                        if !op.separa_material {
                            lineas_grabado.extend(el.subtrazos.iter().flat_map(|s| s.puntos.iter().copied()));
                        }
                    }
                    Medida::Area => {
                        areas_por_op[i].extend(cerrados.iter().cloned());
                        puntos_trabajo.extend(cerrados.iter().flatten().copied());
                    }
                    _ => {}
                }
                if op.separa_material {
                    contornos_corte.extend(cerrados.iter().cloned());
                    let abiertos = el.subtrazos.iter().filter(|s| !s.cerrado).count();
                    if abiertos > 0 {
                        advertencias.push(format!(
                            "Hay {abiertos} línea(s) de {} abiertas; no forman pieza. Revisa que estén cerradas.",
                            op.operacion
                        ));
                    }
                }
            }
        } else if let Some(t) = &el.trazo {
            if !desconocidos.contains(t) {
                desconocidos.push(t.clone());
            }
        }

        // Relleno.
        if let Some(op) = config.medida_de(&el.relleno) {
            match op.medida {
                Medida::Area => {
                    if let Some(i) = indice_op(op) {
                        if config.medida_de(&el.trazo).map(|t| t.operacion != op.operacion).unwrap_or(true) {
                            medidas[i].elementos += 1;
                        }
                        areas_por_op[i].extend(cerrados.iter().cloned());
                        puntos_trabajo.extend(cerrados.iter().flatten().copied());
                    }
                }
                Medida::MarcaTaller | Medida::MarcaCliente => {
                    if let Some(i) = indice_op(op) {
                        medidas[i].elementos += 1;
                    }
                    marcas.push((orden, op.medida, cerrados.clone(), el.regla_nonzero));
                }
                Medida::ZonaCortada => {
                    if let Some(i) = indice_op(op) {
                        medidas[i].elementos += 1;
                    }
                    zonas_cortadas.extend(cerrados.iter().cloned());
                }
                _ => {}
            }
        } else if let Some(r) = &el.relleno {
            // Rellenos de colores sin uso (por ejemplo, un relleno decorativo) se reportan.
            if !desconocidos.contains(r) {
                desconocidos.push(r.clone());
            }
        }
    }

    // Áreas: unión de figuras para no contar dos veces lo que se encima.
    let mut union_grabado: PathsD = Vec::new();
    for (i, paths) in areas_por_op.iter().enumerate() {
        if paths.is_empty() {
            continue;
        }
        let u = clipper2_rust::union_subjects_d(paths, FillRule::NonZero, PRECISION);
        medidas[i].area_mm2 = area_paths(&u);
        union_grabado.extend(u);
    }
    if !union_grabado.is_empty() {
        union_grabado = clipper2_rust::union_subjects_d(&union_grabado, FillRule::NonZero, PRECISION);
    }

    // ---------------- regiones entre cortes
    let contornos: Vec<Vec<Pt>> = contornos_corte
        .into_iter()
        .filter(|c| area_firmada(c).abs() > 0.01)
        .collect();
    let areas: Vec<f64> = contornos.iter().map(|c| area_firmada(c).abs()).collect();
    // Padre de cada contorno: el contorno más chico que lo contiene.
    let mut padres: Vec<Option<usize>> = vec![None; contornos.len()];
    for i in 0..contornos.len() {
        let muestra = contornos[i][0];
        let muestra2 = Pt::new(
            (contornos[i][0].x + contornos[i][1].x) / 2.0,
            (contornos[i][0].y + contornos[i][1].y) / 2.0,
        );
        let mut mejor: Option<usize> = None;
        for j in 0..contornos.len() {
            if i == j || areas[j] <= areas[i] {
                continue;
            }
            let contiene = winding(muestra, &contornos[j]) != 0 && winding(muestra2, &contornos[j]) != 0;
            if contiene && mejor.map(|m| areas[j] < areas[m]).unwrap_or(true) {
                mejor = Some(j);
            }
        }
        padres[i] = mejor;
    }
    let nivel = |mut i: usize| {
        let mut n = 0;
        while let Some(p) = padres[i] {
            n += 1;
            i = p;
        }
        n
    };

    let mut regiones = Vec::new();
    let mut area_piezas = 0.0;
    let mut area_taller = 0.0;
    for i in 0..contornos.len() {
        let hijos: PathsD = (0..contornos.len())
            .filter(|&k| padres[k] == Some(i))
            .map(|k| contornos[k].clone())
            .collect();
        let propio: PathsD = vec![contornos[i].clone()];
        let region = if hijos.is_empty() {
            clipper2_rust::union_subjects_d(&propio, FillRule::NonZero, PRECISION)
        } else {
            clipper2_rust::difference_d(&propio, &hijos, FillRule::NonZero, PRECISION)
        };
        let area = area_paths(&region);
        if area < 0.01 {
            continue;
        }
        let niv = nivel(i);
        if niv == 0 {
            area_piezas += areas[i];
        }

        // Destino: el relleno de marca visible arriba de todo en un punto interior.
        let (destino, destino_marcado) = match punto_interior(&region) {
            Some(p) => marcas
                .iter()
                .rev()
                .find(|(_, _, polys, nonzero)| dentro_de_paths(p, polys, *nonzero))
                .map(|(_, m, _, _)| (if *m == Medida::MarcaTaller { Destino::Taller } else { Destino::Cliente }, true))
                .unwrap_or((Destino::Cliente, false)),
            None => {
                advertencias.push(format!("No se pudo revisar el color de la región {}.", regiones.len() + 1));
                (Destino::Cliente, false)
            }
        };

        let grabado = if union_grabado.is_empty() {
            Vec::new()
        } else {
            clipper2_rust::intersect_d(&region, &union_grabado, FillRule::NonZero, PRECISION)
        };
        let lineas_dentro = lineas_grabado.iter().any(|p| dentro_de_paths(*p, &region, false));
        let tiene_grabado = area_paths(&grabado) > 0.01 || lineas_dentro;
        if destino == Destino::Taller {
            area_taller += area;
        }

        regiones.push(Region {
            numero: 0,
            pieza: 0,
            contorno_idx: i,
            nivel: niv,
            padre: padres[i],
            destino,
            destino_marcado,
            area_mm2: round3(area),
            caja: caja_de(region.iter().flatten().copied()).unwrap_or(Caja { x: 0.0, y: 0.0, ancho: 0.0, alto: 0.0 }),
            tiene_grabado,
            poligonos: a_lista(&region),
            zonas_grabadas: a_lista(&grabado),
        });
    }
    // Se numeran de afuera hacia adentro y de arriba a abajo.
    regiones.sort_by(|a, b| {
        a.nivel
            .cmp(&b.nivel)
            .then(a.caja.y.partial_cmp(&b.caja.y).unwrap())
            .then(a.caja.x.partial_cmp(&b.caja.x).unwrap())
    });
    for (k, r) in regiones.iter_mut().enumerate() {
        r.numero = k + 1;
        r.padre = None;
    }
    let raiz = |mut i: usize| {
        while let Some(p) = padres[i] {
            i = p;
        }
        i
    };
    let numero_de_contorno: Vec<(usize, usize)> = regiones.iter().map(|r| (r.contorno_idx, r.numero)).collect();
    let buscar_numero = |idx: usize| numero_de_contorno.iter().find(|(c, _)| *c == idx).map(|(_, n)| *n).unwrap_or(0);
    for r in regiones.iter_mut() {
        r.pieza = buscar_numero(raiz(r.contorno_idx));
    }
    let contornos_pieza: Vec<(usize, Vec<Pt>)> = regiones
        .iter()
        .filter(|r| r.nivel == 0)
        .map(|r| (r.numero, contornos[r.contorno_idx].clone()))
        .collect();

    let piezas = regiones.iter().filter(|r| r.nivel == 0).count();
    if piezas == 0 && medidas.iter().any(|m| m.elementos > 0) {
        advertencias.push("No hay contornos de corte cerrados: no se encontraron piezas.".into());
    }
    if !desconocidos.is_empty() {
        advertencias.push(format!(
            "Colores sin operación asignada: {}. Revisa la configuración de colores o el diseño.",
            desconocidos.join(", ")
        ));
    }
    let hay_marcas_taller = marcas.iter().any(|(_, m, _, _)| *m == Medida::MarcaTaller);

    let tamano = arbol.size();
    for m in medidas.iter_mut() {
        m.longitud_mm = round3(m.longitud_mm);
        m.area_mm2 = round3(m.area_mm2);
    }
    let analisis = Analisis {
        ancho_documento_mm: round3(tamano.width() as f64 * PX_A_MM),
        alto_documento_mm: round3(tamano.height() as f64 * PX_A_MM),
        caja_trabajo: caja_de(puntos_trabajo.into_iter()),
        operaciones: medidas.into_iter().filter(|m| m.elementos > 0).collect(),
        colores_desconocidos: desconocidos,
        regiones,
        piezas,
        area_piezas_mm2: round3(area_piezas),
        area_taller_mm2: round3(area_taller),
        hay_marcas_taller,
        advertencias,
        colores_tracedraw,
        colores_sin_operacion_tracedraw,
    };
    Ok(Procesado { analisis, elementos, contornos_pieza })
}

// ---------------------------------------------------------------- limpieza para el láser

/// Devuelve el SVG sin las marcas que no son operaciones del láser (rellenos y trazos
/// de los colores marcados con `quitar_al_exportar`). Lo demás queda igual.
pub fn limpiar_svg_para_laser(svg: &str, config: &ConfigColores) -> String {
    let quitar: Vec<&ColorOperacion> = config.colores.iter().filter(|c| c.quitar_al_exportar).collect();
    let es_marca = |valor: &str| -> bool {
        let v = valor.trim().to_ascii_lowercase();
        if v.starts_with('#') || v.starts_with("rgb") {
            if let Some(hex) = normalizar_color_css(&v) {
                return quitar.iter().any(|c| config.buscar(&hex).map(|b| b.operacion == c.operacion).unwrap_or(false));
            }
        }
        match v.as_str() {
            "cyan" | "aqua" => quitar.iter().any(|c| c.operacion == "taller"),
            "white" => quitar.iter().any(|c| c.operacion == "cliente"),
            "yellow" => quitar.iter().any(|c| c.operacion == "zona_cortada"),
            "gray" | "grey" => quitar.iter().any(|c| c.operacion == "guia"),
            _ => false,
        }
    };

    // Reemplaza fill="..." / stroke="..." y las mismas propiedades dentro de style="...".
    let mut salida = String::with_capacity(svg.len());
    let mut resto = svg;
    while let Some(pos) = buscar_atributo(resto) {
        let (antes, desde) = resto.split_at(pos.inicio);
        salida.push_str(antes);
        let valor = &desde[pos.valor_ini - pos.inicio..pos.valor_fin - pos.inicio];
        if pos.es_style {
            salida.push_str(&desde[..pos.valor_ini - pos.inicio]);
            salida.push_str(&limpiar_style(valor, &es_marca));
        } else {
            salida.push_str(&desde[..pos.valor_ini - pos.inicio]);
            salida.push_str(if es_marca(valor) { "none" } else { valor });
        }
        resto = &desde[pos.valor_fin - pos.inicio..];
    }
    salida.push_str(resto);
    salida
}

struct PosAtributo {
    inicio: usize,
    valor_ini: usize,
    valor_fin: usize,
    es_style: bool,
}

fn buscar_atributo(texto: &str) -> Option<PosAtributo> {
    let mut mejor: Option<PosAtributo> = None;
    for (nombre, es_style) in [(" fill=", false), (" stroke=", false), (" style=", true)] {
        if let Some(i) = texto.find(nombre) {
            let comilla_pos = i + nombre.len();
            let comilla = texto[comilla_pos..].chars().next()?;
            if comilla != '"' && comilla != '\'' {
                continue;
            }
            let valor_ini = comilla_pos + 1;
            let valor_fin = valor_ini + texto[valor_ini..].find(comilla)?;
            if mejor.as_ref().map(|m| i < m.inicio).unwrap_or(true) {
                mejor = Some(PosAtributo { inicio: i, valor_ini, valor_fin, es_style });
            }
        }
    }
    mejor
}

fn limpiar_style(style: &str, es_marca: &dyn Fn(&str) -> bool) -> String {
    style
        .split(';')
        .map(|decl| {
            if let Some((k, v)) = decl.split_once(':') {
                let clave = k.trim();
                if (clave == "fill" || clave == "stroke") && es_marca(v) {
                    return format!("{k}:none");
                }
            }
            decl.to_string()
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn normalizar_color_css(v: &str) -> Option<String> {
    let v = v.trim();
    if let Some(h) = v.strip_prefix('#') {
        let (r, g, b) = rgb_de_hex(h)?;
        return Some(hex_de_rgb(r, g, b));
    }
    let dentro = v.strip_prefix("rgb(")?.strip_suffix(')')?;
    let canales: Vec<u8> = dentro
        .split(',')
        .map(|c| c.trim().trim_end_matches('%').parse::<f64>().ok().map(|n| n.clamp(0.0, 255.0) as u8))
        .collect::<Option<Vec<_>>>()?;
    (canales.len() == 3).then(|| hex_de_rgb(canales[0], canales[1], canales[2]))
}

// ---------------------------------------------------------------- utilidades para placas

/// Área en mm² de un conjunto de polígonos (exteriores positivos, huecos restan).
pub fn area_poligonos(polys: &[Vec<[f64; 2]>]) -> f64 {
    let paths: PathsD = polys.iter().map(|p| p.iter().map(|q| Pt::new(q[0], q[1])).collect::<PathD<f64>>()).collect();
    let u = clipper2_rust::union_subjects_d(&paths, FillRule::EvenOdd, PRECISION);
    area_paths(&u)
}

/// Resta `quitar` de `base` (ambos en mm). Sirve para descontar piezas cortadas de una placa.
pub fn restar_poligonos(base: &[Vec<[f64; 2]>], quitar: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
    let a: PathsD = base.iter().map(|p| p.iter().map(|q| Pt::new(q[0], q[1])).collect()).collect();
    let b: PathsD = quitar.iter().map(|p| p.iter().map(|q| Pt::new(q[0], q[1])).collect()).collect();
    a_lista(&clipper2_rust::difference_d(&a, &b, FillRule::NonZero, PRECISION))
}

// ---------------------------------------------------------------- diseño por piezas (acomodo)

/// Matriz afín de SVG: x' = a·x + c·y + e ; y' = b·x + d·y + f.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Matriz {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Matriz {
    pub fn aplicar(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }
    pub fn svg(&self) -> String {
        format!("matrix({} {} {} {} {} {})", r6(self.a), r6(self.b), r6(self.c), r6(self.d), r6(self.e), r6(self.f))
    }
    /// Construye la matriz evaluando una transformación en tres puntos.
    pub fn desde_funcion(t: impl Fn(f64, f64) -> (f64, f64)) -> Matriz {
        let (e, f) = t(0.0, 0.0);
        let (x1, y1) = t(1.0, 0.0);
        let (x2, y2) = t(0.0, 1.0);
        Matriz { a: x1 - e, b: y1 - f, c: x2 - e, d: y2 - f, e, f }
    }
}

fn r6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

#[derive(Debug, Clone, Serialize)]
pub struct ElementoDiseno {
    pub relleno: Option<String>,
    pub trazo: Option<String>,
    pub regla_nonzero: bool,
    /// Trazo en formato de ruta SVG (coordenadas en mm del documento original).
    pub d: String,
    pub imagen: Option<String>,
    pub caja_imagen: Option<Caja>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PiezaDiseno {
    /// Número de la región exterior.
    pub numero: usize,
    pub contorno: Vec<[f64; 2]>,
    pub caja: Caja,
    pub elementos: Vec<ElementoDiseno>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diseno {
    pub analisis: Analisis,
    pub piezas: Vec<PiezaDiseno>,
    /// Elementos que no caen dentro de ninguna pieza (no entran al acomodo).
    pub elementos_sueltos: usize,
}

fn ruta_d(subtrazos: &[Subtrazo]) -> String {
    let mut d = String::new();
    for st in subtrazos {
        for (i, p) in st.puntos.iter().enumerate() {
            d.push_str(if i == 0 { "M" } else { "L" });
            d.push_str(&format!("{} {} ", round3(p.x), round3(p.y)));
        }
        if st.cerrado {
            d.push_str("Z ");
        }
    }
    d.trim_end().to_string()
}

/// Lee el diseño y agrupa cada elemento con la pieza (contorno exterior de corte) que lo contiene.
pub fn leer_diseno(datos: &[u8], config: &ConfigColores) -> Result<Diseno, String> {
    let p = procesar(datos, config)?;
    let mut piezas: Vec<PiezaDiseno> = p
        .contornos_pieza
        .iter()
        .map(|(numero, c)| PiezaDiseno {
            numero: *numero,
            contorno: c.iter().map(|q| [round3(q.x), round3(q.y)]).collect(),
            caja: caja_de(c.iter().copied()).unwrap(),
            elementos: Vec::new(),
        })
        .collect();
    let mut sueltos = 0;
    let mut grupo_de_pieza: Vec<Option<String>> = vec![None; piezas.len()];
    // ¿Está el punto sobre la orilla de algún contorno de pieza?
    let en_orilla = |q: Pt| {
        p.contornos_pieza.iter().any(|(_, c)| {
            (0..c.len()).any(|i| dist_segmento(q, c[i], c[(i + 1) % c.len()]) < 0.05)
        })
    };
    for el_original in &p.elementos {
        // Los trazos que forman la orilla de las piezas no se copian: cada pieza lleva su propio
        // contorno (si dos piezas comparten una línea, cada una se queda con su orilla). Se revisa
        // cada subtrazo: una figura combinada (orilla + ranuras) conserva sus ranuras.
        let mut el = el_original.clone();
        if !el.es_imagen {
            let mut quedan = Vec::new();
            for sub in &el.subtrazos {
                let total = sub.puntos.len();
                let en = sub.puntos.iter().filter(|q| en_orilla(**q)).count();
                if total > 0 && en * 10 >= total * 9 {
                    // Orilla: sirve para saber a qué objeto de TraceDraw pertenece cada pieza.
                    if let Some(g) = el.grupo.as_ref() {
                        for (i, (_, c)) in p.contornos_pieza.iter().enumerate() {
                            let sobre = sub.puntos.iter().filter(|q| (0..c.len()).any(|k| dist_segmento(**q, c[k], c[(k + 1) % c.len()]) < 0.05)).count();
                            if sobre * 10 >= total * 9 {
                                grupo_de_pieza[i].get_or_insert_with(|| g.clone());
                            }
                        }
                    }
                } else {
                    quedan.push(sub.clone());
                }
            }
            if quedan.is_empty() {
                continue;
            }
            el.subtrazos = quedan;
        }
        let muestra = if el.es_imagen {
            el.subtrazos.first().and_then(|s| caja_de(s.puntos.iter().copied())).map(|c| Pt::new(c.x + c.ancho / 2.0, c.y + c.alto / 2.0))
        } else {
            // El primer punto que no está en una orilla (dentro de la pieza).
            el.subtrazos.iter().flat_map(|s| s.puntos.iter().copied()).find(|q| !en_orilla(*q)).or_else(|| el.subtrazos.first().and_then(|s| s.puntos.first().copied()))
        };
        let Some(m) = muestra else { continue };
        // Un elemento pertenece a la pieza cuyo contorno lo contiene.
        let destino = p.contornos_pieza.iter().position(|(_, c)| winding(m, c) != 0 || c.iter().any(|q| dist(*q, m) < 0.05));
        if let (Some(i), Some(g)) = (destino, el.grupo.as_ref()) {
            grupo_de_pieza[i].get_or_insert_with(|| g.clone());
        }
        match destino {
            Some(i) => piezas[i].elementos.push(ElementoDiseno {
                relleno: el.relleno.clone(),
                trazo: el.trazo.clone(),
                regla_nonzero: el.regla_nonzero,
                d: if el.es_imagen { String::new() } else { ruta_d(&el.subtrazos) },
                imagen: el.imagen.clone(),
                caja_imagen: if el.es_imagen { el.subtrazos.first().and_then(|s| caja_de(s.puntos.iter().copied())) } else { None },
            }),
            None => sueltos += 1,
        }
    }
    // El contorno de corte de cada pieza, como trazo propio (va primero).
    let corte = config.colores.iter().find(|c| c.separa_material).map(|c| c.hex.clone()).unwrap_or_else(|| "#ff0000".into());
    for pz in piezas.iter_mut() {
        let d: String = pz.contorno.iter().enumerate().map(|(i, q)| format!("{}{} {} ", if i == 0 { "M" } else { "L" }, q[0], q[1])).collect::<String>() + "Z";
        pz.elementos.insert(0, ElementoDiseno { relleno: None, trazo: Some(corte.clone()), regla_nonzero: false, d, imagen: None, caja_imagen: None });
    }
    // Lo que en TraceDraw es un solo objeto (grupo o figuras soldadas) se acomoda como una sola
    // pieza rígida: su contorno es la envolvente de todas sus partes, así nada se mueve por dentro.
    let mut unidas: Vec<PiezaDiseno> = Vec::new();
    let mut usados = vec![false; piezas.len()];
    for i in 0..piezas.len() {
        if usados[i] {
            continue;
        }
        usados[i] = true;
        let mut pieza = piezas[i].clone();
        let mut miembros: Vec<Vec<[f64; 2]>> = vec![piezas[i].contorno.clone()];
        if let Some(g) = grupo_de_pieza[i].clone() {
            let mut mas = false;
            for j in (i + 1)..piezas.len() {
                if !usados[j] && grupo_de_pieza[j].as_deref() == Some(g.as_str()) {
                    usados[j] = true;
                    mas = true;
                    pieza.contorno.extend(piezas[j].contorno.iter().copied());
                    miembros.push(piezas[j].contorno.clone());
                    pieza.elementos.extend(piezas[j].elementos.iter().cloned());
                }
            }
            if mas {
                // Si las partes se tocan (ranuras en la orilla, piezas soldadas) se unen en una sola
                // forma; si quedan separadas, se usa la envolvente para que viajen juntas.
                let anillos: Vec<Vec<[f64; 2]>> = miembros.iter().map(|c| c.clone()).collect();
                let union = unir_poligonos(&anillos, &[]);
                let exteriores: Vec<Vec<[f64; 2]>> = exterior_y_huecos(&union).into_iter().map(|(e, _)| e).collect();
                pieza.contorno = if exteriores.len() == 1 { exteriores[0].clone() } else { envolvente(&pieza.contorno) };
                pieza.caja = caja_de(pieza.contorno.iter().map(|q| Pt::new(q[0], q[1]))).unwrap();
            }
        }
        unidas.push(pieza);
    }
    let piezas = unidas;
    let mut analisis = p.analisis;
    if sueltos > 0 {
        analisis.advertencias.push(format!("{sueltos} elemento(s) quedan fuera de las piezas y no entran al acomodo."));
    }
    Ok(Diseno { analisis, piezas, elementos_sueltos: sueltos })
}

/// Envolvente convexa (cadena monótona), en el sentido contrario a las manecillas.
fn envolvente(puntos: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut p: Vec<[f64; 2]> = puntos.to_vec();
    p.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap().then(a[1].partial_cmp(&b[1]).unwrap()));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cruz = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut abajo: Vec<[f64; 2]> = Vec::new();
    for q in &p {
        while abajo.len() >= 2 && cruz(abajo[abajo.len() - 2], abajo[abajo.len() - 1], *q) <= 0.0 {
            abajo.pop();
        }
        abajo.push(*q);
    }
    let mut arriba: Vec<[f64; 2]> = Vec::new();
    for q in p.iter().rev() {
        while arriba.len() >= 2 && cruz(arriba[arriba.len() - 2], arriba[arriba.len() - 1], *q) <= 0.0 {
            arriba.pop();
        }
        arriba.push(*q);
    }
    abajo.pop();
    arriba.pop();
    abajo.extend(arriba);
    abajo
}

impl Diseno {
    /// SVG solo con el contorno exterior de cada pieza (id = "pieza-N"), para que el acomodador
    /// no confunda las regiones interiores con huecos. Devuelve también el desplazamiento aplicado.
    /// Desplazamiento global (para que no haya coordenadas negativas).
    fn desplazamiento_global(&self) -> (f64, f64) {
        let todas = self.piezas.iter().flat_map(|p| p.contorno.iter().map(|q| Pt::new(q[0], q[1])));
        let caja = caja_de(todas).unwrap_or(Caja { x: 0.0, y: 0.0, ancho: 1.0, alto: 1.0 });
        (if caja.x < 0.0 { -caja.x } else { 0.0 }, if caja.y < 0.0 { -caja.y } else { 0.0 })
    }

    /// Desplazamiento de cada pieza en el SVG para Nestbolt: las piezas van separadas en fila,
    /// porque piezas que se tocan comparten orillas y Nestbolt las uniría en un solo trazo.
    /// Diseño (x, y) → SVG de contornos (x + dx, y + dy).
    pub fn desplazamiento(&self, numero: usize) -> (f64, f64) {
        let (gx, gy) = self.desplazamiento_global();
        let mut cursor = 0.0;
        for p in &self.piezas {
            let ox = cursor - (p.caja.x + gx);
            if p.numero == numero {
                return (gx + ox, gy);
            }
            cursor += p.caja.ancho + 10.0;
        }
        (gx, gy)
    }

    /// SVG solo con el contorno exterior de cada pieza (id = "pieza-N"), cada una separada de las
    /// demás. Devuelve también el desplazamiento global (el de cada pieza está en `desplazamiento`).
    pub fn svg_contornos(&self) -> (String, f64, f64) {
        let (gx, gy) = self.desplazamiento_global();
        let ancho: f64 = self.piezas.iter().map(|p| p.caja.ancho + 10.0).sum::<f64>().ceil() + 1.0;
        let alto = self.piezas.iter().map(|p| p.caja.y + gy + p.caja.alto).fold(1.0f64, f64::max).ceil() + 1.0;
        let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{ancho}mm" height="{alto}mm" viewBox="0 0 {ancho} {alto}">"#);
        for p in &self.piezas {
            let (dx, dy) = self.desplazamiento(p.numero);
            let mut d: String = p
                .contorno
                .iter()
                .enumerate()
                .map(|(i, q)| format!("{}{} {} ", if i == 0 { "M" } else { "L" }, round3(q[0] + dx), round3(q[1] + dy)))
                .collect();
            // El primer punto se repite al final: el acomodador quiere el contorno cerrado de verdad.
            if let (Some(a), Some(b)) = (p.contorno.first(), p.contorno.last()) {
                if dist(Pt::new(a[0], a[1]), Pt::new(b[0], b[1])) > 1e-6 {
                    d.push_str(&format!("L{} {} ", round3(a[0] + dx), round3(a[1] + dy)));
                }
            }
            s.push_str(&format!(r##"<path id="pieza-{}" d="{}Z" fill="none" stroke="#ff0000"/>"##, p.numero, d));
        }
        s.push_str("</svg>");
        (s, gx, gy)
    }

    pub fn pieza(&self, numero: usize) -> Option<&PiezaDiseno> {
        self.piezas.iter().find(|p| p.numero == numero)
    }

    /// Huecos de la pieza (lo que queda dentro de un corte interior, como el triángulo de una A)
    /// que nadie marcó: es material del taller que ya no está unido a la placa.
    pub fn huecos_pieza(&self, numero: usize) -> Vec<&Region> {
        self.analisis
            .regiones
            .iter()
            .filter(|r| r.pieza == numero && r.nivel % 2 == 1 && r.destino == Destino::Cliente && !r.destino_marcado)
            .collect()
    }

    /// Regiones de la pieza que se quedan en el taller (cian), en coordenadas del documento.
    pub fn regiones_taller(&self, numero: usize) -> Vec<&Region> {
        self.analisis.regiones.iter().filter(|r| r.pieza == numero && r.destino == Destino::Taller).collect()
    }
}

/// Dibuja las piezas colocadas en una placa como SVG para el láser.
/// Quita las marcas que no son operaciones; con `solo_operacion` deja solo los elementos de esa operación.
pub fn componer_svg(
    diseno: &Diseno,
    colocaciones: &[(usize, Matriz)],
    ancho_mm: f64,
    alto_mm: f64,
    config: &ConfigColores,
    solo_operacion: Option<&str>,
    titulo: &str,
) -> String {
    let op_de = |hex: &Option<String>| hex.as_deref().and_then(|h| config.buscar(h));
    let es_marca = |hex: &Option<String>| op_de(hex).map(|o| o.quitar_al_exportar).unwrap_or(false);
    let mut s = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{a}mm" height="{h}mm" viewBox="0 0 {a} {h}">
<title>{t}</title>
"#,
        a = round3(ancho_mm),
        h = round3(alto_mm),
        t = escapar_xml(titulo)
    );
    for (numero, m) in colocaciones {
        let Some(p) = diseno.pieza(*numero) else { continue };
        let mut cuerpo = String::new();
        for el in &p.elementos {
            if let Some(img) = &el.imagen {
                if solo_operacion.map(|o| o == "grabado_foto").unwrap_or(true) {
                    if let Some(c) = &el.caja_imagen {
                        cuerpo.push_str(&format!(
                            r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" href="{}"/>"#,
                            round3(c.x), round3(c.y), round3(c.ancho), round3(c.alto), img
                        ));
                    }
                }
                continue;
            }
            let trazo = if es_marca(&el.trazo) { None } else { el.trazo.clone() };
            let relleno = if es_marca(&el.relleno) { None } else { el.relleno.clone() };
            if let Some(op) = solo_operacion {
                let coincide = |h: &Option<String>| op_de(h).map(|o| o.operacion == op).unwrap_or(false);
                if !coincide(&trazo) && !coincide(&relleno) {
                    continue;
                }
            }
            if trazo.is_none() && relleno.is_none() {
                continue;
            }
            cuerpo.push_str(&format!(
                r#"<path d="{}" fill="{}" stroke="{}" stroke-width="0.1"{}/>"#,
                el.d,
                relleno.as_deref().unwrap_or("none"),
                trazo.as_deref().unwrap_or("none"),
                if el.regla_nonzero { "" } else { r#" fill-rule="evenodd""# }
            ));
        }
        if !cuerpo.is_empty() {
            s.push_str(&format!(r#"<g id="pieza-{}" transform="{}">{}</g>"#, numero, m.svg(), cuerpo));
            s.push('\n');
        }
    }
    s.push_str("</svg>\n");
    s
}

fn escapar_xml(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn transformar_anillos(anillos: &[Vec<[f64; 2]>], m: &Matriz) -> Vec<Vec<[f64; 2]>> {
    anillos
        .iter()
        .map(|a| a.iter().map(|q| { let (x, y) = m.aplicar(q[0], q[1]); [round3(x), round3(y)] }).collect())
        .collect()
}

fn a_paths(polys: &[Vec<[f64; 2]>]) -> PathsD {
    polys.iter().map(|p| p.iter().map(|q| Pt::new(q[0], q[1])).collect()).collect()
}

/// Une polígonos (por ejemplo, las zonas ya cortadas de una placa con las nuevas).
pub fn unir_poligonos(a: &[Vec<[f64; 2]>], b: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
    let mut todos = a_paths(a);
    todos.extend(a_paths(b));
    if todos.is_empty() {
        return Vec::new();
    }
    a_lista(&clipper2_rust::union_subjects_d(&todos, FillRule::NonZero, PRECISION))
}

/// Separa un conjunto de anillos (exteriores y huecos) en piezas físicamente separadas.
/// Cada componente es su anillo exterior seguido de sus huecos. Ordenadas de mayor a menor área.
pub fn separar_componentes(polys: &[Vec<[f64; 2]>]) -> Vec<Vec<Vec<[f64; 2]>>> {
    let limpios = clipper2_rust::union_subjects_d(&a_paths(polys), FillRule::EvenOdd, PRECISION);
    if limpios.is_empty() {
        return Vec::new();
    }
    // El signo del área distingue exteriores de huecos (el mayor anillo marca el signo exterior).
    let mayor = limpios.iter().max_by(|a, b| area_firmada(a).abs().partial_cmp(&area_firmada(b).abs()).unwrap()).unwrap();
    let signo_ext = area_firmada(mayor).signum();
    let (exteriores, huecos): (Vec<&PathD<f64>>, Vec<&PathD<f64>>) = limpios.iter().partition(|p| area_firmada(p).signum() == signo_ext);
    let mut comps: Vec<(f64, Vec<Vec<[f64; 2]>>)> = exteriores
        .iter()
        .map(|e| (area_firmada(e).abs(), vec![e.iter().map(|q| [round3(q.x), round3(q.y)]).collect()]))
        .collect();
    for h in huecos {
        let m = h[0];
        // El hueco va con el exterior más chico que lo contiene.
        let mut mejor: Option<usize> = None;
        for (i, e) in exteriores.iter().enumerate() {
            if winding(m, e) != 0 && mejor.map(|j| comps[i].0 < comps[j].0).unwrap_or(true) {
                mejor = Some(i);
            }
        }
        if let Some(i) = mejor {
            comps[i].1.push(h.iter().map(|q| [round3(q.x), round3(q.y)]).collect());
        }
    }
    comps.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    comps.into_iter().map(|(_, c)| c).collect()
}

/// Caja (x, y, ancho, alto) de un conjunto de anillos.
pub fn caja_anillos(polys: &[Vec<[f64; 2]>]) -> Option<Caja> {
    caja_de(polys.iter().flatten().map(|q| Pt::new(q[0], q[1])))
}

/// Mueve los anillos para que su caja empiece en (0, 0).
pub fn llevar_a_origen(polys: &[Vec<[f64; 2]>]) -> (Vec<Vec<[f64; 2]>>, f64, f64) {
    match caja_anillos(polys) {
        Some(c) => (
            polys.iter().map(|a| a.iter().map(|q| [round3(q[0] - c.x), round3(q[1] - c.y)]).collect()).collect(),
            c.x,
            c.y,
        ),
        None => (Vec::new(), 0.0, 0.0),
    }
}

/// Separa anillos en exterior (el de mayor área) y huecos, como los pide el acomodador.
pub fn exterior_y_huecos(polys: &[Vec<[f64; 2]>]) -> Vec<(Vec<[f64; 2]>, Vec<Vec<[f64; 2]>>)> {
    separar_componentes(polys)
        .into_iter()
        .map(|mut c| {
            let ext = c.remove(0);
            (ext, c)
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn svg(cuerpo: &str) -> Vec<u8> {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="200mm" height="200mm" viewBox="0 0 200 200">{cuerpo}</svg>"#
        )
        .into_bytes()
    }

    #[test]
    fn mide_corte_de_un_rectangulo() {
        let a = analizar_svg(&svg(r##"<rect x="10" y="10" width="50" height="20" fill="none" stroke="#ff0000"/>"##), &ConfigColores::default()).unwrap();
        let corte = a.operacion("corte").unwrap();
        assert!((corte.longitud_mm - 140.0).abs() < 0.01, "{}", corte.longitud_mm);
        assert_eq!(a.piezas, 1);
        assert!((a.area_piezas_mm2 - 1000.0).abs() < 0.1);
        assert_eq!(a.regiones[0].destino, Destino::Cliente);
    }

    #[test]
    fn tres_circulos_disco_central_cian_es_del_taller() {
        let cuerpo = r##"
            <circle cx="100" cy="100" r="90" fill="none" stroke="#ff0000"/>
            <circle cx="100" cy="100" r="60" fill="none" stroke="#ff0000"/>
            <circle cx="100" cy="100" r="30" fill="#00ffff" stroke="#ff0000"/>
            <rect x="95" y="12" width="10" height="10" fill="#0000ff"/>
            <rect x="95" y="95" width="10" height="10" fill="#0000ff"/>"##;
        let a = analizar_svg(&svg(cuerpo), &ConfigColores::default()).unwrap();
        assert_eq!(a.regiones.len(), 3, "{:?}", a.regiones.iter().map(|r| r.area_mm2).collect::<Vec<_>>());
        let exterior = &a.regiones[0];
        assert_eq!(exterior.nivel, 0);
        assert_eq!(exterior.destino, Destino::Cliente);
        assert!(exterior.tiene_grabado);
        let medio = a.regiones.iter().find(|r| r.nivel == 1).unwrap();
        assert_eq!(medio.destino, Destino::Cliente);
        assert!(!medio.tiene_grabado);
        let disco = a.regiones.iter().find(|r| r.nivel == 2).unwrap();
        assert_eq!(disco.destino, Destino::Taller);
        assert!(disco.tiene_grabado, "el grabado del centro queda anotado en el retazo");
        assert!((a.operacion("grabado_relleno").unwrap().area_mm2 - 200.0).abs() < 0.5);
        assert!(a.hay_marcas_taller);
        assert_eq!(a.piezas, 1);
    }

    #[test]
    fn blanco_encima_del_cian_regresa_al_cliente() {
        let cuerpo = r##"
            <rect x="10" y="10" width="100" height="100" fill="#00ffff" stroke="#ff0000"/>
            <rect x="40" y="40" width="40" height="40" fill="#ffffff" stroke="#ff0000"/>"##;
        let a = analizar_svg(&svg(cuerpo), &ConfigColores::default()).unwrap();
        let marco = a.regiones.iter().find(|r| r.nivel == 0).unwrap();
        let centro = a.regiones.iter().find(|r| r.nivel == 1).unwrap();
        assert_eq!(marco.destino, Destino::Taller);
        assert_eq!(centro.destino, Destino::Cliente);
    }

    #[test]
    fn colores_desconocidos_y_textos_se_avisan() {
        let a = analizar_svg(&svg(r##"<rect x="0" y="0" width="10" height="10" fill="none" stroke="#123456"/>"##), &ConfigColores::default()).unwrap();
        assert_eq!(a.colores_desconocidos, vec!["#123456".to_string()]);
        assert!(!a.advertencias.is_empty());
    }

    #[test]
    fn limpia_marcas_para_el_laser() {
        let entrada = r##"<svg><circle fill="#00FFFF" stroke="#ff0000"/><rect style="fill:#ffff00;stroke:#0000ff"/></svg>"##;
        let salida = limpiar_svg_para_laser(entrada, &ConfigColores::default());
        assert!(salida.contains(r##"fill="none" stroke="#ff0000""##), "{salida}");
        assert!(salida.contains("fill:none;stroke:#0000ff"), "{salida}");
    }

    #[test]
    fn diseno_agrupa_elementos_por_pieza_y_compone() {
        let cuerpo = r##"
            <circle cx="50" cy="50" r="40" fill="none" stroke="#ff0000"/>
            <circle cx="50" cy="50" r="10" fill="#00ffff" stroke="#ff0000"/>
            <rect x="40" y="20" width="20" height="5" fill="#0000ff"/>
            <rect x="120" y="10" width="40" height="30" fill="none" stroke="#ff0000"/>"##;
        let d = leer_diseno(&svg(cuerpo), &ConfigColores::default()).unwrap();
        assert_eq!(d.piezas.len(), 2);
        let circulo = d.piezas.iter().find(|p| p.caja.x < 20.0).unwrap();
        assert_eq!(circulo.elementos.len(), 3);
        assert_eq!(d.regiones_taller(circulo.numero).len(), 1);
        let m = Matriz::desde_funcion(|x, y| (x + 100.0, y + 5.0));
        let salida = componer_svg(&d, &[(circulo.numero, m)], 300.0, 200.0, &ConfigColores::default(), None, "prueba");
        assert!(!salida.contains("#00ffff"), "el cian no va al láser");
        assert!(salida.contains("#0000ff") && salida.contains("#ff0000"));
        let solo_corte = componer_svg(&d, &[(circulo.numero, m)], 300.0, 200.0, &ConfigColores::default(), Some("corte"), "prueba");
        assert!(!solo_corte.contains("#0000ff"));
    }

    #[test]
    fn componentes_de_una_placa_partida() {
        let placa = vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]]];
        let franja = vec![vec![[60.0, -1.0], [62.0, -1.0], [62.0, 51.0], [60.0, 51.0]]];
        let resto = restar_poligonos(&placa, &franja);
        let comps = separar_componentes(&resto);
        assert_eq!(comps.len(), 2);
        assert!(area_poligonos(&comps[0]) > area_poligonos(&comps[1]));
    }

    #[test]
    fn resta_pieza_de_una_placa() {
        let placa = vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]];
        let pieza = vec![vec![[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]]];
        let resto = restar_poligonos(&placa, &pieza);
        assert!((area_poligonos(&resto) - 9600.0).abs() < 0.1);
    }
}

/// Caja (en mm, mismas coordenadas que `leer_diseno`) del primer elemento cuyo id empieza con `prefijo`.
/// Sirve para ubicar la plantilla de la placa dentro del SVG que regresa de TraceDraw.
pub fn caja_por_id(datos: &[u8], prefijo: &str) -> Option<(String, Caja)> {
    let texto = nombres_a_id(&String::from_utf8_lossy(datos));
    let arbol = usvg::Tree::from_data(texto.as_bytes(), &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    fn buscar(g: &usvg::Group, prefijo: &str) -> Option<(String, usvg::Rect)> {
        for n in g.children() {
            if n.id().starts_with(prefijo) {
                return Some((n.id().to_string(), n.abs_bounding_box()?));
            }
            if let usvg::Node::Group(h) = n {
                if let Some(r) = buscar(h, prefijo) {
                    return Some(r);
                }
            }
        }
        None
    }
    let (id, r) = buscar(arbol.root(), prefijo)?;
    Some((
        id,
        Caja { x: r.left() as f64 * PX_A_MM, y: r.top() as f64 * PX_A_MM, ancho: r.width() as f64 * PX_A_MM, alto: r.height() as f64 * PX_A_MM },
    ))
}

/// Área (mm²) de la figura cuyo id empieza con `prefijo` (la placa dibujada en TraceDraw).
pub fn area_por_id(datos: &[u8], prefijo: &str) -> Option<f64> {
    let texto = nombres_a_id(&String::from_utf8_lossy(datos));
    let arbol = usvg::Tree::from_data(texto.as_bytes(), &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    fn buscar<'a>(g: &'a usvg::Group, prefijo: &str) -> Option<&'a usvg::Path> {
        for n in g.children() {
            match n {
                usvg::Node::Path(p) if p.id().starts_with(prefijo) => return Some(p),
                usvg::Node::Group(h) => {
                    if let Some(r) = buscar(h, prefijo) {
                        return Some(r);
                    }
                }
                _ => {}
            }
        }
        None
    }
    let p = buscar(arbol.root(), prefijo)?;
    let anillos: Vec<Vec<[f64; 2]>> = subtrazos_de_path(p).iter().filter(|s| s.puntos.len() >= 3).map(|s| s.puntos.iter().map(|q| [q.x, q.y]).collect()).collect();
    if anillos.is_empty() {
        return None;
    }
    Some(area_poligonos(&anillos))
}

#[cfg(test)]
mod pruebas_nombres {
    #[test]
    fn copia_data_name_al_id() {
        let s = super::nombres_a_id(r#"<svg><g id="1" data-name="pos-sel__op-t-corte"><path id="7" data-name='op-r-taller' d="M0 0"/><rect data-name="op-t-corte" x="1"/></g></svg>"#);
        assert!(s.contains(r#"<g id="pos-sel__op-t-corte" data-name="pos-sel__op-t-corte">"#), "{s}");
        assert!(s.contains(r#"id="op-r-taller""#), "{s}");
        assert!(s.contains(r#"<rect id="op-t-corte" data-name="op-t-corte" x="1"/>"#), "{s}");
    }
}

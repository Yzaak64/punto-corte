//! Tickets / pedidos con los nombres de campo de la v2.

use crate::archivos;
use crate::comun::{como_f64, como_texto, notificar, slug, tiene_rol, ApiError, Estado, Resultado};
use crate::entidad::{campo, campo_enum, Entidad, Tipo::*};
use crate::placas;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use sqlx::Row;

pub static TICKETS: Entidad = Entidad {
    tabla: "tickets",
    campos: &[
        campo(&["folio"], "folio", Texto),
        campo(&["cliente", "cliente_nombre"], "cliente_nombre", Texto),
        campo(&["telefono", "cliente_telefono"], "cliente_telefono", Texto),
        campo(&["descripcion"], "descripcion", Texto),
        campo(&["lugar"], "lugar", Texto),
        campo(&["link"], "link", Texto),
        campo(&["fecha_tentativa"], "fecha_tentativa", Fecha),
        campo(&["fecha_evento"], "fecha_evento", Fecha),
        campo_enum(&["estado_produccion"], "estado_produccion", "estado_produccion"),
        campo_enum(&["estado_pago"], "estado_pago", "estado_pago"),
        campo(&["total"], "total", Numero),
        campo(&["anticipo", "anticipo_acordado"], "anticipo_acordado", Numero),
        campo(&["monto_pagado"], "monto_pagado", Numero),
        campo(&["disenador", "responsable_diseno"], "responsable_diseno", Texto),
        campo(&["operador", "responsable_corte"], "responsable_corte", Texto),
        campo(&["costo_corte"], "costo_corte", Numero),
        campo(&["costo_diseno"], "costo_diseno", Numero),
        campo(&["mano_obra"], "mano_obra", Numero),
        campo(&["notas"], "notas", Texto),
        campo(&["carpeta"], "carpeta", Texto),
    ],
    filtro_listado: "",
    orden: "t.id DESC",
};

const ESTADOS_PRODUCCION: &[&str] = &[
    "pendiente", "cotizacion", "por_disenar", "por_cortar", "en_corte", "correccion", "listo", "entregado",
];
const ESTADOS_PAGO: &[&str] = &["pendiente_pago", "anticipo", "pagado"];

/// Limpia lo que la v2 calcula o que no debe guardarse tal cual.
fn preparar(cuerpo: &Value) -> Result<Value, ApiError> {
    let mut c = cuerpo.clone();
    if let Some(o) = c.as_object_mut() {
        o.remove("folio"); // el servidor asigna el folio
        o.remove("carpeta");
        o.remove("saldo");
        for (clave, validos) in [("estado_produccion", ESTADOS_PRODUCCION), ("estado_pago", ESTADOS_PAGO)] {
            if let Some(v) = o.get(clave).and_then(|v| v.as_str()) {
                if !validos.contains(&v) {
                    return Err(ApiError::solicitud(format!("Estado no válido: {v}")));
                }
            }
        }
    }
    Ok(c)
}

async fn archivos_de(st: &Estado, ticket_id: i32) -> Resultado<Value> {
    let filas = sqlx::query(
        "SELECT id, nombre_original AS nombre, COALESCE(etapa, CASE WHEN tipo::text = 'referencia' THEN 'referencia' ELSE 'tentativo' END) AS etapa,
                version, material_id, operacion, extension, tamano_bytes, creado_en::text AS creado_en,
                analisis IS NOT NULL AS tiene_analisis
         FROM archivos_ticket WHERE ticket_id = $1 ORDER BY id",
    )
    .bind(ticket_id)
    .fetch_all(&st.pool)
    .await?;
    Ok(Value::Array(
        filas
            .iter()
            .map(|r| {
                json!({
                    "id": r.get::<i32, _>("id"),
                    "nombre": r.get::<String, _>("nombre"),
                    "etapa": r.get::<String, _>("etapa"),
                    "version": r.get::<Option<i32>, _>("version"),
                    "material_id": r.get::<Option<i32>, _>("material_id"),
                    "operacion": r.get::<Option<String>, _>("operacion"),
                    "extension": r.get::<String, _>("extension"),
                    "tamano_bytes": r.get::<Option<i64>, _>("tamano_bytes"),
                    "creado_en": r.get::<Option<String>, _>("creado_en"),
                    "tiene_analisis": r.get::<bool, _>("tiene_analisis"),
                })
            })
            .collect(),
    ))
}

/// Revisa los materiales y productos del ticket:
/// - `pendientes`: los que todavía tienen precio estimado (o no tienen precio). Mientras haya alguno,
///   el ticket no puede pasar a Listo ni a Entregado.
/// - `extra`: diferencia entre el costo real y el estimado de lo que se cotizó con precio estimado.
///   Positivo = el material salió más caro (pérdida para el local); negativo = salió más barato.
pub async fn revisar_costos(st: &Estado, datos: &Value) -> Resultado<(Vec<String>, f64)> {
    let (p, e, _) = costos_ticket(st, datos).await?;
    Ok((p, e))
}

/// Pendientes, costo extra y costo real de material (incluye productos de inventario y filas "Extra").
pub async fn costos_ticket(st: &Estado, datos: &Value) -> Resultado<(Vec<String>, f64, f64)> {
    let mut pendientes = Vec::new();
    let mut extra = 0.0;
    let mut material = 0.0;
    let filas = datos.get("materiales").and_then(|m| m.as_array()).cloned().unwrap_or_default();
    let productos = datos.get("inventario_items").and_then(|m| m.as_array()).cloned().unwrap_or_default();
    if filas.is_empty() && productos.is_empty() {
        return Ok((pendientes, extra, material));
    }
    let mats = sqlx::query(
        "SELECT id, nombre, COALESCE(costo_placa, 0)::float8 AS costo, precio_es_estimado,
                CASE WHEN es_unidad_area(unidad) THEN COALESCE(ancho_cm, 0) * COALESCE(alto_cm, 0)
                     ELSE COALESCE(NULLIF(contenido, 0), 1) END::float8 AS presentacion
         FROM materiales",
    )
    .fetch_all(&st.pool)
    .await?;
    for f in &filas {
        if f.get("material_uso").and_then(|u| u.as_str()) == Some("Extra") {
            material += como_f64(f.get("costo_manual")).unwrap_or(0.0);
            continue;
        }
        if f.get("origen").and_then(|o| o.as_str()) == Some("Inventario") {
            continue;
        }
        let nombre_fila = como_texto(f.get("nombre_personalizado")).unwrap_or_else(|| "Material".into());
        let Some(mid) = crate::comun::como_i64(f.get("material_id")) else {
            pendientes.push(nombre_fila);
            continue;
        };
        let Some(m) = mats.iter().find(|m| m.get::<i32, _>("id") as i64 == mid) else { continue };
        // Cuánto se usa (cm² o su unidad) × costo real por unidad.
        let presentacion: f64 = m.get("presentacion");
        let cant = como_f64(f.get("cantidad")).unwrap_or(1.0);
        let piezas = como_f64(f.get("unidades_piezas")).unwrap_or(1.0).max(1.0);
        let uso = if f.get("modo_cobro").and_then(|v| v.as_str()) == Some("paquete") {
            presentacion * cant
        } else if let Some(u) = como_f64(f.get("uso_total")) {
            u
        } else {
            let (a, h) = (como_f64(f.get("ancho_cm")).unwrap_or(0.0), como_f64(f.get("alto_cm")).unwrap_or(0.0));
            if a > 0.0 && h > 0.0 { a * h * cant * piezas } else { cant * piezas }
        };
        if presentacion > 0.0 {
            material += uso * m.get::<f64, _>("costo") / presentacion;
        }
        if m.get::<bool, _>("precio_es_estimado") {
            pendientes.push(m.get("nombre"));
            continue;
        }
        let fue_estimado = f.get("precio_estimado").and_then(|v| v.as_bool()).unwrap_or(false);
        if let (true, Some(unit_est), Some(uso)) = (fue_estimado, como_f64(f.get("costo_unit_estimado")), como_f64(f.get("uso_total"))) {
            let presentacion: f64 = m.get("presentacion");
            if presentacion > 0.0 {
                let unit_real = m.get::<f64, _>("costo") / presentacion;
                extra += uso * (unit_real - unit_est);
            }
        }
    }
    if !productos.is_empty() {
        let prods = sqlx::query("SELECT id, nombre, COALESCE(costo, 0)::float8 AS costo, precio_es_estimado FROM productos")
            .fetch_all(&st.pool)
            .await?;
        for f in &productos {
            let Some(pid) = crate::comun::como_i64(f.get("producto_id")) else { continue };
            let Some(p) = prods.iter().find(|p| p.get::<i32, _>("id") as i64 == pid) else { continue };
            material += como_f64(f.get("cantidad")).unwrap_or(1.0) * p.get::<f64, _>("costo");
            if p.get::<bool, _>("precio_es_estimado") {
                pendientes.push(p.get("nombre"));
            } else if f.get("precio_estimado").and_then(|v| v.as_bool()).unwrap_or(false) {
                if let Some(est) = como_f64(f.get("costo_unit_estimado")) {
                    extra += como_f64(f.get("cantidad")).unwrap_or(1.0) * (p.get::<f64, _>("costo") - est);
                }
            }
        }
    }
    pendientes.dedup();
    Ok((pendientes, (extra * 100.0).round() / 100.0, (material * 100.0).round() / 100.0))
}

async fn completar(st: &Estado, mut tk: Value) -> Resultado<Value> {
    let id = tk.get("id").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let total = como_f64(tk.get("total")).unwrap_or(0.0);
    let pagado = como_f64(tk.get("monto_pagado")).unwrap_or(0.0).max(como_f64(tk.get("anticipo")).unwrap_or(0.0));
    let archivos = archivos_de(st, id).await?;
    let reservas: Vec<Value> = sqlx::query(
        "SELECT r.material_id, m.nombre, (r.area_mm2 / 100)::float8 AS area_cm2 FROM reservas_material r
         JOIN materiales m ON m.id = r.material_id WHERE r.ticket_id = $1 AND r.estado = 'reservada'",
    )
    .bind(id)
    .fetch_all(&st.pool)
    .await?
    .iter()
    .map(|r| json!({ "material_id": r.get::<i32, _>("material_id"), "material": r.get::<String, _>("nombre"), "area_cm2": r.get::<f64, _>("area_cm2").round() }))
    .collect();
    let acomodos: Vec<Value> = sqlx::query(
        "SELECT a.id, a.estado, a.material_id, m.nombre AS material, a.copias, a.creado_en::text AS creado_en
         FROM acomodos a JOIN materiales m ON m.id = a.material_id WHERE a.ticket_id = $1 AND a.estado <> 'cancelado' ORDER BY a.id",
    )
    .bind(id)
    .fetch_all(&st.pool)
    .await?
    .iter()
    .map(|r| {
        json!({ "id": r.get::<i32, _>("id"), "estado": r.get::<String, _>("estado"), "material_id": r.get::<i32, _>("material_id"),
                "material": r.get::<String, _>("material"), "copias": r.get::<i32, _>("copias"), "creado_en": r.get::<Option<String>, _>("creado_en") })
    })
    .collect();
    let (pendientes, costo_extra, costo_material) = costos_ticket(st, &tk).await?;
    if let Some(o) = tk.as_object_mut() {
        o.insert("costo_material".into(), json!(costo_material));
        o.insert("precios_pendientes".into(), json!(pendientes));
        o.insert("costo_extra".into(), json!(costo_extra));
        o.insert("saldo".into(), json!(((total - pagado).max(0.0) * 100.0).round() / 100.0));
        o.insert("archivos".into(), archivos);
        o.insert("reservas".into(), Value::Array(reservas));
        o.insert("acomodos".into(), Value::Array(acomodos));
    }
    Ok(tk)
}

pub async fn obtener_ticket(st: &Estado, id: i32) -> Resultado<Value> {
    let tk = TICKETS.obtener(&st.pool, id).await?;
    completar(st, tk).await
}

/// Quien solo es diseñador u operador ve únicamente los tickets en los que participa.
fn puede_ver(claims: &crate::auth::Claims, tk: &Value) -> bool {
    if tiene_rol(&claims.roles, &["vendedor"]) {
        return true;
    }
    let nombre = claims.nombre.trim().to_lowercase();
    let participa = |campo: &str| {
        como_texto(tk.get(campo)).map(|v| !nombre.is_empty() && v.to_lowercase().contains(&nombre)).unwrap_or(false)
    };
    (claims.roles.iter().any(|r| r == "disenador") && participa("disenador"))
        || (claims.roles.iter().any(|r| r == "operador") && participa("operador"))
}

pub async fn listar_tickets(State(st): State<Estado>, axum::Extension(claims): axum::Extension<crate::auth::Claims>) -> Resultado<Json<Vec<Value>>> {
    let lista = TICKETS.listar(&st.pool).await?;
    let mut salida = Vec::with_capacity(lista.len());
    for tk in lista.into_iter().filter(|t| puede_ver(&claims, t)) {
        salida.push(completar(&st, tk).await?);
    }
    Ok(Json(salida))
}

pub async fn ver_ticket(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<Json<Value>> {
    Ok(Json(obtener_ticket(&st, id).await?))
}

pub async fn crear_ticket(State(st): State<Estado>, Json(cuerpo): Json<Value>) -> Resultado<(StatusCode, Json<Value>)> {
    let c = preparar(&cuerpo)?;
    let cliente = como_texto(c.get("cliente").or(c.get("cliente_nombre"))).unwrap_or_default();
    if cliente.is_empty() {
        return Err(ApiError::solicitud("Falta el nombre del cliente"));
    }
    let mut tx = st.pool.begin().await?;
    let temporal = format!("TMP-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
    let mut fijos = vec![("folio", json!(temporal))];
    if c.get("descripcion").is_none() {
        fijos.push(("descripcion", json!("")));
    }
    let id = TICKETS.insertar(&mut *tx, &c, &fijos).await?;
    let folio = format!("T-{id:04}");
    let carpeta = format!("tickets/{}_{}", folio, slug(&cliente));
    sqlx::query("UPDATE tickets SET folio = $2, carpeta = $3 WHERE id = $1")
        .bind(id)
        .bind(&folio)
        .bind(&carpeta)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    archivos::crear_carpetas_ticket(&st, &carpeta).await?;
    placas::recalcular_reservas_ticket(&st.pool, id).await?;
    notificar(&st.pool, "ticket_nuevo", &format!("Nuevo ticket {folio}"), &format!("{cliente}: {}", como_texto(c.get("descripcion")).unwrap_or_default()), Some(id)).await;
    Ok((StatusCode::CREATED, Json(obtener_ticket(&st, id).await?)))
}

pub async fn actualizar_ticket(State(st): State<Estado>, Path(id): Path<i32>, Json(cuerpo): Json<Value>) -> Resultado<Json<Value>> {
    let cuerpo = TICKETS.preparar_sync(&st.pool, id, &cuerpo).await?;
    let c = preparar(&cuerpo)?;
    // No se cierra un ticket (Listo / Entregado) sin los precios reales de todo lo que usa.
    if let Some(estado) = c.get("estado_produccion").and_then(|e| e.as_str()).filter(|e| *e == "listo" || *e == "entregado") {
        let actual = TICKETS.obtener(&st.pool, id).await?;
        let mut combinado = actual.clone();
        for k in ["materiales", "inventario_items"] {
            if let (Some(v), Some(o)) = (c.get(k), combinado.as_object_mut()) {
                o.insert(k.into(), v.clone());
            }
        }
        // Los materiales con SVG de corte necesitan su cierre (máquina y tiempo de láser).
        let sin_cerrar: Vec<String> = sqlx::query_scalar(
            "SELECT m.nombre || ' [acomodo #' || a.id || ']' FROM acomodos a JOIN materiales m ON m.id = a.material_id
             WHERE a.ticket_id = $1 AND a.estado = 'confirmado' ORDER BY a.id",
        )
        .bind(id)
        .fetch_all(&st.pool)
        .await?;
        if !sin_cerrar.is_empty() {
            return Err(ApiError::solicitud(format!(
                "Antes de pasar a {} cierra el corte (máquina y tiempo de láser) de: {}",
                if estado == "listo" { "Listo" } else { "Entregado" },
                sin_cerrar.join(", ")
            )));
        }
        let (pendientes, _) = revisar_costos(&st, &combinado).await?;
        if !pendientes.is_empty() {
            return Err(ApiError::solicitud(format!(
                "No se puede pasar a {} todavía: faltan los precios reales de {}. Regístralos al comprar (Compras → Editar).",
                if estado == "listo" { "Listo" } else { "Entregado" },
                pendientes.join(", ")
            )));
        }
    }
    TICKETS.actualizar(&st.pool, id, &c, &[]).await?;
    placas::recalcular_reservas_ticket(&st.pool, id).await?;
    Ok(Json(obtener_ticket(&st, id).await?))
}

pub async fn eliminar_ticket(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    let mut tx = st.pool.begin().await?;
    // Las placas apartadas para este ticket vuelven a estar disponibles.
    sqlx::query("UPDATE placas SET estado = 'disponible', reservada_ticket_id = NULL, reservada_acomodo_id = NULL WHERE reservada_ticket_id = $1 AND estado = 'reservada'")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // Y los espacios apartados en placas y pedacería para sus acomodos se liberan.
    let liberadas: Vec<i32> = sqlx::query_scalar(
        "UPDATE placas SET zonas_apartadas = COALESCE((SELECT jsonb_agg(z) FROM jsonb_array_elements(zonas_apartadas) z
                WHERE (z->>'ticket_id')::int IS DISTINCT FROM $1), '[]'::jsonb), actualizado_en = now()
         WHERE zonas_apartadas @> jsonb_build_array(jsonb_build_object('ticket_id', $1)) RETURNING id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let r = sqlx::query("DELETE FROM tickets WHERE id = $1").bind(id).execute(&mut *tx).await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::no_encontrado("Ticket no encontrado"));
    }
    tx.commit().await?;
    for placa in liberadas {
        let _ = crate::acomodo::actualizar_placa(&st, placa).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

// POST /api/tickets/:id/correcciones  { motivo | nota, costo_extra }
pub async fn agregar_correccion(State(st): State<Estado>, Path(id): Path<i32>, Json(c): Json<Value>) -> Resultado<Json<Value>> {
    let nota = como_texto(c.get("motivo").or(c.get("nota"))).unwrap_or_default();
    if nota.is_empty() {
        return Err(ApiError::solicitud("Escribe el motivo de la corrección"));
    }
    let extra = como_f64(c.get("costo_extra")).unwrap_or(0.0).max(0.0);
    let mut tx = st.pool.begin().await?;
    sqlx::query("INSERT INTO correcciones_ticket (ticket_id, nota, costo_extra) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(&nota)
        .bind(extra)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE tickets SET estado_produccion = 'correccion'::estado_produccion, total = total + $2,
            notas = concat_ws(E'\\n', NULLIF(notas, ''), '[Corrección] ' || $3), actualizado_en = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(extra)
    .bind(&nota)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    placas::recalcular_reservas_ticket(&st.pool, id).await?;
    Ok(Json(obtener_ticket(&st, id).await?))
}

pub async fn buscar_por_folio(st: &Estado, folio: &str) -> Resultado<Option<i32>> {
    let limpio = folio.trim().to_uppercase();
    let numero: Option<i32> = limpio.trim_start_matches("T-").trim_start_matches('T').parse().ok();
    Ok(sqlx::query_scalar("SELECT id FROM tickets WHERE upper(folio) = $1 OR ($2::int IS NOT NULL AND id = $2) ORDER BY (upper(folio) = $1) DESC LIMIT 1")
        .bind(&limpio)
        .bind(numero)
        .fetch_optional(&st.pool)
        .await?)
}

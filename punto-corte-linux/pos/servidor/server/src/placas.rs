//! Placas y retazos físicos, reservas de material por ticket y faltantes que van a Compras.
//!
//! Geometría en mm con origen en la esquina superior izquierda marcada como "origen".
//! `contorno` y las zonas son listas de anillos [[x, y], ...] (regla par-impar).

use crate::comun::{como_f64, como_i64, notificar, ApiError, Estado, Resultado};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Row, Transaction};

pub type Anillos = Vec<Vec<[f64; 2]>>;

/// Materiales en cm² (placas). El resto (L, cm, piezas, kg…) se lleva como existencia en su unidad.
pub fn es_unidad_area(unidad: &str) -> bool {
    matches!(unidad.trim().to_lowercase().as_str(), "" | "cm2" | "cm²" | "placa")
}

pub fn rectangulo(ancho: f64, alto: f64) -> Anillos {
    vec![vec![[0.0, 0.0], [ancho, 0.0], [ancho, alto], [0.0, alto]]]
}

pub fn area_util(contorno: &Anillos, cortadas: &Anillos) -> f64 {
    if cortadas.is_empty() {
        geometria::area_poligonos(contorno)
    } else {
        geometria::area_poligonos(&geometria::restar_poligonos(contorno, cortadas))
    }
}

pub fn anillos_de(v: &Value) -> Anillos {
    serde_json::from_value(v.clone()).unwrap_or_default()
}

async fn dimensiones_material(tx: &mut Transaction<'_, Postgres>, material_id: i32) -> Resultado<(f64, f64)> {
    let r = sqlx::query("SELECT COALESCE(ancho_cm, 0)::float8 AS a, COALESCE(alto_cm, 0)::float8 AS h FROM materiales WHERE id = $1")
        .bind(material_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| ApiError::no_encontrado(format!("Material #{material_id} no existe")))?;
    Ok((r.get::<f64, _>("a") * 10.0, r.get::<f64, _>("h") * 10.0))
}

pub async fn crear_placa(
    tx: &mut Transaction<'_, Postgres>,
    material_id: i32,
    tipo: &str,
    ancho_mm: f64,
    alto_mm: f64,
    contorno: &Anillos,
    zonas_grabadas: &Anillos,
    origen: &str,
    extra: Value,
) -> Resultado<i32> {
    let area = area_util(contorno, &Vec::new());
    let id: i32 = sqlx::query_scalar(
        "INSERT INTO placas (material_id, tipo, ancho_mm, alto_mm, contorno, zonas_grabadas, area_util_mm2, origen,
                             compra_id, placa_padre_id, ticket_origen_id, notas)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8,
                 ($9->>'compra_id')::int, ($9->>'placa_padre_id')::int, ($9->>'ticket_origen_id')::int, $9->>'notas')
         RETURNING id",
    )
    .bind(material_id)
    .bind(tipo)
    .bind(ancho_mm)
    .bind(alto_mm)
    .bind(json!(contorno))
    .bind(json!(zonas_grabadas))
    .bind(area)
    .bind(origen)
    .bind(extra)
    .fetch_one(&mut **tx)
    .await?;
    Ok(id)
}

pub async fn sincronizar_stock_material(tx: &mut Transaction<'_, Postgres>, material_id: i32) -> Resultado<()> {
    sqlx::query(
        "UPDATE materiales SET stock_actual = (
            SELECT COUNT(*) FROM placas WHERE material_id = $1 AND tipo = 'placa' AND estado IN ('disponible', 'reservada'))
         WHERE id = $1",
    )
    .bind(material_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Deja `objetivo` placas enteras físicas: agrega nuevas o da de baja las disponibles más recientes.
pub async fn ajustar_placas_enteras(tx: &mut Transaction<'_, Postgres>, material_id: i32, objetivo: i64) -> Resultado<()> {
    let actuales: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM placas WHERE material_id = $1 AND tipo = 'placa' AND estado IN ('disponible', 'reservada')",
    )
    .bind(material_id)
    .fetch_one(&mut **tx)
    .await?;
    if objetivo > actuales {
        let (a, h) = dimensiones_material(tx, material_id).await?;
        for _ in 0..(objetivo - actuales) {
            crear_placa(tx, material_id, "placa", a, h, &rectangulo(a, h), &Vec::new(), "ajuste", json!({})).await?;
        }
    } else if objetivo < actuales {
        sqlx::query(
            "UPDATE placas SET estado = 'baja', actualizado_en = now() WHERE id IN (
                SELECT id FROM placas WHERE material_id = $1 AND tipo = 'placa' AND estado = 'disponible'
                ORDER BY (zonas_cortadas = '[]'::jsonb) DESC, id DESC LIMIT $2)",
        )
        .bind(material_id)
        .bind(actuales - objetivo)
        .execute(&mut **tx)
        .await?;
    }
    sincronizar_stock_material(tx, material_id).await
}

/// Materiales que traían `stock_actual` de antes pero no tienen placas registradas: se crean.
pub async fn migrar_stock_antiguo(pool: &PgPool) -> Resultado<()> {
    let pendientes = sqlx::query(
        "SELECT m.id, COALESCE(m.stock_actual, 0) AS stock FROM materiales m
         WHERE COALESCE(m.stock_actual, 0) > 0 AND es_unidad_area(m.unidad) AND NOT EXISTS (SELECT 1 FROM placas p WHERE p.material_id = m.id)",
    )
    .fetch_all(pool)
    .await?;
    for r in pendientes {
        let mut tx = pool.begin().await?;
        ajustar_placas_enteras(&mut tx, r.get("id"), r.get::<i32, _>("stock") as i64).await?;
        tx.commit().await?;
    }
    Ok(())
}

// ---------------------------------------------------------------- reservas

const ESTADOS_ACTIVOS: &[&str] = &["por_disenar", "por_cortar", "en_corte", "correccion", "listo"];

/// Área (mm²) que el ticket necesita de cada material, según sus filas de materiales de la v2.
/// Cómo se mide un material: si es placa (cm²) y el tamaño de su presentación
/// (mm² de una placa, o litros/cm/piezas de un envase).
#[derive(Clone, Copy)]
pub struct Medida {
    pub es_area: bool,
    pub presentacion: f64,
}

/// Cantidad que usa cada material del ticket: mm² en placas; unidades propias en lo demás.
fn uso_por_material(datos: &Value, medida: &dyn Fn(i32) -> Medida) -> Vec<(i32, f64)> {
    let mut res: Vec<(i32, f64)> = Vec::new();
    for fila in datos.get("materiales").and_then(|m| m.as_array()).cloned().unwrap_or_default() {
        let origen = fila.get("origen").and_then(|o| o.as_str()).unwrap_or("Materiales");
        if origen == "Inventario" {
            continue;
        }
        let Some(mid) = como_i64(fila.get("material_id")).map(|i| i as i32) else { continue };
        let m = medida(mid);
        let cant = como_f64(fila.get("cantidad")).unwrap_or(1.0).max(0.0);
        let piezas = como_f64(fila.get("unidades_piezas")).unwrap_or(1.0).max(1.0);
        let uso = fila.get("material_uso").and_then(|u| u.as_str()).unwrap_or("Nuevo");
        let modo = fila.get("modo_cobro").and_then(|u| u.as_str()).unwrap_or("unidad");
        let ancho = como_f64(fila.get("ancho_cm")).unwrap_or(0.0);
        let alto = como_f64(fila.get("alto_cm")).unwrap_or(0.0);
        let segun_svg = fila.get("segun_svg").and_then(|v| v.as_bool()).unwrap_or(false);
        let cantidad = if uso == "Extra" {
            0.0
        } else if m.es_area && segun_svg {
            // Medida tomada del SVG acomodado (cm² → mm²).
            como_f64(fila.get("uso_total")).unwrap_or(0.0) * 100.0
        } else if m.es_area {
            if ancho > 0.0 && alto > 0.0 {
                ancho * alto * 100.0 * cant * piezas
            } else if modo == "paquete" {
                m.presentacion * cant
            } else {
                0.0
            }
        } else if let Some(u) = como_f64(fila.get("uso_total")) {
            u.max(0.0)
        } else if modo == "paquete" {
            m.presentacion * cant
        } else {
            cant * piezas
        };
        if cantidad > 0.0 {
            match res.iter_mut().find(|(x, _)| *x == mid) {
                Some(e) => e.1 += cantidad,
                None => res.push((mid, cantidad)),
            }
        }
    }
    res
}

pub async fn medidas_materiales(ejecutor: impl sqlx::PgExecutor<'_>) -> Resultado<Vec<(i32, Medida)>> {
    Ok(sqlx::query(
        "SELECT id, es_unidad_area(unidad) AS es_area,
                CASE WHEN es_unidad_area(unidad) THEN (COALESCE(ancho_cm,0) * COALESCE(alto_cm,0) * 100)
                     ELSE COALESCE(NULLIF(contenido, 0), 1) END::float8 AS presentacion
         FROM materiales",
    )
    .fetch_all(ejecutor)
    .await?
    .iter()
    .map(|r| (r.get("id"), Medida { es_area: r.get("es_area"), presentacion: r.get("presentacion") }))
    .collect())
}

/// Recalcula las reservas del ticket. Un ticket reserva material cuando ya es pedido:
/// tiene anticipo o pago, o pasó a Diseño/Corte/Corrección. Si no alcanza, crea la compra urgente.
pub async fn recalcular_reservas_ticket(pool: &PgPool, ticket_id: i32) -> Resultado<()> {
    let t = sqlx::query(
        "SELECT folio, estado_produccion::text AS estado, COALESCE(anticipo_acordado, 0)::float8 AS anticipo,
                COALESCE(monto_pagado, 0)::float8 AS pagado, COALESCE(datos_v2, '{}'::jsonb) AS datos
         FROM tickets WHERE id = $1",
    )
    .bind(ticket_id)
    .fetch_optional(pool)
    .await?;
    let Some(t) = t else { return Ok(()) };
    let estado: String = t.get("estado");
    let folio: String = t.get("folio");
    let datos: Value = t.get("datos");
    let es_pedido = t.get::<f64, _>("anticipo") > 0.0 || t.get::<f64, _>("pagado") > 0.0 || ESTADOS_ACTIVOS.contains(&estado.as_str());

    let mut tx = pool.begin().await?;
    if estado == "entregado" {
        // Materiales por unidad (L, cm, piezas…): lo apartado se descuenta de la existencia al entregar.
        sqlx::query(
            "UPDATE materiales m SET existencia = GREATEST(0, m.existencia - r.area_mm2)
             FROM reservas_material r
             WHERE r.ticket_id = $1 AND r.estado = 'reservada' AND r.material_id = m.id AND NOT es_unidad_area(m.unidad)",
        )
        .bind(ticket_id)
        .execute(&mut *tx)
        .await?;
        // Lo que no pasó por el cierre de corte se da por consumido al entregar.
        sqlx::query("UPDATE reservas_material SET estado = 'consumida', actualizado_en = now() WHERE ticket_id = $1 AND estado = 'reservada'")
            .bind(ticket_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(());
    }

    let medidas = medidas_materiales(&mut *tx).await?;
    let medida = |mid: i32| medidas.iter().find(|(m, _)| *m == mid).map(|(_, x)| *x).unwrap_or(Medida { es_area: true, presentacion: 0.0 });
    let area_placa = |mid: i32| medida(mid).presentacion;
    // Si todavía no es pedido, igual se aparta lo que se compró (o se va a comprar) para este ticket.
    let comprados_para_ticket: Vec<i32> = sqlx::query_scalar("SELECT DISTINCT material_id FROM compras_faltantes WHERE ticket_id = $1 AND material_id IS NOT NULL")
        .bind(ticket_id)
        .fetch_all(&mut *tx)
        .await?;
    // Si el material ya tiene su SVG apartado en una placa (o ya se cortó), no se aparta otra vez por área.
    let con_svg: Vec<i32> = sqlx::query_scalar("SELECT DISTINCT material_id FROM acomodos WHERE ticket_id = $1 AND estado IN ('confirmado', 'cortado')")
        .bind(ticket_id)
        .fetch_all(&mut *tx)
        .await?;
    let necesarios: Vec<(i32, f64)> = if es_pedido {
        uso_por_material(&datos, &medida)
    } else {
        uso_por_material(&datos, &medida).into_iter().filter(|(m, _)| comprados_para_ticket.contains(m)).collect()
    };
    let necesarios: Vec<(i32, f64)> = necesarios.into_iter().filter(|(m, _)| !con_svg.contains(m)).collect();

    // Libera lo que ya no se necesita.
    let ids: Vec<i32> = necesarios.iter().map(|(m, _)| *m).collect();
    sqlx::query(
        "UPDATE reservas_material SET estado = 'liberada', actualizado_en = now()
         WHERE ticket_id = $1 AND estado = 'reservada' AND NOT (material_id = ANY($2))",
    )
    .bind(ticket_id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;

    for (mid, area) in &necesarios {
        sqlx::query(
            "INSERT INTO reservas_material (ticket_id, material_id, area_mm2) VALUES ($1, $2, $3)
             ON CONFLICT (ticket_id, material_id) WHERE estado = 'reservada'
             DO UPDATE SET area_mm2 = EXCLUDED.area_mm2, actualizado_en = now()",
        )
        .bind(ticket_id)
        .bind(mid)
        .bind(area)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    for (mid, area) in necesarios {
        verificar_faltante(pool, ticket_id, &folio, mid, area, area_placa(mid)).await?;
    }
    Ok(())
}

/// Si el material disponible no alcanza, deja una compra urgente (una por ticket y material).
async fn verificar_faltante(pool: &PgPool, ticket_id: i32, folio: &str, material_id: i32, area_ticket: f64, area_placa: f64) -> Resultado<()> {
    let r = sqlx::query(
        "SELECT (area_fisica_mm2 - area_reservada_mm2)::float8 AS disponible, m.nombre, m.proveedor, m.lugar, m.link,
                m.ancho_cm::float8 AS ancho, m.alto_cm::float8 AS alto, m.costo_placa::float8 AS costo,
                m.precio_es_estimado, es_unidad_area(m.unidad) AS es_area, COALESCE(m.unidad, 'cm2') AS unidad, m.contenido::float8 AS contenido
         FROM vista_stock_materiales v JOIN materiales m ON m.id = v.material_id WHERE v.material_id = $1",
    )
    .bind(material_id)
    .fetch_optional(pool)
    .await?;
    let Some(r) = r else { return Ok(()) };
    let disponible: f64 = r.get("disponible");
    let mut pendiente_existente = sqlx::query_scalar::<_, i32>(
        "SELECT id FROM compras_faltantes WHERE ticket_id = $1 AND material_id = $2 AND estado = 'pendiente' LIMIT 1",
    )
    .bind(ticket_id)
    .bind(material_id)
    .fetch_optional(pool)
    .await?;
    if pendiente_existente.is_none() {
        // Material nuevo pedido con «✨ Otro» antes de guardar el ticket: esa compra se liga a este ticket.
        pendiente_existente = sqlx::query_scalar::<_, i32>(
            "UPDATE compras_faltantes SET ticket_id = $1, prioridad = 'urgente', actualizado_en = now()
             WHERE id = (SELECT id FROM compras_faltantes WHERE material_id = $2 AND ticket_id IS NULL AND estado = 'pendiente'
                         AND motivo_compra = 'nuevo' ORDER BY id LIMIT 1)
             RETURNING id",
        )
        .bind(ticket_id)
        .bind(material_id)
        .fetch_optional(pool)
        .await?;
    }

    if disponible >= 0.0 {
        return Ok(());
    }
    let faltante = (-disponible).min(area_ticket);
    let placas = if area_placa > 0.0 { (faltante / area_placa).ceil().max(1.0) } else { 1.0 };
    let nombre: String = r.get("nombre");
    let costo: f64 = r.try_get::<Option<f64>, _>("costo").ok().flatten().unwrap_or(0.0);
    match pendiente_existente {
        Some(id) => {
            sqlx::query("UPDATE compras_faltantes SET cantidad_a_comprar = $2, costo_estimado = $3, actualizado_en = now() WHERE id = $1")
                .bind(id)
                .bind(placas)
                .bind(placas * costo)
                .execute(pool)
                .await?;
        }
        None => {
            let es_area: bool = r.get("es_area");
            let unidad_compra = if es_area { "placa".to_string() } else { r.get::<String, _>("unidad") };
            sqlx::query(
                "INSERT INTO compras_faltantes (nombre, cantidad_a_comprar, estado, ticket_id, material_id, proveedor, lugar, link,
                    ancho_cm, alto_cm, unidad, precio_unitario, costo_estimado, prioridad, motivo_compra, precio_es_estimado, contenido)
                 VALUES ($1, $2, 'pendiente', $3, $4, $5, $6, $7, $8, $9, $12, $10, $11, 'urgente', 'pedido', $13, $14)",
            )
            .bind(&nombre)
            .bind(placas)
            .bind(ticket_id)
            .bind(material_id)
            .bind(r.get::<Option<String>, _>("proveedor"))
            .bind(r.get::<Option<String>, _>("lugar"))
            .bind(r.get::<Option<String>, _>("link"))
            .bind(r.get::<Option<f64>, _>("ancho"))
            .bind(r.get::<Option<f64>, _>("alto"))
            .bind(costo)
            .bind(placas * costo)
            .bind(&unidad_compra)
            .bind(r.get::<bool, _>("precio_es_estimado"))
            .bind(r.get::<Option<f64>, _>("contenido"))
            .execute(pool)
            .await?;
            notificar(
                pool,
                "compra_urgente",
                &format!("Falta {nombre} para {folio}"),
                &format!("No alcanza el material disponible. Se agregó a Compras: {placas} {} como 🚨 urgente.", if es_area { "placa(s)" } else { "presentación(es)" }),
                Some(ticket_id),
            )
            .await;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- rutas

#[derive(Deserialize)]
pub struct FiltroPlacas {
    pub material_id: Option<i32>,
    #[serde(default)]
    pub todas: bool,
}

pub async fn listar_placas(State(st): State<Estado>, Query(f): Query<FiltroPlacas>) -> Resultado<Json<Vec<Value>>> {
    let filas = sqlx::query(
        "SELECT to_jsonb(p) || jsonb_build_object('material', m.nombre, 'ticket_reserva', t.folio, 'etiqueta', etiqueta_placa(p.id)) AS fila
         FROM placas p JOIN materiales m ON m.id = p.material_id LEFT JOIN tickets t ON t.id = p.reservada_ticket_id
         WHERE ($1::int IS NULL OR p.material_id = $1) AND ($2 OR p.estado IN ('disponible', 'reservada'))
         ORDER BY m.nombre, p.tipo, p.area_util_mm2",
    )
    .bind(f.material_id)
    .bind(f.todas)
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(filas.iter().map(|r| r.get("fila")).collect()))
}

/// Registrar a mano un retazo o una placa con otra medida (por ejemplo, pedacería vieja).
pub async fn crear_placa_manual(State(st): State<Estado>, Json(c): Json<Value>) -> Resultado<(StatusCode, Json<Value>)> {
    let material_id = como_i64(c.get("material_id")).ok_or_else(|| ApiError::solicitud("Falta material_id"))? as i32;
    let ancho = como_f64(c.get("ancho_mm")).or_else(|| como_f64(c.get("ancho_cm")).map(|v| v * 10.0)).unwrap_or(0.0);
    let alto = como_f64(c.get("alto_mm")).or_else(|| como_f64(c.get("alto_cm")).map(|v| v * 10.0)).unwrap_or(0.0);
    if ancho <= 0.0 || alto <= 0.0 {
        return Err(ApiError::solicitud("Indica ancho y alto"));
    }
    let tipo = if c.get("tipo").and_then(|t| t.as_str()) == Some("placa") { "placa" } else { "retazo" };
    let contorno = c.get("contorno").map(anillos_de).filter(|a| !a.is_empty()).unwrap_or_else(|| rectangulo(ancho, alto));
    let mut tx = st.pool.begin().await?;
    let id = crear_placa(&mut tx, material_id, tipo, ancho, alto, &contorno, &Vec::new(), "ajuste", json!({ "notas": c.get("notas") })).await?;
    sincronizar_stock_material(&mut tx, material_id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn cambiar_estado_placa(State(st): State<Estado>, Path(id): Path<i32>, Json(c): Json<Value>) -> Resultado<StatusCode> {
    let estado = c.get("estado").and_then(|e| e.as_str()).unwrap_or("");
    if !["disponible", "merma", "baja"].contains(&estado) {
        return Err(ApiError::solicitud("Estado inválido: usa disponible, merma o baja"));
    }
    let mut tx = st.pool.begin().await?;
    let material_id: i32 = sqlx::query_scalar(
        "UPDATE placas SET estado = $2, reservada_ticket_id = NULL, reservada_acomodo_id = NULL, actualizado_en = now()
         WHERE id = $1 RETURNING material_id",
    )
    .bind(id)
    .bind(estado)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::no_encontrado("Placa no encontrada"))?;
    sincronizar_stock_material(&mut tx, material_id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- revisión de pedacería sin usar

/// GET /api/placas/sin-uso — pedacería (y placas ya cortadas) disponibles que llevan más de
/// «pedaceria_dias_sin_uso» días sin usarse ni revisarse. Para decidir qué se conserva, qué pasa a
/// merma y qué se desecha. Dice si por su medida ya entra en la merma del material.
pub async fn pedaceria_sin_uso(State(st): State<Estado>) -> Resultado<Json<Value>> {
    let dias: i64 = crate::comun::config_valor(&st.pool, "pedaceria_dias_sin_uso", "90").await.trim().parse().unwrap_or(90);
    if dias <= 0 {
        return Ok(Json(json!({ "dias": 0, "lista": [] })));
    }
    let filas = sqlx::query(
        "WITH base AS (
            SELECT p.*, m.nombre AS material, m.costo_placa, m.ancho_cm, m.alto_cm, m.tamano_merma_mm, m.merma_area_cm2,
                   GREATEST(p.creado_en, COALESCE(p.revisada_en, p.creado_en),
                            COALESCE((SELECT max(a.creado_en) FROM acomodos a
                                      WHERE a.placa_elegida_id = p.id OR p.id = ANY(a.placas_ids)), p.creado_en)) AS ultimo
            FROM placas p JOIN materiales m ON m.id = p.material_id
            WHERE p.estado = 'disponible'
              AND (p.tipo = 'retazo' OR jsonb_array_length(COALESCE(p.zonas_cortadas, '[]'::jsonb)) > 0)
         )
         SELECT jsonb_build_object(
            'id', id, 'etiqueta', etiqueta_placa(id), 'tipo', tipo, 'material_id', material_id, 'material', material,
            'ancho_mm', ancho_mm, 'alto_mm', alto_mm, 'area_cm2', round((area_util_mm2 / 100)::numeric, 1),
            'ultimo_uso', to_char(ultimo, 'YYYY-MM-DD'),
            'dias', floor(extract(epoch FROM now() - ultimo) / 86400)::int,
            'valor', CASE WHEN COALESCE(ancho_cm, 0) * COALESCE(alto_cm, 0) > 0
                          THEN round((costo_placa * (area_util_mm2 / 100) / (ancho_cm * alto_cm))::numeric, 2) END,
            'chica_para_material', (COALESCE(merma_area_cm2, 0) > 0 AND area_util_mm2 / 100 < merma_area_cm2)
                                OR (COALESCE(tamano_merma_mm, 0) > 0 AND LEAST(ancho_mm, alto_mm) < tamano_merma_mm)
         ) AS fila
         FROM base
         WHERE ultimo < now() - make_interval(days => $1::int)
         ORDER BY material, area_util_mm2",
    )
    .bind(dias as i32)
    .fetch_all(&st.pool)
    .await?;
    let lista: Vec<Value> = filas.iter().map(|r| r.get::<Value, _>("fila")).collect();
    Ok(Json(json!({ "dias": dias, "lista": lista })))
}

/// POST /api/placas/:id/conservar — se revisó y se queda: vuelve a contar los días desde hoy.
pub async fn conservar_placa(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    let n = sqlx::query("UPDATE placas SET revisada_en = now() WHERE id = $1").bind(id).execute(&st.pool).await?.rows_affected();
    if n == 0 {
        return Err(ApiError::no_encontrado("Placa no encontrada"));
    }
    Ok(StatusCode::NO_CONTENT)
}

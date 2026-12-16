//! Compras / faltantes, gastos y notificaciones.

use crate::comun::{como_f64, como_i64, como_texto, exigir_rol, notificar, ApiError, Estado, Resultado};
use crate::entidad::{campo, Entidad, Tipo::*};
use crate::placas;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use sqlx::Row;

// ---------------------------------------------------------------- compras

pub static COMPRAS: Entidad = Entidad {
    tabla: "compras_faltantes",
    campos: &[
        campo(&["articulo", "nombre"], "nombre", Texto),
        campo(&["proveedor"], "proveedor", Texto),
        campo(&["telefono"], "telefono", Texto),
        campo(&["ancho_cm", "ancho"], "ancho_cm", Numero),
        campo(&["alto_cm", "alto"], "alto_cm", Numero),
        campo(&["cantidad"], "cantidad_a_comprar", Numero),
        campo(&["unidad"], "unidad", Texto),
        campo(&["es_paquete"], "es_paquete", Bool),
        campo(&["precio_unitario"], "precio_unitario", Numero),
        campo(&["costo_estimado", "costo"], "costo_estimado", Numero),
        campo(&["prioridad"], "prioridad", Texto),
        campo(&["estado"], "estado", Texto),
        campo(&["lugar"], "lugar", Texto),
        campo(&["link"], "link", Texto),
        campo(&["ticket_id"], "ticket_id", Entero),
        campo(&["material_id"], "material_id", Entero),
        campo(&["producto_id"], "producto_id", Entero),
        campo(&["motivo_compra"], "motivo_compra", Texto),
        campo(&["precio_es_estimado"], "precio_es_estimado", Bool),
        campo(&["contenido"], "contenido", Numero),
    ],
    filtro_listado: "",
    orden: "(t.estado = 'pendiente') DESC, (t.ticket_id IS NOT NULL OR t.prioridad = 'urgente') DESC, t.id DESC",
};

fn normalizar_estado(cuerpo: &Value) -> Value {
    let mut c = cuerpo.clone();
    if let Some(o) = c.as_object_mut() {
        if let Some(e) = o.get("estado").and_then(|e| e.as_str()) {
            let e = match e {
                "listo" | "entregado" | "comprado" => "comprado",
                "cancelado" => "cancelado",
                _ => "pendiente",
            };
            o.insert("estado".into(), json!(e));
        }
        // Mantiene la compatibilidad con la columna vieja codigo_barras si existe y es obligatoria.
        o.remove("ticket_folio");
    }
    c
}

async fn con_folio(st: &Estado, mut compra: Value) -> Resultado<Value> {
    if let Some(tid) = como_i64(compra.get("ticket_id")) {
        let folio: Option<String> = sqlx::query_scalar("SELECT folio FROM tickets WHERE id = $1").bind(tid as i32).fetch_optional(&st.pool).await?;
        if let Some(o) = compra.as_object_mut() {
            o.insert("ticket_folio".into(), json!(folio.unwrap_or_default()));
        }
    }
    Ok(compra)
}

/// Al marcar una compra como comprada, lo comprado entra al stock una sola vez:
/// material → placas enteras; producto → piezas de inventario.
async fn aplicar_a_stock(st: &Estado, id: i32) -> Resultado<()> {
    let r = sqlx::query(
        "SELECT estado, aplicada_a_stock, material_id, producto_id, COALESCE(cantidad_a_comprar, 1)::float8 AS cantidad,
                nombre, ticket_id, ancho_cm::float8 AS ancho, alto_cm::float8 AS alto
         FROM compras_faltantes WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&st.pool)
    .await?;
    if r.get::<String, _>("estado") != "comprado" || r.get::<bool, _>("aplicada_a_stock") {
        return Ok(());
    }
    let cantidad = r.get::<f64, _>("cantidad").ceil().max(1.0) as i64;
    let nombre: String = r.get("nombre");
    let mut material_id: Option<i32> = r.get("material_id");
    let producto_id: Option<i32> = r.get("producto_id");
    if material_id.is_none() && producto_id.is_none() {
        // Compras escritas a mano: se busca el material por su nombre.
        material_id = sqlx::query_scalar("SELECT id FROM materiales WHERE lower(nombre) = lower($1) AND COALESCE(activo, TRUE) LIMIT 1")
            .bind(nombre.trim())
            .fetch_optional(&st.pool)
            .await?;
    }

    let mut tx = st.pool.begin().await?;
    let es_area = match material_id {
        Some(mid) => sqlx::query_scalar::<_, bool>("SELECT es_unidad_area(unidad) FROM materiales WHERE id = $1").bind(mid).fetch_one(&mut *tx).await?,
        None => true,
    };
    if let (Some(mid), false) = (material_id, es_area) {
        // Litros, cm, piezas…: suma cantidad × contenido de cada presentación a la existencia.
        sqlx::query(
            "UPDATE materiales m SET existencia = m.existencia + $2 * COALESCE(NULLIF(c.contenido, 0), NULLIF(m.contenido, 0), 1)
             FROM compras_faltantes c WHERE m.id = $1 AND c.id = $3",
        )
        .bind(mid)
        .bind(r.get::<f64, _>("cantidad"))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    } else if let Some(mid) = material_id {
        let dims = sqlx::query("SELECT (COALESCE(ancho_cm,0)*10)::float8 AS a, (COALESCE(alto_cm,0)*10)::float8 AS h FROM materiales WHERE id = $1")
            .bind(mid)
            .fetch_one(&mut *tx)
            .await?;
        let mut a: f64 = dims.get("a");
        let mut h: f64 = dims.get("h");
        if a <= 0.0 || h <= 0.0 {
            a = r.get::<Option<f64>, _>("ancho").unwrap_or(0.0) * 10.0;
            h = r.get::<Option<f64>, _>("alto").unwrap_or(0.0) * 10.0;
        }
        for _ in 0..cantidad {
            placas::crear_placa(&mut tx, mid, "placa", a, h, &placas::rectangulo(a, h), &Vec::new(), "compra", json!({ "compra_id": id })).await?;
        }
        placas::sincronizar_stock_material(&mut tx, mid).await?;
    } else if let Some(pid) = producto_id {
        sqlx::query("UPDATE productos SET stock_actual = stock_actual + $2 WHERE id = $1")
            .bind(pid)
            .bind(cantidad as i32)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(mid) = material_id {
        // Ya se compró: aparece en Materiales.
        sqlx::query("UPDATE materiales SET en_catalogo = TRUE WHERE id = $1").bind(mid).execute(&mut *tx).await?;
    }
    sqlx::query("UPDATE compras_faltantes SET aplicada_a_stock = TRUE, material_id = COALESCE(material_id, $2), actualizado_en = now() WHERE id = $1")
        .bind(id)
        .bind(material_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    // Lo comprado para un ticket queda apartado para ese ticket.
    if let Some(tid) = r.get::<Option<i32>, _>("ticket_id") {
        placas::recalcular_reservas_ticket(&st.pool, tid).await?;
    }
    if material_id.is_some() || producto_id.is_some() {
        notificar(&st.pool, "compra_realizada", &format!("Llegó: {nombre}"), &format!("Se sumaron {cantidad} al stock."), r.get("ticket_id")).await;
    }
    Ok(())
}

/// Regresar una compra de "comprada" a "pendiente": se quita del stock lo que había sumado,
/// siempre que esas placas no se hayan usado todavía.
async fn deshacer_stock(st: &Estado, id: i32) -> Resultado<()> {
    let r = sqlx::query(
        "SELECT aplicada_a_stock, material_id, producto_id, COALESCE(cantidad_a_comprar, 1)::float8 AS cantidad
         FROM compras_faltantes WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&st.pool)
    .await?;
    if !r.get::<bool, _>("aplicada_a_stock") {
        return Ok(());
    }
    let material_id: Option<i32> = r.get("material_id");
    let producto_id: Option<i32> = r.get("producto_id");
    let mut tx = st.pool.begin().await?;
    if let Some(mid) = material_id {
        let es_area: bool = sqlx::query_scalar("SELECT es_unidad_area(unidad) FROM materiales WHERE id = $1").bind(mid).fetch_one(&mut *tx).await?;
        if es_area {
            let usadas: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM placas WHERE material_id = $1 AND compra_id = $2 AND estado <> 'disponible'",
            )
            .bind(mid)
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .unwrap_or(0);
            if usadas > 0 {
                return Err(ApiError::solicitud("No se puede regresar a pendiente: las placas de esta compra ya se apartaron o se usaron."));
            }
            sqlx::query("UPDATE placas SET estado = 'baja', actualizado_en = now() WHERE material_id = $1 AND compra_id = $2 AND estado = 'disponible'")
                .bind(mid)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            placas::sincronizar_stock_material(&mut tx, mid).await?;
        } else {
            sqlx::query(
                "UPDATE materiales m SET existencia = GREATEST(0, m.existencia - $2 * COALESCE(NULLIF(c.contenido, 0), NULLIF(m.contenido, 0), 1))
                 FROM compras_faltantes c WHERE m.id = $1 AND c.id = $3",
            )
            .bind(mid)
            .bind(r.get::<f64, _>("cantidad"))
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
    } else if let Some(pid) = producto_id {
        sqlx::query("UPDATE productos SET stock_actual = GREATEST(0, stock_actual - $2) WHERE id = $1")
            .bind(pid)
            .bind(r.get::<f64, _>("cantidad").ceil() as i32)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE compras_faltantes SET aplicada_a_stock = FALSE, actualizado_en = now() WHERE id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Para marcar una compra como comprada hacen falta el proveedor y el precio real.
fn validar_comprada(c: &Value) -> Resultado<()> {
    if c.get("estado").and_then(|e| e.as_str()) != Some("comprado") {
        return Ok(());
    }
    let mut falta = Vec::new();
    if como_texto(c.get("proveedor")).unwrap_or_default().is_empty() {
        falta.push("proveedor");
    }
    if como_texto(c.get("lugar")).unwrap_or_default().is_empty() && como_texto(c.get("link")).unwrap_or_default().is_empty() {
        falta.push("dónde se compra (lugar o link)");
    }
    if como_f64(c.get("precio_unitario")).unwrap_or(0.0) <= 0.0 || c.get("precio_es_estimado").and_then(|v| v.as_bool()).unwrap_or(false) {
        falta.push("precio real (no estimado)");
    }
    if falta.is_empty() {
        Ok(())
    } else {
        Err(ApiError::solicitud(format!("Para marcarla como comprada falta: {}. Entra a Editar y complétalo.", falta.join(", "))))
    }
}

/// Cuando la compra ya tiene precio real, ese precio y los datos del proveedor se copian a todas partes:
/// al material o producto (deja de ser estimado) y a la lista de precios de Proveedores.
/// Los tickets que usaron un precio estimado muestran la diferencia como costo extra.
async fn propagar_datos(st: &Estado, id: i32) -> Resultado<()> {
    let c = COMPRAS.obtener(&st.pool, id).await?;
    let precio = como_f64(c.get("precio_unitario")).unwrap_or(0.0);
    let estimado = c.get("precio_es_estimado").and_then(|v| v.as_bool()).unwrap_or(false);
    if precio <= 0.0 || estimado {
        return Ok(());
    }
    // Con precio real, el costo total de la compra es precio × cantidad.
    sqlx::query("UPDATE compras_faltantes SET costo_estimado = precio_unitario * COALESCE(cantidad_a_comprar, 1) WHERE id = $1")
        .bind(id)
        .execute(&st.pool)
        .await?;
    let texto = |k: &str| como_texto(c.get(k)).unwrap_or_default();
    let (proveedor, nombre) = (texto("proveedor"), texto("articulo"));
    let producto_id = como_i64(c.get("producto_id")).map(|v| v as i32);
    let mut material_id = como_i64(c.get("material_id")).map(|v| v as i32);
    if material_id.is_none() && producto_id.is_none() {
        // Compra escrita a mano con el nombre de un material del catálogo.
        material_id = sqlx::query_scalar("SELECT id FROM materiales WHERE lower(nombre) = lower($1) AND COALESCE(activo, TRUE) LIMIT 1")
            .bind(&nombre)
            .fetch_optional(&st.pool)
            .await?;
        if material_id.is_some() {
            sqlx::query("UPDATE compras_faltantes SET material_id = $2 WHERE id = $1").bind(id).bind(material_id).execute(&st.pool).await?;
        }
    }
    let contenido = como_f64(c.get("contenido")).filter(|v| *v > 0.0);
    if let Some(mid) = material_id {
        sqlx::query(
            "UPDATE materiales SET costo_placa = $2, precio_es_estimado = FALSE,
                proveedor = COALESCE(NULLIF($3, ''), proveedor), telefono = COALESCE(NULLIF($4, ''), telefono),
                lugar = COALESCE(NULLIF($5, ''), lugar), link = COALESCE(NULLIF($6, ''), link),
                contenido = COALESCE($7, contenido)
             WHERE id = $1",
        )
        .bind(mid)
        .bind(precio)
        .bind(&proveedor)
        .bind(texto("telefono"))
        .bind(texto("lugar"))
        .bind(texto("link"))
        .bind(contenido)
        .execute(&st.pool)
        .await?;
    }
    if let Some(pid) = producto_id {
        sqlx::query("UPDATE productos SET costo = $2, precio_es_estimado = FALSE WHERE id = $1").bind(pid).bind(precio).execute(&st.pool).await?;
    }
    if proveedor.is_empty() {
        return Ok(());
    }
    // Primero el mismo proveedor; si no, la fila «Pendiente» (sin proveedor) de este artículo, que se completa.
    let existente: Option<i32> = sqlx::query_scalar(
        "SELECT id FROM proveedores_costos WHERE COALESCE(activo, TRUE)
           AND (lower(proveedor) = lower($1) OR COALESCE(trim(proveedor), '') = '')
           AND (($2::int IS NOT NULL AND material_id = $2) OR ($3::int IS NOT NULL AND producto_id = $3) OR lower(articulo) = lower($4))
         ORDER BY (lower(proveedor) = lower($1)) DESC, id LIMIT 1",
    )
    .bind(&proveedor)
    .bind(material_id)
    .bind(producto_id)
    .bind(&nombre)
    .fetch_optional(&st.pool)
    .await?;
    let datos = json!({
        "proveedor": proveedor, "articulo": nombre, "telefono": texto("telefono"), "unidad": texto("unidad"),
        "ancho_cm": c.get("ancho_cm"), "alto_cm": c.get("alto_cm"), "contenido": contenido, "cantidad": 1,
        "precio_unitario": precio, "precio_total": precio, "lugar": texto("lugar"), "link": texto("link"),
        "material_id": material_id, "producto_id": producto_id,
    });
    match existente {
        Some(pid) => {
            let mut d = datos.clone();
            if let Some(o) = d.as_object_mut() {
                // No borra datos que ya tenía el proveedor si la compra los trae vacíos.
                o.retain(|_, v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true));
            }
            crate::catalogo::PROVEEDORES.actualizar(&st.pool, pid, &d, &[]).await?;
        }
        None => {
            crate::catalogo::PROVEEDORES.insertar(&st.pool, &datos, &[]).await?;
        }
    }
    Ok(())
}

/// Crea una compra (desde Compras, desde Proveedores o desde el ticket).
/// Compra de algo que no está en el catálogo: se liga a un material o producto con ese nombre,
/// o se crea el material (oculto en Materiales hasta que se compre) y su fila en Proveedores.
async fn asegurar_articulo(st: &Estado, c: &mut Value) -> Resultado<()> {
    if como_i64(c.get("material_id")).is_some() || como_i64(c.get("producto_id")).is_some() {
        return Ok(());
    }
    let texto = |k: &str| como_texto(c.get(k)).unwrap_or_default();
    let nombre = texto("articulo");
    if nombre.is_empty() {
        return Ok(());
    }
    let material: Option<i32> = sqlx::query_scalar("SELECT id FROM materiales WHERE lower(nombre) = lower($1) AND COALESCE(activo, TRUE) LIMIT 1")
        .bind(&nombre)
        .fetch_optional(&st.pool)
        .await?;
    let producto: Option<i32> = if material.is_none() {
        sqlx::query_scalar("SELECT id FROM productos WHERE lower(nombre) = lower($1) AND COALESCE(activo, TRUE) LIMIT 1")
            .bind(&nombre)
            .fetch_optional(&st.pool)
            .await?
    } else {
        None
    };
    let o = c.as_object_mut().unwrap();
    if let Some(m) = material {
        o.insert("material_id".into(), json!(m));
        return Ok(());
    }
    if let Some(p) = producto {
        o.insert("producto_id".into(), json!(p));
        return Ok(());
    }
    let unidad = match o.get("unidad").and_then(|u| u.as_str()).unwrap_or("").trim() {
        "" | "placa" | "cm²" => "cm2".to_string(),
        u => u.to_string(),
    };
    let precio = como_f64(o.get("precio_unitario")).unwrap_or(0.0);
    let estimado = o.get("precio_es_estimado").and_then(|v| v.as_bool()).unwrap_or(false) || precio <= 0.0;
    let comprado = o.get("estado").and_then(|e| e.as_str()) == Some("comprado");
    let get = |k: &str| o.get(k).cloned().unwrap_or(Value::Null);
    let material = json!({
        "nombre": nombre, "unidad": unidad, "contenido": get("contenido"), "ancho_cm": get("ancho_cm"), "alto_cm": get("alto_cm"),
        "costo_placa": precio, "precio_es_estimado": estimado, "proveedor": get("proveedor"), "telefono": get("telefono"),
        "lugar": get("lugar"), "link": get("link"), "en_catalogo": comprado, "stock_minimo": 0,
    });
    let codigo = Value::String(format!("MAT-{}", &uuid::Uuid::new_v4().simple().to_string()[..8].to_uppercase()));
    let mid = crate::catalogo::MATERIALES.insertar(&st.pool, &material, &[("codigo", codigo)]).await?;
    let fila_proveedor = json!({
        "proveedor": como_texto(o.get("proveedor")).unwrap_or_default(), "articulo": nombre, "telefono": get("telefono"), "unidad": unidad,
        "contenido": get("contenido"), "ancho_cm": get("ancho_cm"), "alto_cm": get("alto_cm"), "cantidad": 1,
        "precio_unitario": precio, "precio_total": precio, "lugar": get("lugar"), "link": get("link"), "material_id": mid,
    });
    crate::catalogo::PROVEEDORES.insertar(&st.pool, &fila_proveedor, &[]).await?;
    o.insert("material_id".into(), json!(mid));
    if estimado {
        o.insert("precio_es_estimado".into(), json!(true));
    }
    Ok(())
}

pub async fn registrar_compra(st: &Estado, cuerpo: &Value) -> Resultado<Value> {
    let mut c = normalizar_estado(cuerpo);
    validar_comprada(&c)?;
    asegurar_articulo(st, &mut c).await?;
    let mut fijos = Vec::new();
    if c.get("cantidad").is_none() {
        fijos.push(("cantidad_a_comprar", json!(1)));
    }
    if c.get("articulo").is_none() && c.get("nombre").is_none() {
        fijos.push(("nombre", json!("Sin nombre")));
    }
    let id = COMPRAS.insertar(&st.pool, &c, &fijos).await?;
    propagar_datos(st, id).await?;
    aplicar_a_stock(st, id).await?;
    if let Some(tid) = como_i64(c.get("ticket_id")) {
        placas::recalcular_reservas_ticket(&st.pool, tid as i32).await?;
    }
    let compra = COMPRAS.obtener(&st.pool, id).await?;
    con_folio(st, compra).await
}

pub async fn listar_compras(State(st): State<Estado>) -> Resultado<Json<Vec<Value>>> {
    let mut salida = Vec::new();
    for c in COMPRAS.listar(&st.pool).await? {
        salida.push(con_folio(&st, c).await?);
    }
    Ok(Json(salida))
}

pub async fn crear_compra(State(st): State<Estado>, Json(cuerpo): Json<Value>) -> Resultado<(StatusCode, Json<Value>)> {
    Ok((StatusCode::CREATED, Json(registrar_compra(&st, &cuerpo).await?)))
}

pub async fn actualizar_compra(State(st): State<Estado>, Path(id): Path<i32>, Json(cuerpo): Json<Value>) -> Resultado<Json<Value>> {
    let cuerpo = COMPRAS.preparar_sync(&st.pool, id, &cuerpo).await?;
    let nuevo = normalizar_estado(&cuerpo);
    // Se valida con el resultado completo (lo guardado + lo que llega).
    let mut combinado = COMPRAS.obtener(&st.pool, id).await?;
    if let (Some(o), Some(n)) = (combinado.as_object_mut(), nuevo.as_object()) {
        for (k, v) in n {
            o.insert(k.clone(), v.clone());
        }
    }
    validar_comprada(&combinado)?;
    if combinado.get("estado").and_then(|e| e.as_str()) != Some("comprado") {
        deshacer_stock(&st, id).await?;
    }
    COMPRAS.actualizar(&st.pool, id, &nuevo, &[]).await?;
    propagar_datos(&st, id).await?;
    aplicar_a_stock(&st, id).await?;
    let compra = COMPRAS.obtener(&st.pool, id).await?;
    Ok(Json(con_folio(&st, compra).await?))
}

pub async fn eliminar_compra(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    sqlx::query("DELETE FROM compras_faltantes WHERE id = $1").bind(id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- gastos

pub static GASTOS: Entidad = Entidad {
    tabla: "gastos_consumos",
    campos: &[
        campo(&["tipo", "tipo_gasto", "ambito"], "tipo_gasto", Texto),
        campo(&["concepto", "descripcion"], "concepto", Texto),
        campo(&["categoria"], "categoria", Texto),
        campo(&["monto", "total"], "monto", Numero),
        campo(&["fecha"], "fecha", Fecha),
        campo(&["estado"], "estado", Texto),
        campo(&["lugar"], "lugar", Texto),
        campo(&["link"], "link", Texto),
        campo(&["ticket_id"], "ticket_id", Entero),
    ],
    filtro_listado: "",
    orden: "COALESCE(t.fecha, t.creado_en::date) DESC, t.id DESC",
};

fn normalizar_gasto(cuerpo: &Value) -> Value {
    let mut c = cuerpo.clone();
    if let Some(o) = c.as_object_mut() {
        let tipo = o.get("tipo").or(o.get("tipo_gasto")).and_then(|t| t.as_str()).unwrap_or("negocio").to_lowercase();
        o.insert("tipo".into(), json!(if tipo.contains("personal") { "personal" } else { "negocio" }));
        o.remove("tipo_gasto");
    }
    c
}

pub async fn listar_gastos(State(st): State<Estado>) -> Resultado<Json<Vec<Value>>> {
    Ok(Json(GASTOS.listar(&st.pool).await?))
}

pub async fn crear_gasto(State(st): State<Estado>, Json(cuerpo): Json<Value>) -> Resultado<(StatusCode, Json<Value>)> {
    let c = normalizar_gasto(&cuerpo);
    let mut fijos = Vec::new();
    if c.get("fecha").is_none() {
        fijos.push(("fecha", json!(chrono::Local::now().date_naive().to_string())));
    }
    let id = GASTOS.insertar(&st.pool, &c, &fijos).await?;
    Ok((StatusCode::CREATED, Json(GASTOS.obtener(&st.pool, id).await?)))
}

pub async fn actualizar_gasto(State(st): State<Estado>, Path(id): Path<i32>, Json(cuerpo): Json<Value>) -> Resultado<Json<Value>> {
    let cuerpo = GASTOS.preparar_sync(&st.pool, id, &cuerpo).await?;
    GASTOS.actualizar(&st.pool, id, &normalizar_gasto(&cuerpo), &[]).await?;
    Ok(Json(GASTOS.obtener(&st.pool, id).await?))
}

pub async fn eliminar_gasto(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    sqlx::query("DELETE FROM gastos_consumos WHERE id = $1").bind(id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- notificaciones

pub async fn listar_notificaciones(State(st): State<Estado>) -> Resultado<Json<Vec<Value>>> {
    let filas = sqlx::query(
        "SELECT n.id, n.tipo, n.titulo, n.mensaje, n.leida, n.ticket_id, t.folio AS ticket_folio, n.creado_en::text AS creado_en
         FROM notificaciones n LEFT JOIN tickets t ON t.id = n.ticket_id
         ORDER BY n.leida, n.id DESC LIMIT 200",
    )
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(
        filas
            .iter()
            .map(|r| {
                json!({
                    "id": r.get::<i32, _>("id"), "tipo": r.get::<String, _>("tipo"), "titulo": r.get::<String, _>("titulo"),
                    "mensaje": r.get::<String, _>("mensaje"), "leida": r.get::<bool, _>("leida"),
                    "ticket_id": r.get::<Option<i32>, _>("ticket_id"), "ticket_folio": r.get::<Option<String>, _>("ticket_folio"),
                    "creado_en": r.get::<Option<String>, _>("creado_en"),
                })
            })
            .collect(),
    ))
}

pub async fn marcar_leida(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    sqlx::query("UPDATE notificaciones SET leida = TRUE WHERE id = $1").bind(id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn marcar_todas(State(st): State<Estado>) -> Resultado<StatusCode> {
    sqlx::query("UPDATE notificaciones SET leida = TRUE WHERE NOT leida").execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize, Default)]
pub struct Periodo {
    pub desde: Option<String>,
    pub hasta: Option<String>,
}

/// Balance: ventas, cobros, lo que falta por cobrar, costo real de material, mano de obra y ganancia
/// por ticket; compras pagadas y pendientes; gastos; y el dinero que realmente entró y salió.
pub async fn resumen_balance(
    State(st): State<Estado>,
    axum::Extension(claims): axum::Extension<crate::auth::Claims>,
    axum::extract::Query(p): axum::extract::Query<Periodo>,
) -> Resultado<Json<Value>> {
    exigir_rol(&claims.roles, &[])?;
    let desde = p.desde.filter(|d| !d.is_empty());
    let hasta = p.hasta.filter(|d| !d.is_empty());
    let en_periodo = "($1::date IS NULL OR fecha::date >= $1::date) AND ($2::date IS NULL OR fecha::date <= $2::date)";

    // Tickets (las cotizaciones no cuentan como venta).
    let lista = crate::tickets::TICKETS.listar(&st.pool).await?;
    let (mut ventas, mut cobrado, mut por_cobrar, mut material, mut mano_obra, mut extra) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut corte, mut diseno) = (0.0, 0.0);
    let mut tickets = Vec::new();
    for tk in lista {
        let fecha = tk.get("creado_en").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect::<String>();
        if desde.as_deref().map(|d| fecha.as_str() < d).unwrap_or(false) || hasta.as_deref().map(|h| fecha.as_str() > h).unwrap_or(false) {
            continue;
        }
        let estado = tk.get("estado_produccion").and_then(|v| v.as_str()).unwrap_or("pendiente").to_string();
        let total = como_f64(tk.get("total")).unwrap_or(0.0);
        let pagado = como_f64(tk.get("monto_pagado")).unwrap_or(0.0).max(como_f64(tk.get("anticipo")).unwrap_or(0.0));
        if estado == "cotizacion" && pagado <= 0.0 {
            continue;
        }
        let (pendientes, costo_extra, costo_material) = crate::tickets::costos_ticket(&st, &tk).await?;
        let mo = como_f64(tk.get("mano_obra")).unwrap_or(0.0);
        let co = como_f64(tk.get("costo_corte")).unwrap_or(0.0);
        let di = como_f64(tk.get("costo_diseno")).unwrap_or(0.0);
        let resta = (total - pagado).max(0.0);
        ventas += total;
        cobrado += pagado;
        por_cobrar += resta;
        material += costo_material;
        mano_obra += mo;
        corte += co;
        diseno += di;
        extra += costo_extra;
        tickets.push(json!({
            "id": tk.get("id"), "folio": tk.get("folio"), "cliente": tk.get("cliente"), "fecha": fecha, "estado": estado,
            "total": total, "pagado": pagado, "resta": resta, "costo_material": costo_material, "mano_obra": mo,
            "costo_corte": co, "costo_diseno": di,
            "ganancia": ((total - costo_material - co - di - mo) * 100.0).round() / 100.0, "costo_extra": costo_extra,
            "precios_pendientes": pendientes,
        }));
    }

    // Compras: lo pagado (compradas) y lo que falta pagar (pendientes).
    let compras = sqlx::query(&format!(
        "SELECT id, nombre, COALESCE(proveedor, '') AS proveedor, estado, COALESCE(costo_estimado, 0)::float8 AS costo,
                precio_es_estimado, to_char(fecha, 'YYYY-MM-DD') AS fecha
         FROM (SELECT *, COALESCE(actualizado_en, creado_en) AS fecha FROM compras_faltantes) c
         WHERE estado IN ('comprado', 'pendiente') AND {en_periodo} ORDER BY fecha DESC"
    ))
    .bind(&desde)
    .bind(&hasta)
    .fetch_all(&st.pool)
    .await?;
    let (mut compras_pagadas, mut compras_pendientes) = (0.0, 0.0);
    let compras_json: Vec<Value> = compras
        .iter()
        .map(|r| {
            let costo: f64 = r.get("costo");
            if r.get::<String, _>("estado") == "comprado" {
                compras_pagadas += costo;
            } else {
                compras_pendientes += costo;
            }
            json!({ "id": r.get::<i32, _>("id"), "articulo": r.get::<String, _>("nombre"), "proveedor": r.get::<String, _>("proveedor"),
                    "estado": r.get::<String, _>("estado"), "costo": costo, "estimado": r.get::<bool, _>("precio_es_estimado"),
                    "fecha": r.get::<Option<String>, _>("fecha") })
        })
        .collect();

    let g = sqlx::query(&format!(
        "SELECT COALESCE(SUM(monto) FILTER (WHERE tipo_gasto = 'negocio'), 0)::float8 AS negocio,
                COALESCE(SUM(monto) FILTER (WHERE tipo_gasto = 'personal'), 0)::float8 AS personal
         FROM gastos_consumos WHERE {en_periodo}"
    ))
    .bind(&desde)
    .bind(&hasta)
    .fetch_one(&st.pool)
    .await?;
    let negocio: f64 = g.get("negocio");
    let personal: f64 = g.get("personal");
    // Placas y retazos dados de baja (rotos, usados fuera del sistema): pérdida de material.
    let perdido: f64 = sqlx::query_scalar(&format!(
        "SELECT COALESCE(SUM(costo), 0)::float8 FROM (SELECT costo, creado_en AS fecha FROM placas_bajas WHERE restaurado_en IS NULL) b WHERE {en_periodo}"
    ))
    .bind(&desde)
    .bind(&hasta)
    .fetch_one(&st.pool)
    .await?;
    let r2 = |v: f64| (v * 100.0).round() / 100.0;
    let ganancia_tickets = ventas - material - corte - diseno - mano_obra;
    Ok(Json(json!({
        "resumen": {
            "ventas": r2(ventas), "cobrado": r2(cobrado), "por_cobrar": r2(por_cobrar),
            "costo_material": r2(material), "mano_obra": r2(mano_obra), "ganancia_tickets": r2(ganancia_tickets),
            "costo_corte": r2(corte), "costo_diseno": r2(diseno),
            "costo_extra": r2(extra),
            "compras_pagadas": r2(compras_pagadas), "compras_pendientes": r2(compras_pendientes),
            "gastos_negocio": r2(negocio), "gastos_personales": r2(personal),
            "material_eliminado": r2(perdido),
            "utilidad_negocio": r2(ganancia_tickets - negocio - perdido),
            "flujo_caja": r2(cobrado - compras_pagadas - negocio),
            // Compatibilidad con la versión anterior de la pantalla.
            "ingresos_cobrados": r2(cobrado), "utilidad_neta": r2(cobrado - negocio),
        },
        "tickets": tickets,
        "compras": compras_json,
    })))
}

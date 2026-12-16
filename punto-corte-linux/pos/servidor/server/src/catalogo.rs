//! Inventario (piezas hechas), materiales (placas por cm²) y proveedores (precios).

use crate::comun::{como_f64, como_i64, Estado, Resultado};
use crate::entidad::{campo, Entidad, Tipo::*};
use crate::placas;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use sqlx::Row;

// ---------------------------------------------------------------- inventario

pub static INVENTARIO: Entidad = Entidad {
    tabla: "productos",
    campos: &[
        campo(&["codigo"], "codigo_barras", Texto),
        campo(&["nombre"], "nombre", Texto),
        campo(&["costo", "costo_unitario"], "costo", Numero),
        campo(&["precio", "precio_venta"], "precio", Numero),
        campo(&["stock"], "stock_actual", Entero),
        campo(&["stock_minimo", "stock_min"], "stock_minimo", Entero),
        campo(&["unidad"], "unidad", Texto),
        campo(&["precio_es_estimado"], "precio_es_estimado", Bool),
    ],
    filtro_listado: "COALESCE(t.activo, TRUE)",
    orden: "t.nombre",
};

fn codigo_unico(prefijo: &str) -> Value {
    Value::String(format!("{prefijo}-{}", &uuid::Uuid::new_v4().simple().to_string()[..8].to_uppercase()))
}

pub async fn listar_inventario(State(st): State<Estado>) -> Resultado<Json<Vec<Value>>> {
    Ok(Json(INVENTARIO.listar(&st.pool).await?))
}

pub async fn crear_producto(State(st): State<Estado>, Json(cuerpo): Json<Value>) -> Resultado<(StatusCode, Json<Value>)> {
    let mut fijos = Vec::new();
    if cuerpo.get("codigo").and_then(|c| c.as_str()).map(|c| c.trim().is_empty()).unwrap_or(true) {
        fijos.push(("codigo_barras", codigo_unico("PRD")));
    }
    let id = INVENTARIO.insertar(&st.pool, &cuerpo, &fijos).await?;
    Ok((StatusCode::CREATED, Json(INVENTARIO.obtener(&st.pool, id).await?)))
}

pub async fn actualizar_producto(State(st): State<Estado>, Path(id): Path<i32>, Json(cuerpo): Json<Value>) -> Resultado<Json<Value>> {
    let cuerpo = INVENTARIO.preparar_sync(&st.pool, id, &cuerpo).await?;
    INVENTARIO.actualizar(&st.pool, id, &cuerpo, &[]).await?;
    Ok(Json(INVENTARIO.obtener(&st.pool, id).await?))
}

pub async fn eliminar_producto(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    // Se desactiva en lugar de borrar: puede estar ligado a tickets y compras viejas.
    sqlx::query("UPDATE productos SET activo = FALSE WHERE id = $1").bind(id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- materiales

pub static MATERIALES: Entidad = Entidad {
    tabla: "materiales",
    campos: &[
        campo(&["codigo"], "codigo", Texto),
        campo(&["nombre"], "nombre", Texto),
        campo(&["proveedor", "nombre_proveedor"], "proveedor", Texto),
        campo(&["telefono"], "telefono", Texto),
        campo(&["unidad"], "unidad", Texto),
        campo(&["ancho_cm", "ancho"], "ancho_cm", Numero),
        campo(&["alto_cm", "alto"], "alto_cm", Numero),
        campo(&["costo_placa", "costo"], "costo_placa", Numero),
        campo(&["factor_multiplicador"], "factor_multiplicador", Numero),
        campo(&["stock_minimo", "stock_min"], "stock_minimo", Entero),
        campo(&["lugar"], "lugar", Texto),
        campo(&["link"], "link", Texto),
        campo(&["es_pedaceria"], "es_pedaceria", Bool),
        campo(&["margen_borde_mm"], "margen_borde_mm", Numero),
        campo(&["separacion_mm"], "separacion_mm", Numero),
        campo(&["rotaciones"], "rotaciones", Texto),
        campo(&["segundos_acomodo"], "segundos_acomodo", Entero),
        campo(&["tamano_merma_mm"], "tamano_merma_mm", Numero),
        campo(&["merma_area_cm2"], "merma_area_cm2", Numero),
        campo(&["precio_es_estimado"], "precio_es_estimado", Bool),
        campo(&["contenido"], "contenido", Numero),
        campo(&["en_catalogo"], "en_catalogo", Bool),
        campo(&["color_relleno"], "color_relleno", Texto),
    ],
    filtro_listado: "COALESCE(t.activo, TRUE)",
    orden: "t.nombre",
};

/// Agrega al material las cifras de stock calculadas de sus placas físicas.
async fn con_stock(st: &Estado, mut mat: Value) -> Resultado<Value> {
    let id = como_i64(mat.get("id")).unwrap_or(0) as i32;
    let r = sqlx::query(
        "SELECT placas_disponibles, retazos_disponibles, area_fisica_mm2::float8 AS fisica, area_reservada_mm2::float8 AS reservada,
                (SELECT COUNT(*) FROM placas p WHERE p.material_id = $1 AND p.tipo = 'placa' AND p.estado IN ('disponible','reservada')) AS placas_fisicas
         FROM vista_stock_materiales WHERE material_id = $1",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await?;
    let unidad = mat.get("unidad").and_then(|u| u.as_str()).unwrap_or("cm2").to_string();
    if !placas::es_unidad_area(&unidad) {
        // Litros, cm, piezas…: la existencia se lleva en su propia unidad.
        if let (Some(r), Some(obj)) = (r, mat.as_object_mut()) {
            let fisica: f64 = r.get("fisica");
            let reservada: f64 = r.get("reservada");
            let redondear = |v: f64| (v * 1000.0).round() / 1000.0;
            obj.insert("stock".into(), json!(redondear(fisica)));
            obj.insert("existencia".into(), json!(redondear(fisica)));
            obj.insert("reservado".into(), json!(redondear(reservada)));
            obj.insert("disponible".into(), json!(redondear(fisica - reservada)));
            obj.insert("es_area".into(), json!(false));
        }
        return Ok(mat);
    }
    if let (Some(r), Some(obj)) = (r, mat.as_object_mut()) {
        obj.insert("es_area".into(), json!(true));
        let fisica: f64 = r.get("fisica");
        let reservada: f64 = r.get("reservada");
        obj.insert("stock".into(), json!(r.get::<i64, _>("placas_fisicas")));
        obj.insert("placas_disponibles".into(), json!(r.get::<i64, _>("placas_disponibles")));
        obj.insert("retazos_disponibles".into(), json!(r.get::<i64, _>("retazos_disponibles")));
        obj.insert("area_fisica_cm2".into(), json!((fisica / 100.0).round()));
        obj.insert("area_reservada_cm2".into(), json!((reservada / 100.0).round()));
        obj.insert("area_disponible_cm2".into(), json!(((fisica - reservada) / 100.0).round()));
    }
    Ok(mat)
}

pub async fn listar_materiales(State(st): State<Estado>) -> Resultado<Json<Vec<Value>>> {
    placas::migrar_stock_antiguo(&st.pool).await?;
    let lista = MATERIALES.listar(&st.pool).await?;
    let mut salida = Vec::with_capacity(lista.len());
    for m in lista {
        salida.push(con_stock(&st, m).await?);
    }
    Ok(Json(salida))
}

pub async fn crear_material(State(st): State<Estado>, Json(cuerpo): Json<Value>) -> Resultado<(StatusCode, Json<Value>)> {
    let mut fijos = Vec::new();
    if cuerpo.get("codigo").and_then(|c| c.as_str()).map(|c| c.trim().is_empty()).unwrap_or(true) {
        fijos.push(("codigo", codigo_unico("MAT")));
    }
    let mut tx = st.pool.begin().await?;
    let id = MATERIALES.insertar(&mut *tx, &cuerpo, &fijos).await?;
    ajustar_stock(&mut tx, id, &cuerpo).await?;
    tx.commit().await?;
    vincular_proveedor(&st, id).await?;
    let mat = MATERIALES.obtener(&st.pool, id).await?;
    Ok((StatusCode::CREATED, Json(con_stock(&st, mat).await?)))
}

pub async fn actualizar_material(State(st): State<Estado>, Path(id): Path<i32>, Json(cuerpo): Json<Value>) -> Resultado<Json<Value>> {
    let cuerpo = MATERIALES.preparar_sync(&st.pool, id, &cuerpo).await?;
    let mut tx = st.pool.begin().await?;
    MATERIALES.actualizar(&mut *tx, id, &cuerpo, &[]).await?;
    ajustar_stock(&mut tx, id, &cuerpo).await?;
    tx.commit().await?;
    vincular_proveedor(&st, id).await?;
    let mat = MATERIALES.obtener(&st.pool, id).await?;
    Ok(Json(con_stock(&st, mat).await?))
}

/// Un material con proveedor aparece en Proveedores aunque no se haya comprado desde el programa
/// (regalo, compra por fuera…): si ese proveedor aún no tiene el material, se agrega con sus datos.
async fn vincular_proveedor(st: &Estado, id: i32) -> Resultado<()> {
    let r = sqlx::query(
        "SELECT nombre, COALESCE(proveedor, '') AS proveedor, telefono, ancho_cm::float8 AS ancho_cm, alto_cm::float8 AS alto_cm, unidad,
                COALESCE(costo_placa, 0)::float8 AS costo, lugar, link, contenido::float8 AS contenido
         FROM materiales WHERE id = $1 AND COALESCE(activo, TRUE) AND NOT COALESCE(es_pedaceria, FALSE) AND COALESCE(en_catalogo, TRUE)",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await?;
    let Some(r) = r else { return Ok(()) };
    let proveedor: String = r.get("proveedor");
    if proveedor.trim().is_empty() {
        return Ok(());
    }
    let existe: Option<i32> = sqlx::query_scalar(
        "SELECT id FROM proveedores_costos WHERE COALESCE(activo, TRUE) AND material_id = $1 AND lower(trim(proveedor)) = lower(trim($2)) LIMIT 1",
    )
    .bind(id)
    .bind(&proveedor)
    .fetch_optional(&st.pool)
    .await?;
    if existe.is_some() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO proveedores_costos (proveedor, articulo, telefono, ancho_cm, alto_cm, cantidad, unidad, precio_unitario, precio_total, lugar, link, material_id, contenido)
         VALUES ($1, $2, $3, $4, $5, 1, $6, $7, $7, $8, $9, $10, $11)",
    )
    .bind(proveedor.trim())
    .bind(r.get::<String, _>("nombre"))
    .bind(r.get::<Option<String>, _>("telefono"))
    .bind(r.get::<Option<f64>, _>("ancho_cm"))
    .bind(r.get::<Option<f64>, _>("alto_cm"))
    .bind(r.get::<Option<String>, _>("unidad"))
    .bind(r.get::<f64, _>("costo"))
    .bind(r.get::<Option<String>, _>("lugar"))
    .bind(r.get::<Option<String>, _>("link"))
    .bind(id)
    .bind(r.get::<Option<f64>, _>("contenido"))
    .execute(&st.pool)
    .await?;
    Ok(())
}

/// El "stock" que escribe el usuario: placas enteras (cm²) o existencia en su unidad (L, cm, piezas…).
async fn ajustar_stock(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, id: i32, cuerpo: &Value) -> Resultado<()> {
    let Some(stock) = como_f64(cuerpo.get("stock")) else { return Ok(()) };
    let unidad: String = sqlx::query_scalar("SELECT COALESCE(unidad, 'cm2') FROM materiales WHERE id = $1").bind(id).fetch_one(&mut **tx).await?;
    if placas::es_unidad_area(&unidad) {
        placas::ajustar_placas_enteras(tx, id, stock.max(0.0).round() as i64).await?;
    } else {
        sqlx::query("UPDATE materiales SET existencia = $2 WHERE id = $1").bind(id).bind(stock.max(0.0)).execute(&mut **tx).await?;
    }
    Ok(())
}

pub async fn eliminar_material(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    sqlx::query("UPDATE materiales SET activo = FALSE WHERE id = $1").bind(id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- proveedores

pub static PROVEEDORES: Entidad = Entidad {
    tabla: "proveedores_costos",
    campos: &[
        campo(&["proveedor", "nombre_proveedor"], "proveedor", Texto),
        campo(&["articulo", "nombre", "material"], "articulo", Texto),
        campo(&["telefono"], "telefono", Texto),
        campo(&["ancho_cm", "ancho"], "ancho_cm", Numero),
        campo(&["alto_cm", "alto"], "alto_cm", Numero),
        campo(&["cantidad"], "cantidad", Numero),
        campo(&["unidad"], "unidad", Texto),
        campo(&["es_paquete"], "es_paquete", Bool),
        campo(&["precio_unitario", "precio"], "precio_unitario", Numero),
        campo(&["precio_total"], "precio_total", Numero),
        campo(&["lugar"], "lugar", Texto),
        campo(&["link"], "link", Texto),
        campo(&["material_id"], "material_id", Entero),
        campo(&["producto_id"], "producto_id", Entero),
        campo(&["contenido"], "contenido", Numero),
    ],
    filtro_listado: "COALESCE(t.activo, TRUE)",
    orden: "t.proveedor, t.articulo",
};

fn completar_precio_total(cuerpo: &Value) -> Value {
    let mut c = cuerpo.clone();
    let total = como_f64(c.get("precio_total")).unwrap_or(0.0);
    if total <= 0.0 {
        let cant = como_f64(c.get("cantidad")).unwrap_or(1.0);
        let unit = como_f64(c.get("precio_unitario").or(c.get("precio"))).unwrap_or(0.0);
        if let Some(o) = c.as_object_mut() {
            o.insert("precio_total".into(), json!(cant * unit));
        }
    }
    c
}

pub async fn listar_proveedores(State(st): State<Estado>) -> Resultado<Json<Vec<Value>>> {
    Ok(Json(PROVEEDORES.listar(&st.pool).await?))
}

pub async fn crear_proveedor(State(st): State<Estado>, Json(cuerpo): Json<Value>) -> Resultado<(StatusCode, Json<Value>)> {
    let id = PROVEEDORES.insertar(&st.pool, &completar_precio_total(&cuerpo), &[]).await?;
    Ok((StatusCode::CREATED, Json(PROVEEDORES.obtener(&st.pool, id).await?)))
}

pub async fn actualizar_proveedor(State(st): State<Estado>, Path(id): Path<i32>, Json(cuerpo): Json<Value>) -> Resultado<Json<Value>> {
    let cuerpo = PROVEEDORES.preparar_sync(&st.pool, id, &cuerpo).await?;
    PROVEEDORES.actualizar(&st.pool, id, &completar_precio_total(&cuerpo), &[]).await?;
    Ok(Json(PROVEEDORES.obtener(&st.pool, id).await?))
}

pub async fn eliminar_proveedor(State(st): State<Estado>, Path(id): Path<i32>) -> Resultado<StatusCode> {
    sqlx::query("UPDATE proveedores_costos SET activo = FALSE WHERE id = $1").bind(id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

// POST /api/proveedores/:id/compra  { cantidad, en_stock: bool }
// "Agregar compra" (en_stock = false): deja la compra pendiente con los datos del proveedor.
// "Agregar a material" (en_stock = true): registra la compra ya hecha y suma lo comprado al stock.
// En los dos casos queda una compra registrada, así el gasto no se pierde.
pub async fn compra_desde_proveedor(State(st): State<Estado>, Path(id): Path<i32>, Json(c): Json<Value>) -> Resultado<(StatusCode, Json<Value>)> {
    let p = PROVEEDORES.obtener(&st.pool, id).await?;
    let cantidad = como_f64(c.get("cantidad")).unwrap_or(1.0).max(0.001);
    let en_stock = c.get("en_stock").and_then(|v| v.as_bool()).unwrap_or(false);
    let texto = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let articulo = texto("articulo");
    let mut material_id = como_i64(p.get("material_id")).map(|v| v as i32);
    let producto_id = como_i64(p.get("producto_id")).map(|v| v as i32);
    if material_id.is_none() && producto_id.is_none() {
        material_id = sqlx::query_scalar("SELECT id FROM materiales WHERE lower(nombre) = lower($1) AND COALESCE(activo, TRUE) LIMIT 1")
            .bind(&articulo)
            .fetch_optional(&st.pool)
            .await?;
        if material_id.is_none() {
            // El artículo aún no existe como material: se crea con los datos del proveedor.
            let nuevo = json!({
                "nombre": articulo, "proveedor": texto("proveedor"), "telefono": texto("telefono"),
                "unidad": if texto("unidad").is_empty() { "cm2".to_string() } else { texto("unidad") },
                "ancho_cm": p.get("ancho_cm"), "alto_cm": p.get("alto_cm"), "contenido": p.get("contenido"),
                "costo_placa": p.get("precio_unitario"), "lugar": texto("lugar"), "link": texto("link"),
            });
            material_id = Some(MATERIALES.insertar(&st.pool, &nuevo, &[("codigo", codigo_unico("MAT"))]).await?);
        }
        sqlx::query("UPDATE proveedores_costos SET material_id = $2 WHERE id = $1").bind(id).bind(material_id).execute(&st.pool).await?;
    }
    let precio = como_f64(p.get("precio_unitario")).unwrap_or(0.0);
    let compra = json!({
        "articulo": articulo, "proveedor": texto("proveedor"), "telefono": texto("telefono"),
        "ancho_cm": p.get("ancho_cm"), "alto_cm": p.get("alto_cm"), "unidad": texto("unidad"), "contenido": p.get("contenido"),
        "cantidad": cantidad, "precio_unitario": precio, "costo_estimado": precio * cantidad,
        "lugar": texto("lugar"), "link": texto("link"), "material_id": material_id, "producto_id": producto_id,
        "estado": if en_stock { "comprado" } else { "pendiente" }, "prioridad": "normal",
        "motivo_compra": if en_stock { "stock" } else { "proveedor" },
    });
    let compra = crate::movimientos::registrar_compra(&st, &compra).await?;
    Ok((StatusCode::CREATED, Json(compra)))
}

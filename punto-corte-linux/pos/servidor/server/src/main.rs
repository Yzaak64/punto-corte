//! Servidor POS Corte Láser v2.

mod acomodo;
mod archivos;
mod auth;
mod bandeja;
mod catalogo;
mod comun;
mod configuracion;
mod entidad;
mod movimientos;
mod placas;
mod proceso;
mod sistema;
mod tickets;

use axum::extract::DefaultBodyLimit;
use axum::routing::{get, patch, post};
use axum::response::IntoResponse;
use axum::{middleware, Router};
use comun::{Config, Estado};
use sqlx::postgres::PgPoolOptions;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use axum::http::{header, HeaderValue};
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

/// `/` y `/app` (sin diagonal) llevan a `/app/`; sin la diagonal la página no encuentra sus archivos.
async fn diagonal_app(req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    let ruta = req.uri().path();
    if ruta == "/" || ruta == "/app" {
        return axum::response::Redirect::permanent("/app/").into_response();
    }
    next.run(req).await
}

/// IP de Tailscale en la que ya se está escuchando (para mostrarla en Configuración › Celular).
static IP_TAILSCALE: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

fn ip_tailscale_actual() -> Option<String> {
    let salida = proceso::tailscale().args(["ip", "-4"]).output().ok()?;
    let t = String::from_utf8_lossy(&salida.stdout);
    t.lines().map(str::trim).find(|l| l.parse::<std::net::Ipv4Addr>().is_ok()).map(String::from)
}

// GET /api/celular: cómo conectar el teléfono y la carpeta compartida.
async fn datos_celular(axum::Extension(claims): axum::Extension<auth::Claims>) -> axum::Json<serde_json::Value> {
    let puerto = variable(&["PORT"]).unwrap_or_else(|| "3000".into());
    let ip = IP_TAILSCALE.read().unwrap().clone();
    let ui = variable(&["UI_DIR"]).unwrap_or_else(|| "../pos-laser-v2".into());
    let es_admin = comun::exigir_rol(&claims.roles, &[]).is_ok();
    let compartida = variable(&["COMPARTIDA"]).map(|nombre| {
        let ip = ip.clone().unwrap_or_else(|| "100.x.x.x".into());
        serde_json::json!({
            "nombre": nombre,
            "windows": format!(r"\\{ip}\{nombre}"),
            "smb": format!("smb://{ip}/{nombre}"),
            "bandeja_windows": format!(r"\\{ip}\{nombre}\bandeja"),
            "usuario": variable(&["COMPARTIDA_USUARIO"]),
            "clave": if es_admin { variable(&["COMPARTIDA_CLAVE"]) } else { None },
        })
    });
    axum::Json(serde_json::json!({
        "tailscale_ip": ip,
        "direccion": ip.as_ref().map(|i| format!("http://{i}:{puerto}")),
        "apk": std::path::Path::new(&ui).join("punto-corte.apk").exists(),
        "tailscale_instalado": proceso::tailscale().arg("version").output().is_ok(),
        "compartida": compartida,
        "windows": cfg!(windows),
    }))
}

// Para la pantalla de inicio de sesión (sin sesión): la dirección con la que se entra al POS desde
// otras computadoras y teléfonos. Solo si quien pregunta es esta misma computadora (el servidor),
// también quiénes son los usuarios, para que se vea con qué correo entrar. Nunca contraseñas.
async fn datos_acceso(
    axum::extract::State(st): axum::extract::State<Estado>,
    axum::extract::ConnectInfo(quien): axum::extract::ConnectInfo<SocketAddr>,
) -> axum::Json<serde_json::Value> {
    let puerto = variable(&["PORT"]).unwrap_or_else(|| "3000".into());
    let ip = IP_TAILSCALE.read().unwrap().clone();
    let local = match quien.ip() {
        std::net::IpAddr::V4(v4) => v4.is_loopback(),
        std::net::IpAddr::V6(v6) => v6.is_loopback() || v6.to_ipv4_mapped().map(|v4| v4.is_loopback()).unwrap_or(false),
    };
    let mut r = serde_json::json!({
        "direccion": ip.as_ref().map(|i| format!("http://{i}:{puerto}")),
        "tailscale_ip": ip,
        "puerto": puerto,
        "esta_computadora": local,
        "windows": cfg!(windows),
    });
    if local {
        use sqlx::Row;
        let filas = sqlx::query(
            "SELECT nombre, email, rol::text AS rol FROM usuarios WHERE COALESCE(activo, TRUE)
             ORDER BY (rol::text <> 'admin'), id LIMIT 20",
        )
        .fetch_all(&st.pool)
        .await
        .unwrap_or_default();
        let usuarios: Vec<serde_json::Value> = filas
            .iter()
            .map(|f| serde_json::json!({
                "nombre": f.try_get::<Option<String>, _>("nombre").ok().flatten().unwrap_or_default(),
                "correo": f.try_get::<Option<String>, _>("email").ok().flatten().unwrap_or_default(),
                "rol": f.try_get::<Option<String>, _>("rol").ok().flatten().unwrap_or_default(),
            }))
            .collect();
        r["usuarios"] = serde_json::Value::from(usuarios);
    }
    axum::Json(r)
}

fn variable(nombres: &[&str]) -> Option<String> {
    nombres.iter().find_map(|n| std::env::var(n).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let db_url = variable(&["DATABASE_URL"]).expect("Falta DATABASE_URL en el archivo .env");
    // Cada conexión que se toma del pool recibe quién hace la petición (para la bitácora).
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .before_acquire(|conn, _meta| {
            Box::pin(async move {
                comun::aplicar_contexto(conn).await?;
                Ok(true)
            })
        })
        .connect(&db_url)
        .await
        .expect("No se pudo conectar a PostgreSQL");

    let storage_dir = PathBuf::from(variable(&["STORAGE_DIR", "UPLOAD_DIR"]).unwrap_or_else(|| "./archivos".into()));
    let bandeja_dir = variable(&["BANDEJA_DIR"]).map(PathBuf::from).unwrap_or_else(|| storage_dir.join("bandeja"));
    let nestbolt_bin = PathBuf::from(variable(&["NESTBOLT_BIN"]).unwrap_or_else(|| "nestbolt".into()));
    for d in [&storage_dir, &bandeja_dir] {
        std::fs::create_dir_all(d).expect("No se pudo crear la carpeta de archivos");
    }
    let jwt_secret = variable(&["JWT_SECRET"]).unwrap_or_else(|| {
        eprintln!("⚠  Falta JWT_SECRET en .env: se usa una clave temporal y las sesiones se cierran al reiniciar.");
        uuid::Uuid::new_v4().to_string() + &uuid::Uuid::new_v4().to_string()
    });
    let max_upload_mb: usize = variable(&["MAX_UPLOAD_MB"]).and_then(|v| v.parse().ok()).unwrap_or(100);

    let estado = Estado {
        pool,
        cfg: Arc::new(Config { storage_dir: storage_dir.canonicalize().unwrap_or(storage_dir), bandeja_dir, nestbolt_bin, jwt_secret, max_upload_mb }),
    };

    let protegidas = Router::new()
        .route("/auth/yo", get(auth::yo))
        .route("/admin/usuarios", get(auth::listar_usuarios).post(auth::crear_usuario))
        .route("/admin/usuarios/:id", patch(auth::actualizar_usuario))
        // Bitácora, conflictos y respaldos
        .route("/bitacora", get(sistema::listar_bitacora))
        .route("/conflictos", get(sistema::listar_conflictos))
        .route("/conflictos/:id/resolver", post(sistema::resolver_conflicto))
        .route("/respaldos", get(sistema::listar_respaldos))
        .route("/respaldos/ahora", post(sistema::respaldar_ahora))
        .route("/respaldos/descargar", get(sistema::descargar_respaldo))
        .route("/respaldos/archivos.tar", get(sistema::descargar_archivos))
        .route("/respaldos/restaurar", post(sistema::restaurar))
        // Tickets
        .route("/tickets", get(tickets::listar_tickets).post(tickets::crear_ticket))
        .route("/tickets/:id", get(tickets::ver_ticket).patch(tickets::actualizar_ticket).put(tickets::actualizar_ticket).delete(tickets::eliminar_ticket))
        .route("/tickets/:id/correcciones", post(tickets::agregar_correccion))
        .route("/tickets/:id/archivos", post(archivos::subir))
        .route("/tickets/:id/acomodos", get(acomodo::listar_por_ticket))
        // Catálogo
        .route("/inventario", get(catalogo::listar_inventario).post(catalogo::crear_producto))
        .route("/inventario/:id", patch(catalogo::actualizar_producto).put(catalogo::actualizar_producto).delete(catalogo::eliminar_producto))
        .route("/materiales", get(catalogo::listar_materiales).post(catalogo::crear_material))
        .route("/materiales/:id", patch(catalogo::actualizar_material).put(catalogo::actualizar_material).delete(catalogo::eliminar_material))
        .route("/proveedores", get(catalogo::listar_proveedores).post(catalogo::crear_proveedor))
        .route("/proveedores/:id/compra", post(catalogo::compra_desde_proveedor))
        .route("/proveedores/:id", patch(catalogo::actualizar_proveedor).put(catalogo::actualizar_proveedor).delete(catalogo::eliminar_proveedor))
        // Placas y pedacería
        .route("/placas", get(placas::listar_placas).post(placas::crear_placa_manual))
        .route("/placas/sin-uso", get(placas::pedaceria_sin_uso))
        .route("/placas/:id/conservar", post(placas::conservar_placa))
        .route("/placas/:id/estado", post(placas::cambiar_estado_placa))
        .route("/placas/:id/historial", get(acomodo::historial_placa))
        .route("/placas/:id/eliminar", post(acomodo::eliminar_placa))
        .route("/placas/:id/restaurar", post(acomodo::restaurar_placa))
        .route("/acomodos/:id/revertir", post(acomodo::revertir))
        // Compras, gastos, notificaciones
        .route("/compras", get(movimientos::listar_compras).post(movimientos::crear_compra))
        .route("/compras/:id", patch(movimientos::actualizar_compra).put(movimientos::actualizar_compra).delete(movimientos::eliminar_compra))
        .route("/gastos", get(movimientos::listar_gastos).post(movimientos::crear_gasto))
        .route("/gastos/:id", patch(movimientos::actualizar_gasto).put(movimientos::actualizar_gasto).delete(movimientos::eliminar_gasto))
        .route("/balance", get(movimientos::resumen_balance))
        .route("/notificaciones", get(movimientos::listar_notificaciones))
        .route("/notificaciones/:id/leer", patch(movimientos::marcar_leida).post(movimientos::marcar_leida))
        .route("/notificaciones/leer-todas", patch(movimientos::marcar_todas).post(movimientos::marcar_todas))
        // Archivos y cotización
        .route("/archivos/:id/descargar", get(archivos::descargar))
        .route("/archivos/:id/analisis", get(archivos::analisis))
        .route("/archivos/:id", axum::routing::delete(archivos::borrar).patch(archivos::actualizar))
        .route("/archivos/:id/a-descargas", post(archivos::a_descargas))
        .route("/cotizar", post(archivos::cotizar))
        // Configuración
        .route("/config", get(configuracion::obtener_config))
        .route("/config/colores", axum::routing::put(configuracion::guardar_colores))
        .route("/config/generales", axum::routing::put(configuracion::guardar_generales))
        .route("/celular", get(datos_celular))
        .route("/config/logo", get(configuracion::logo).put(configuracion::guardar_logo).delete(configuracion::borrar_logo))
        .route("/config/tarifas", axum::routing::put(configuracion::guardar_tarifas))
        .route("/config/calidades", axum::routing::put(configuracion::guardar_calidades))
        .route("/config/tarifas/sugerencias", get(configuracion::sugerencias_tarifas))
        .route("/config/tarifas/ajustar/:material_id", post(configuracion::aplicar_ajuste_tarifas))
        // Acomodo (Nestbolt) y cierre de corte
        .route("/acomodos", get(acomodo::listar_acomodos))
        .route("/acomodos/espacios", get(acomodo::espacios))
        .route("/acomodos/plantilla", post(acomodo::plantilla))
        .route("/acomodos/:id/ajustar", post(acomodo::ajustar))
        .route("/maquinas", get(sistema::listar_maquinas).post(sistema::crear_maquina))
        .route("/maquinas/:id", patch(sistema::actualizar_maquina))
        .route("/acomodos/:id", get(acomodo::ver))
        .route("/acomodos/:id/validar", post(acomodo::validar))
        .route("/acomodos/:id/confirmar", post(acomodo::confirmar))
        .route("/acomodos/:id/cancelar", post(acomodo::cancelar))
        .route("/acomodos/:id/cierre", get(acomodo::previsualizar_cierre).post(acomodo::cerrar))
        // Bandeja de TraceDraw
        .route("/bandeja", get(bandeja::listar).delete(bandeja::descartar))
        .route("/bandeja/procesar", post(bandeja::procesar))
        .route("/bandeja/materiales", get(bandeja::materiales_para_scripts))
        .route_layer(middleware::from_fn_with_state(estado.clone(), auth::requerir_sesion));

    let api = Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/auth/login", post(auth::login))
        .route("/acceso", get(datos_acceso))
        .merge(protegidas);

    let directorio_ui = variable(&["UI_DIR"]).unwrap_or_else(|| "../pos-laser-v2".into());
    let app = Router::new()
        .nest("/api", api)
        // no-cache: el navegador o la ventana siempre revisan si hay una versión nueva de la interfaz.
        .nest_service(
            "/app",
            tower::ServiceBuilder::new()
                .layer(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("no-cache")))
                .service(ServeDir::new(&directorio_ui)),
        )
        .layer(middleware::from_fn(diagonal_app))
        .layer(DefaultBodyLimit::max(estado.cfg.max_upload_mb * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(estado.clone());

    // Piezas que manda «POS · Elegir placa» desde TraceDraw: se procesan solas.
    {
        let st = estado.clone();
        tokio::spawn(async move {
            let mut vuelta: u32 = 0;
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                bandeja::procesar_elecciones(&st).await;
                bandeja::procesar_tentativos(&st).await;
                bandeja::procesar_acomodos(&st).await;
                bandeja::procesar_config_materiales(&st).await;
                if vuelta % 3 == 0 {
                    bandeja::escribir_datos_tracedraw(&st).await;
                }
                vuelta = vuelta.wrapping_add(1);
            }
        });
    }

    let puerto: u16 = variable(&["PORT"]).and_then(|p| p.parse().ok()).unwrap_or(3000);
    // Siempre escucha en esta PC (127.0.0.1). Si hay IP de Tailscale, también ahí, para el celular
    // y otras PCs de tu red de Tailscale; el resto de la red no puede entrar.
    let mut direcciones: Vec<String> = vec![variable(&["BIND_ADDR"]).unwrap_or_else(|| "127.0.0.1".into())];
    let usar_tailscale = variable(&["ESCUCHAR_TAILSCALE"]).map(|v| v != "no").unwrap_or(true);
    let ts_configurada = variable(&["TAILSCALE_IP"]);
    if let Some(ts) = &ts_configurada {
        if !direcciones.contains(ts) {
            direcciones.push(ts.clone());
        }
    }

    println!("=======================================================");
    for d in &direcciones {
        println!("  POS Corte Láser v2 en http://{d}:{puerto}/app/");
    }
    println!("  Archivos:  {}", estado.cfg.storage_dir.display());
    println!("  Bandeja:   {}", estado.cfg.bandeja_dir.display());
    println!("  Nestbolt:  {}", estado.cfg.nestbolt_bin.display());
    println!("=======================================================");

    let mut tareas = Vec::new();
    for (i, d) in direcciones.iter().enumerate() {
        let addr: SocketAddr = match format!("{d}:{puerto}").parse() {
            Ok(a) => a,
            Err(_) => {
                eprintln!("⚠  Dirección inválida: {d}");
                continue;
            }
        };
        let listener = match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => {
                if i > 0 {
                    *IP_TAILSCALE.write().unwrap() = Some(d.clone());
                }
                l
            }
            Err(e) if i == 0 => panic!("No se pudo abrir el puerto {addr}: {e}"),
            Err(e) => {
                // Al prender la laptop Tailscale puede tardar en dar su IP: se reintenta solo.
                eprintln!("⚠  No se pudo escuchar en {addr} ({e}). ¿Tailscale está encendido? Se reintenta cada 10 s.");
                let app = app.clone();
                tareas.push(tokio::spawn(async move {
                    loop {
                        tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                        if let Ok(l) = tokio::net::TcpListener::bind(addr).await {
                            *IP_TAILSCALE.write().unwrap() = Some(addr.ip().to_string());
                            println!("✓ Ya se escucha en http://{addr}/app/ (Tailscale)");
                            return axum::serve(l, app.into_make_service_with_connect_info::<SocketAddr>()).await;
                        }
                    }
                }));
                continue;
            }
        };
        let app = app.clone();
        tareas.push(tokio::spawn(async move { axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await }));
    }
    // Tailscale se encendió después del POS (o se instaló después): se busca su IP cada 10 s.
    if usar_tailscale && ts_configurada.is_none() {
        let app = app.clone();
        tareas.push(tokio::spawn(async move {
            loop {
                if let Some(ip) = tokio::task::spawn_blocking(ip_tailscale_actual).await.ok().flatten() {
                    if let Ok(addr) = format!("{ip}:{puerto}").parse::<SocketAddr>() {
                        if let Ok(l) = tokio::net::TcpListener::bind(addr).await {
                            *IP_TAILSCALE.write().unwrap() = Some(ip.clone());
                            println!("✓ Tailscale encendido: también en http://{addr}/app/");
                            return axum::serve(l, app.into_make_service_with_connect_info::<SocketAddr>()).await;
                        }
                    }
                }
                tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            }
        }));
    }
    for t in tareas {
        let _ = t.await;
    }
}

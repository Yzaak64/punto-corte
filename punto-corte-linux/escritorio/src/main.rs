//! Punto de corte: app de escritorio del POS.
//!
//! Al abrirla enciende la base de datos y el servidor (pos/iniciar.fish), muestra el POS en
//! su propia ventana y, al cerrarla, apaga lo que encendió. Si el POS ya estaba corriendo
//! (por ejemplo, como servicio), solo abre la ventana y no apaga nada al salir.
//!
//! El programa debe estar en la carpeta principal del paquete (junto a pos/ y base-datos/).
//!
//! Servidor: por defecto el de esta computadora. Con `servidor.conf` (SERVIDOR=http://100.x.x.x:3000)
//! se usa el POS de otra computadora (por Tailscale) y aquí no se enciende nada. Se elige en el
//! menú «Servidor › Elegir servidor…».

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::webview::DownloadEvent;
use tauri::menu::{Menu, MenuItem, Submenu};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

struct Servidor {
    hijo: Mutex<Option<Child>>,
    raiz: PathBuf,
}

/// Carpeta del paquete: la del ejecutable (o PUNTO_CORTE_RAIZ para pruebas).
fn carpeta_raiz() -> PathBuf {
    if let Ok(r) = std::env::var("PUNTO_CORTE_RAIZ") {
        return PathBuf::from(r);
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn puerto(raiz: &Path) -> u16 {
    std::fs::read_to_string(raiz.join("pos/servidor/.env"))
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("PORT=").and_then(|v| v.trim().parse().ok())))
        .unwrap_or(3000)
}

enum Salud {
    Listo,
    Ocupado,
    Apagado,
}

/// El servidor remoto elegido (servidor.conf), o None = esta computadora.
fn servidor_remoto(raiz: &Path) -> Option<String> {
    let t = std::fs::read_to_string(raiz.join("servidor.conf")).ok()?;
    let v = t.lines().find_map(|l| l.trim().strip_prefix("SERVIDOR="))?.trim().trim_end_matches('/').to_string();
    if v.is_empty() || v.contains("127.0.0.1") || v.contains("localhost") {
        None
    } else {
        Some(v)
    }
}

fn guardar_servidor(raiz: &Path, url: Option<&str>) {
    let ruta = raiz.join("servidor.conf");
    match url {
        Some(u) => {
            let _ = std::fs::write(&ruta, format!("# Servidor del POS que usa esta computadora (vacío = esta misma)\nSERVIDOR={u}\n"));
        }
        None => {
            let _ = std::fs::remove_file(&ruta);
        }
    }
}

/// Deja una dirección como http://host:puerto (sin /app ni /api).
fn normalizar_url(t: &str) -> Option<String> {
    let mut t = t.trim().trim_end_matches('/').to_string();
    if t.is_empty() {
        return None;
    }
    if !t.starts_with("http://") && !t.starts_with("https://") {
        t = format!("http://{t}");
    }
    for fin in ["/app", "/api"] {
        if let Some(r) = t.strip_suffix(fin) {
            t = r.to_string();
        }
    }
    let host = t.splitn(2, "://").nth(1).unwrap_or("");
    if !host.contains(':') {
        t = format!("{t}:3000");
    }
    Some(t)
}

/// host:puerto de una dirección http://host:puerto.
fn direccion(url: &str) -> Option<SocketAddr> {
    use std::net::ToSocketAddrs;
    let host = url.splitn(2, "://").nth(1)?.split('/').next()?;
    host.to_socket_addrs().ok()?.next()
}

/// Pregunta a /api/health. "Ocupado" = algo responde en el puerto pero no es el POS.
fn salud(puerto: u16) -> Salud {
    salud_en(([127, 0, 0, 1], puerto).into(), 400)
}

fn salud_en(addr: SocketAddr, espera_ms: u64) -> Salud {
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(espera_ms)) else {
        return Salud::Apagado;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = s.write_all(format!("GET /api/health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").as_bytes());
    let mut r = String::new();
    let _ = s.read_to_string(&mut r);
    if r.starts_with("HTTP/1.1 200") && r.trim_end().ends_with("OK") {
        Salud::Listo
    } else {
        Salud::Ocupado
    }
}

fn fish() -> String {
    for c in ["/usr/bin/fish", "/bin/fish", "/usr/local/bin/fish"] {
        if Path::new(c).exists() {
            return c.into();
        }
    }
    "fish".into()
}

fn encender(raiz: &Path) -> std::io::Result<Child> {
    let registro = std::fs::File::create(raiz.join("pos/registro-servidor.log"))?;
    Command::new(fish())
        .arg(raiz.join("pos/iniciar.fish"))
        .current_dir(raiz)
        .stdin(Stdio::null())
        .stdout(registro.try_clone()?)
        .stderr(registro)
        .spawn()
}

fn apagar(estado: &Servidor) {
    if let Some(mut hijo) = estado.hijo.lock().unwrap().take() {
        // pos/iniciar.fish termina con `exec` del servidor: el hijo ES el servidor.
        let _ = Command::new("kill").arg("-TERM").arg(hijo.id().to_string()).status();
        let limite = Instant::now() + Duration::from_secs(5);
        while Instant::now() < limite {
            if let Ok(Some(_)) = hijo.try_wait() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = hijo.kill();
        let _ = Command::new(fish()).arg(estado.raiz.join("base-datos/detener.fish")).status();
    }
}

fn escapar_js(t: &str) -> String {
    t.replace('\\', "\\\\").replace('`', "\\`").replace("${", "\\${")
}

fn carpeta_descargas() -> PathBuf {
    let casa = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    for d in ["Descargas", "Downloads"] {
        if casa.join(d).is_dir() {
            return casa.join(d);
        }
    }
    casa
}

fn main() {
    let raiz = carpeta_raiz();
    let puerto = puerto(&raiz);
    let url_pos = format!("http://127.0.0.1:{puerto}/app/");

    tauri::Builder::default()
        .manage(Servidor { hijo: Mutex::new(None), raiz: raiz.clone() })
        .setup(move |app| {
            // Menú «Servidor»: elegir si este POS usa el servidor de esta computadora o el de otra.
            let elegir = MenuItem::with_id(app, "elegir-servidor", "Elegir servidor…", true, None::<&str>)?;
            let recargar = MenuItem::with_id(app, "recargar", "Recargar (F5)", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&Submenu::with_items(app, "Servidor", true, &[&elegir, &recargar])?])?;
            app.set_menu(menu)?;
            let raiz_menu = raiz.clone();
            app.on_menu_event(move |app, ev| {
                if let Some(v) = app.get_webview_window("principal") {
                    if ev.id() == "elegir-servidor" {
                        let actual = servidor_remoto(&raiz_menu).unwrap_or_default();
                        let destino = format!("tauri://localhost/index.html?elegir=1&actual={}", actual.replace(':', "%3A").replace('/', "%2F"));
                        if let Ok(u) = destino.parse() {
                            let _ = v.navigate(u);
                        }
                    } else if ev.id() == "recargar" {
                        let _ = v.eval("location.reload()");
                    }
                }
            });
            // La página local «elegir servidor» manda su respuesta navegando a https://elegir-servidor.local/?url=…
            let raiz_nav = raiz.clone();
            let manejador_nav = app.handle().clone();
            let remoto = servidor_remoto(&raiz);
            let ventana = WebviewWindowBuilder::new(app, "principal", WebviewUrl::App("index.html".into()))
                .on_navigation(move |u| {
                    if u.host_str() == Some("elegir-servidor.local") {
                        let valor = u.query_pairs().find(|(k, _)| k == "url").map(|(_, v)| v.to_string()).unwrap_or_default();
                        let nueva = normalizar_url(&valor).filter(|x| !x.contains("127.0.0.1") && !x.contains("localhost"));
                        guardar_servidor(&raiz_nav, nueva.as_deref());
                        manejador_nav.restart();
                        #[allow(unreachable_code)]
                        return false;
                    }
                    true
                })
                .title("Punto de corte")
                .inner_size(1360.0, 860.0)
                .min_inner_size(900.0, 600.0)
                // La interfaz sabe que está en la app de escritorio (abre el acomodo en la misma ventana).
                .initialization_script("window.__PUNTO_CORTE_ESCRITORIO__ = true;")
                // Las descargas (SVG del acomodo, etc.) van a la carpeta Descargas.
                .on_download(|_, evento| {
                    if let DownloadEvent::Requested { url, destination } = evento {
                        let nombre = destination
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .filter(|n| !n.is_empty())
                            .or_else(|| url.path_segments().and_then(|mut s| s.next_back().map(|x| x.to_string())))
                            .unwrap_or_else(|| "archivo".into());
                        *destination = carpeta_descargas().join(nombre);
                    }
                    true
                })
                .build()?;

            // Servidor de otra computadora: no se enciende nada aquí, solo se abre el POS de allá.
            if let Some(url) = remoto {
                let ventana2 = ventana.clone();
                std::thread::spawn(move || {
                    let _ = ventana2.eval(&format!("window.mostrarEstado && mostrarEstado(`Conectando con el POS en {}…`)", escapar_js(&url)));
                    let limite = Instant::now() + Duration::from_secs(25);
                    loop {
                        if let Some(addr) = direccion(&url) {
                            if let Salud::Listo = salud_en(addr, 3000) {
                                if let Ok(u) = format!("{url}/app/").parse() {
                                    let _ = ventana2.navigate(u);
                                }
                                return;
                            }
                        }
                        if Instant::now() > limite {
                            let _ = ventana2.eval(&format!(
                                "window.mostrarError && mostrarError(`No se pudo conectar con el POS en <code>{}</code>.<br>Revisa que esa computadora esté prendida con el POS encendido y que Tailscale esté activo aquí y allá.<br><br><a href=\\\"?elegir=1&actual={}\\\">Elegir otro servidor</a> · <a href=\\\"https://elegir-servidor.local/?url={}\\\">Reintentar</a>`)",
                                escapar_js(&url),
                                escapar_js(&url),
                                escapar_js(&url)
                            ));
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(1500));
                    }
                });
                return Ok(());
            }

            let estado = app.state::<Servidor>();
            let encendido_por_mi = match salud(puerto) {
                Salud::Listo => false,
                Salud::Ocupado => {
                    let _ = ventana.eval(&format!(
                        "window.mostrarError && mostrarError(`El puerto {puerto} lo está usando otro programa.<br>Ciérralo, o cambia <code>PORT</code> en <code>pos/servidor/.env</code> y vuelve a abrir.`)"
                    ));
                    return Ok(());
                }
                Salud::Apagado => match encender(&raiz) {
                    Ok(hijo) => {
                        *estado.hijo.lock().unwrap() = Some(hijo);
                        true
                    }
                    Err(e) => {
                        let _ = ventana.eval(&format!(
                            "window.mostrarError && mostrarError(`No pude encender el POS: {}<br>¿Está instalado <code>fish</code>?`)",
                            escapar_js(&e.to_string())
                        ));
                        return Ok(());
                    }
                },
            };

            // Espera a que el servidor responda y entonces muestra el POS.
            let ventana2 = ventana.clone();
            let raiz2 = raiz.clone();
            let url2 = url_pos.clone();
            let manejador = app.handle().clone();
            std::thread::spawn(move || {
                let limite = Instant::now() + Duration::from_secs(90);
                loop {
                    if let Salud::Listo = salud(puerto) {
                        if let Ok(u) = url2.parse() {
                            let _ = ventana2.navigate(u);
                        }
                        return;
                    }
                    // Si el arranque terminó con error, se muestra el final del registro.
                    let terminado = encendido_por_mi
                        && manejador
                            .state::<Servidor>()
                            .hijo
                            .lock()
                            .unwrap()
                            .as_mut()
                            .map(|h| matches!(h.try_wait(), Ok(Some(_))))
                            .unwrap_or(false);
                    if terminado || Instant::now() > limite {
                        let registro = std::fs::read_to_string(raiz2.join("pos/registro-servidor.log")).unwrap_or_default();
                        let ultimas: Vec<&str> = registro.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect();
                        let _ = ventana2.eval(&format!(
                            "window.mostrarError && mostrarError(`El POS no arrancó. Últimas líneas de <code>pos/registro-servidor.log</code>:<br><br>{}`)",
                            escapar_js(&ultimas.join("<br>").replace('<', "&lt;").replace("&lt;br>", "<br>"))
                        ));
                        return;
                    }
                    let _ = ventana2.eval("window.mostrarEstado && mostrarEstado('Encendiendo la base de datos y el servidor…')");
                    std::thread::sleep(Duration::from_millis(500));
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Punto de corte")
        .run(|app, evento| {
            if let RunEvent::Exit = evento {
                apagar(&app.state::<Servidor>());
            }
        });
}

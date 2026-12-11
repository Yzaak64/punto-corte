//! Programas que el servidor ejecuta (Nestbolt, Tailscale, respaldos).
//! En Windows se abren sin ventana de consola: el POS corre en segundo plano y,
//! si no, cada llamada haría parpadear una ventana negra.

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[allow(dead_code)]
pub fn std_sin_ventana(c: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

pub fn tokio_sin_ventana(c: &mut tokio::process::Command) -> &mut tokio::process::Command {
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// El programa `tailscale`: en Windows, si no está en el PATH, el de la instalación normal.
pub fn tailscale() -> std::process::Command {
    #[cfg(windows)]
    {
        let normal = std::path::Path::new(r"C:\Program Files\Tailscale\tailscale.exe");
        let mut c = if normal.exists() { std::process::Command::new(normal) } else { std::process::Command::new("tailscale") };
        std_sin_ventana(&mut c);
        c
    }
    #[cfg(not(windows))]
    std::process::Command::new("tailscale")
}

/// Un script de la base de datos (respaldo, restaurar): `.fish` en Linux, `.ps1` en Windows.
pub fn script(carpeta: &std::path::Path, nombre: &str) -> tokio::process::Command {
    #[cfg(windows)]
    {
        let ps1 = carpeta.join("windows").join(nombre.replace(".fish", ".ps1"));
        let mut c = tokio::process::Command::new("powershell.exe");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(ps1);
        tokio_sin_ventana(&mut c);
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = tokio::process::Command::new("fish");
        c.arg(carpeta.join(nombre));
        c
    }
}

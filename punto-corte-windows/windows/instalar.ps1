# Instala Punto de corte en Windows (desde cero). Se puede volver a correr: lo que ya está hecho lo salta.
#   1. Revisa Tailscale (se instala aparte desde tailscale.com/download/windows)
#   2. Pregunta si esta computadora es el SERVIDOR o se conecta al servidor de otra
#   3. Servidor: PostgreSQL propio, base de datos con tu administrador (o los datos de otro servidor),
#      firewall y carpeta compartida (un aviso de administrador), arranque al iniciar sesión.
#      Cliente: guarda la IP del servidor y deja TraceDraw apuntando a su bandeja.
#   4. Accesos en el menú Inicio y el escritorio
. (Join-Path $PSScriptRoot 'base-datos.ps1')
$PG_URL = 'https://sbp.enterprisedb.com/getfile.jsp?fileid=1260827'   # PostgreSQL 17 (binarios x64 de EDB)
$TS_PAGINA = 'https://tailscale.com/download/windows'

function Pregunta([string]$texto, [bool]$si = $true) {
    $r = Read-Host "$texto $(if ($si) { '[S/n]' } else { '[s/N]' })"
    if (-not $r) { return $si }
    return ($r -match '^[sSyY]')
}

Write-Host "┌──────────────────────────────────────────────┐"
Write-Host "│   Punto de corte · instalación en Windows    │"
Write-Host "└──────────────────────────────────────────────┘"
Write-Host "Carpeta: $RAIZ"
if (-not [Environment]::Is64BitOperatingSystem) { Falla "Hace falta Windows de 64 bits." }
if ($RAIZ -like "$env:USERPROFILE\Downloads*" -or $RAIZ -like "$env:USERPROFILE\Descargas*") {
    Aviso "La carpeta está en Descargas. Los accesos quedan apuntando aquí: si después la mueves o limpias Descargas, deja de funcionar."
    if (-not (Pregunta "¿Seguir de todos modos? (lo mejor es moverla antes, por ejemplo a C:\PuntoCorte)" $false)) { exit 1 }
}
# Los archivos que vienen de internet quedan marcados; se desmarcan para que Windows no los bloquee.
Get-ChildItem $RAIZ -Recurse -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue

# ------------------------------------------------------------------ 1. Tailscale
Titulo "1/4 Tailscale (teléfono y otras computadoras)"
$ip = Ip-Tailscale
while (-not $ip) {
    if (-not (Tailscale-Exe)) {
        Write-Host "Tailscale no está instalado. Une esta computadora con las demás y con los teléfonos en una red privada."
    } else {
        Write-Host "Tailscale está instalado pero sin sesión (o apagado)."
    }
    Write-Host "  1. Descárgalo e instálalo desde: $TS_PAGINA"
    Write-Host "  2. Ábrelo (ícono junto al reloj) e inicia sesión con tu cuenta (o crea una gratis)."
    Write-Host "     Usa la MISMA cuenta en todas las computadoras y teléfonos del POS."
    $r = Read-Host "Enter = ya lo hice, revisar otra vez · A = abrir la página · N = seguir sin Tailscale"
    if ($r -match '^[aA]') { Start-Process $TS_PAGINA; continue }
    if ($r -match '^[nN]') { break }
    for ($i = 0; $i -lt 10 -and -not $ip; $i++) { $ip = Ip-Tailscale; if (-not $ip) { Start-Sleep -Seconds 1 } }
    if (-not $ip) { Aviso "Todavía no veo Tailscale conectado." }
}
if ($ip) { Bien "Tailscale conectado: esta computadora es $ip" } else { Aviso "Sin Tailscale: el POS solo funcionará en esta PC." }

# ------------------------------------------------------------------ 2. papel
Titulo "2/4 ¿Esta computadora es el servidor?"
Write-Host "El servidor es la computadora donde viven los datos del POS. Las demás computadoras y los"
Write-Host "teléfonos se conectan a ella por Tailscale, y solo pueden entrar mientras esté prendida."
if ($ip) { Write-Host "La IP de Tailscale de esta computadora es: $ip" }
Write-Host "  1 = Esta computadora será el servidor"
Write-Host "  2 = Me conecto al servidor de otra computadora"
$papel = ''
while (-not $papel) {
    $r = Read-Host "Elige 1 o 2"
    if ($r -eq '1') { $papel = 'servidor' } elseif ($r -eq '2') { $papel = 'cliente' }
}
$conf = Join-Path $RAIZ 'servidor.conf'
$inicio = Join-Path ([Environment]::GetFolderPath('Startup')) 'Punto de corte (servidor).lnk'
$remoto = ''
$arranque = $false

if ($papel -eq 'servidor') {
    Remove-Item $conf -Force -ErrorAction SilentlyContinue
    $traer = ''
    if (Pregunta "¿Traer los datos de otro servidor (por ejemplo, la computadora que usabas antes)?" $false) {
        $traer = Read-Host "IP de Tailscale de ese servidor"
    }

    # ---------------------------------------------- PostgreSQL
    Titulo "3/4 Base de datos (PostgreSQL)"
    if (-not (Test-Path (Join-Path $PG_BIN 'pg_ctl.exe'))) {
        $zip = Join-Path $env:TEMP 'postgresql-windows-x64-binaries.zip'
        $propio = Get-ChildItem $BD_DIR -Filter 'postgresql-*-windows-x64-binaries.zip' -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($propio) {
            $zip = $propio.FullName
        } else {
            Write-Host "Descargando PostgreSQL (unos 300 MB, solo la primera vez)…"
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            $ProgressPreference = 'SilentlyContinue'
            try { Invoke-WebRequest -Uri $PG_URL -OutFile $zip -UseBasicParsing }
            catch {
                Falla "No se pudo descargar PostgreSQL. Descarga a mano «Windows x86-64» de la versión 17 en https://www.enterprisedb.com/download-postgresql-binaries, pon el .zip en la carpeta base-datos y vuelve a correr Instalar."
            }
        }
        Write-Host "Descomprimiendo…"
        $tar = Join-Path $env:SystemRoot 'System32\tar.exe'
        if (Test-Path $tar) {
            & $tar -xf $zip -C $BD_DIR --exclude 'pgsql/pgAdmin 4' --exclude 'pgsql/StackBuilder' --exclude 'pgsql/symbols' --exclude 'pgsql/doc'
        } else {
            Expand-Archive -Path $zip -DestinationPath $BD_DIR -Force
        }
        if (-not $propio) { Remove-Item $zip -Force -ErrorAction SilentlyContinue }
        if (-not (Test-Path (Join-Path $PG_BIN 'pg_ctl.exe'))) { Falla "El .zip de PostgreSQL no trae pgsql\bin. Revisa que sea el de «binaries»." }
    }
    & (Join-Path $PG_BIN 'pg_ctl.exe') --version *> $null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "PostgreSQL necesita «Microsoft Visual C++». Instalándolo…"
        $vc = Join-Path $env:TEMP 'vc_redist.x64.exe'
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest -Uri 'https://aka.ms/vs/17/release/vc_redist.x64.exe' -OutFile $vc -UseBasicParsing
        Start-Process $vc -ArgumentList '/install', '/quiet', '/norestart' -Verb RunAs -Wait
    }

    # Administrador del POS (solo en una base nueva y si no se traen datos).
    $nueva = -not (Test-Path (Join-Path $BD_DATOS 'PG_VERSION'))
    if ($nueva -and -not $traer) {
        Write-Host "Cuenta del administrador del POS (con ella entras la primera vez):"
        $env:POS_ADMIN_NOMBRE = Read-Host "  Nombre"
        $env:POS_ADMIN_CORREO = Read-Host "  Correo"
        while ($true) {
            $a = [Runtime.InteropServices.Marshal]::PtrToStringAuto([Runtime.InteropServices.Marshal]::SecureStringToBSTR((Read-Host "  Contraseña (mínimo 8)" -AsSecureString)))
            $b = [Runtime.InteropServices.Marshal]::PtrToStringAuto([Runtime.InteropServices.Marshal]::SecureStringToBSTR((Read-Host "  Repite la contraseña" -AsSecureString)))
            if ($a -eq $b -and $a.Length -ge 8) { break }
            Aviso "No coinciden o es muy corta."
        }
        $env:POS_ADMIN_CLAVE = $a
    } elseif ($traer) {
        # Los usuarios vendrán del otro servidor: el administrador temporal no se muestra.
        $env:POS_ADMIN_CLAVE = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 16 | ForEach-Object { [char]$_ })
    }
    Preparar-Bd
    Remove-Item Env:POS_ADMIN_CLAVE -ErrorAction SilentlyContinue
    Escribir-Env
    if ($traer) {
        & (Join-Path $PSScriptRoot 'traer-datos.ps1') -Ip $traer
    }
    Bien "Base de datos lista"

    # ---------------------------------------------- red (administrador)
    Titulo "4/4 Firewall, carpeta compartida y accesos"
    Write-Host "La carpeta del POS (bandeja de TraceDraw, diseños, imágenes) se puede abrir y modificar desde"
    Write-Host "otras computadoras o el teléfono, solo por Tailscale."
    $compartir = Pregunta "¿Compartir la carpeta?"
    Write-Host "Windows va a pedir permiso de administrador (firewall$(if ($compartir) { ' y carpeta compartida' }))."
    $argumentos = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $PSScriptRoot 'configurar-red.ps1')`"",
        '-Raiz', "`"$RAIZ`"", '-Puerto', (Puerto-Pos), '-Dueno', "`"$env:USERDOMAIN\$env:USERNAME`"")
    if ($compartir) { $argumentos += '-Compartir' }
    try {
        Start-Process powershell.exe -Verb RunAs -Wait -ArgumentList $argumentos
        Escribir-Env
        Bien "Red configurada"
    } catch {
        Aviso "No se dio el permiso: el POS funciona en esta PC; para los demás vuelve a correr Instalar."
    }
    $arranque = Pregunta "¿Que el POS se encienda solo al iniciar sesión? (necesario para que los demás se conecten)"
} else {
    # ---------------------------------------------- cliente
    Titulo "3/4 Servidor al que se conecta esta computadora"
    while ($true) {
        $r = (Read-Host "IP de Tailscale del servidor (la ves en su POS › Configuración › Celular)").Trim().TrimEnd('/')
        $r = $r -replace '^https?://', ''
        $remoto = if ($r -match ':\d+$') { "http://$r" } else { "http://${r}:3000" }
        try {
            if ((Invoke-WebRequest -Uri "$remoto/api/health" -UseBasicParsing -TimeoutSec 8).StatusCode -eq 200) { Bien "El POS de $remoto contesta"; break }
        } catch { }
        Aviso "No contesta $remoto (¿prendido, con el POS encendido y Tailscale activo allá y aquí?)."
        if (Pregunta "¿Guardarlo de todos modos?" $false) { break }
    }
    Escribir-Utf8 $conf "# Servidor del POS que usa esta computadora (sin este archivo = esta misma)`nSERVIDOR=$remoto`n"
    Remove-Item $inicio -Force -ErrorAction SilentlyContinue

    Titulo "4/4 TraceDraw: bandeja del servidor"
    Write-Host "Para que TraceDraw mande al POS del servidor se usa su carpeta compartida (usuario «puntocorte»)."
    if (Pregunta "¿Configurarlo ahora?") {
        $host_ = ($remoto -replace '^https?://', '') -replace ':\d+$', ''
        $sc = Read-Host "Clave del usuario «puntocorte» del servidor (su POS › Configuración › Celular)" -AsSecureString
        $c = [Runtime.InteropServices.Marshal]::PtrToStringAuto([Runtime.InteropServices.Marshal]::SecureStringToBSTR($sc))
        # Windows recuerda la clave para esa computadora (Administrador de credenciales).
        & cmdkey.exe "/add:$host_" "/user:$host_\puntocorte" "/pass:$c" | Out-Null
        $bandeja = "\\$host_\PuntoCorte\bandeja"
        if (Test-Path $bandeja) {
            Poner-BandejaPanel $bandeja
            Escribir-Utf8 $conf "# Servidor del POS que usa esta computadora (sin este archivo = esta misma)`nSERVIDOR=$remoto`nBANDEJA=$bandeja`n"
            Bien "TraceDraw de esta PC usará la bandeja $bandeja"
        } else {
            Aviso "No pude abrir $bandeja. Revisa la clave y que el servidor comparta la carpeta; en el panel puedes escribir la ruta a mano."
        }
    }
}

# ------------------------------------------------------------------ accesos
$icono = Join-Path $PSScriptRoot 'punto-corte.ico'
$shell = New-Object -ComObject WScript.Shell
function Acceso([string]$ruta, [string]$script, [string]$extra = '', [bool]$oculto = $true) {
    $l = $shell.CreateShortcut($ruta)
    $l.TargetPath = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
    $l.Arguments = "-NoProfile -ExecutionPolicy Bypass $(if ($oculto) { '-WindowStyle Hidden ' })-File `"$(Join-Path $PSScriptRoot $script)`" $extra"
    $l.WorkingDirectory = $RAIZ
    if ($oculto) { $l.WindowStyle = 7 }
    if (Test-Path $icono) { $l.IconLocation = $icono }
    $l.Description = 'Punto de corte'
    $l.Save()
}
$programas = [Environment]::GetFolderPath('Programs')
Acceso (Join-Path $programas 'Punto de corte.lnk') 'abrir.ps1'
Acceso (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Punto de corte.lnk') 'abrir.ps1'
Acceso (Join-Path $programas 'Punto de corte - Elegir servidor.lnk') 'elegir-servidor.ps1' '' $false
if ($arranque) {
    Acceso $inicio 'iniciar.ps1' '-Vigilar'
    Bien "Se enciende solo al iniciar sesión en Windows"
} elseif ($papel -eq 'servidor') {
    Remove-Item $inicio -ErrorAction SilentlyContinue
}
Bien "«Punto de corte» en el menú Inicio y en el escritorio"

# ------------------------------------------------------------------ resumen
if ($papel -eq 'servidor') {
    # La base se apaga aquí y la enciende la vigilancia (sin ventana): si se quedara colgada de esta
    # ventana, se apagaría al cerrarla.
    Apagar-Bd
}
& (Join-Path $PSScriptRoot 'abrir.ps1')
Write-Host ""
Write-Host "══════════════════════ LISTO ══════════════════════" -ForegroundColor Green
Write-Host "Abrir el POS: «Punto de corte» en el menú Inicio o el escritorio."
if ($papel -eq 'cliente') {
    Write-Host "Esta computadora usa el POS de $remoto (para cambiarlo: «Punto de corte - Elegir servidor»)."
    exit 0
}
$pa = Join-Path $BD_DIR 'primer-acceso.txt'
if (Test-Path $pa) { Get-Content $pa | ForEach-Object { "  $_" }; Write-Host "  (Cámbiala en el POS: Usuarios.)" }
$puerto = Puerto-Pos
$ip = Ip-Tailscale
if ($ip) {
    Write-Host ""
    Write-Host "Esta computadora es el SERVIDOR: $ip  (los demás se conectan a http://${ip}:$puerto)"
    Write-Host "Teléfono (Android):"
    Write-Host "  1. Instala Tailscale (Play Store) y entra con la MISMA cuenta. Déjalo en «Activo»."
    Write-Host "  2. Con el POS encendido, abre en el navegador del teléfono: http://${ip}:$puerto/app/punto-corte.apk"
    Write-Host "  3. Abre «Punto de corte» y escribe: http://${ip}:$puerto"
    Write-Host "Otra computadora: instala Punto de corte ahí y elige «Me conecto al servidor de otra computadora»."
}
$c = Leer-Conf $COMPARTIR
if ($c['COMPARTIDA']) {
    Write-Host ""
    Write-Host "Carpeta compartida: \\$(if ($ip) { $ip } else { '100.x.x.x' })\PuntoCorte   usuario: $($c['USUARIO'])   clave: $($c['CLAVE'])"
}
Write-Host ""
Write-Host "TraceDraw (en esta PC): carga juntos tracedraw-scripts\panel\PosLaser.bas y frmPOS.frm y corre la macro PanelPOS."

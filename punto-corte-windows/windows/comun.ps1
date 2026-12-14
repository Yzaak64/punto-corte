# Valores y funciones que comparten los scripts de Windows de Punto de corte. No se ejecuta solo.
# 'Continue': en Windows PowerShell 5.1, con 'Stop' cualquier aviso de un programa (psql, pg_ctl) corta el script.
$ErrorActionPreference = 'Continue'
$script:RAIZ = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$script:BD_DIR = Join-Path $RAIZ 'base-datos'
$script:BD_DATOS = Join-Path $BD_DIR 'datos'
$script:PG_DIR = Join-Path $BD_DIR 'pgsql'
$script:PG_BIN = Join-Path $PG_DIR 'bin'
$script:BD_NOMBRE = 'pos_laser'
$script:BD_USUARIO = 'punto_corte'
$script:BD_PUERTO = 5433
if (Test-Path (Join-Path $BD_DIR 'puerto.txt')) { $script:BD_PUERTO = [int]((Get-Content (Join-Path $BD_DIR 'puerto.txt') -Raw).Trim()) }
$script:SERV = Join-Path $RAIZ 'pos\servidor'
$script:SERVER_EXE = Join-Path $SERV 'bin\server.exe'
$script:ENV_FILE = Join-Path $SERV '.env'
$script:ARCHIVOS = Join-Path $RAIZ 'archivos'
$script:COMPARTIR = Join-Path $RAIZ 'compartir.conf'
$env:PGCLIENTENCODING = 'UTF8'

function Escribir-Utf8([string]$ruta, [string]$texto) {
    # Sin BOM: el servidor y PostgreSQL leen estos archivos.
    [IO.File]::WriteAllText($ruta, $texto, (New-Object Text.UTF8Encoding $false))
}

function Bien([string]$t) { Write-Host "✓ $t" -ForegroundColor Green }
function Aviso([string]$t) { Write-Host "! $t" -ForegroundColor Yellow }
function Titulo([string]$t) { Write-Host ""; Write-Host "== $t" -ForegroundColor Cyan }
function Pregunta-SiNo([string]$texto, [bool]$si = $false) {
    $r = Read-Host "$texto $(if ($si) { '[S/n]' } else { '[s/N]' })"
    if (-not $r) { return $si }
    return ($r -match '^[sSyY]')
}
function Falla([string]$t) { Write-Host "✗ $t" -ForegroundColor Red; throw $t }

# Clave de la base (se crea al instalar; vive solo en esta computadora).
function Clave-Bd {
    $f = Join-Path $BD_DIR 'clave.txt'
    if (-not (Test-Path $f)) {
        $c = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 32 | ForEach-Object { [char]$_ })
        Escribir-Utf8 $f $c
    }
    return (Get-Content $f -Raw).Trim()
}

function Usar-ClaveBd { $env:PGPASSWORD = Clave-Bd }

# psql contra la base del POS. Otra base: Psql -d postgres … (la última -d manda).
function Psql {
    Usar-ClaveBd
    & (Join-Path $PG_BIN 'psql.exe') -h 127.0.0.1 -p $BD_PUERTO -U $BD_USUARIO -d $BD_NOMBRE @args
}

function Bd-Corriendo {
    if (-not (Test-Path (Join-Path $BD_DATOS 'PG_VERSION'))) { return $false }
    & (Join-Path $PG_BIN 'pg_ctl.exe') -D $BD_DATOS status *> $null
    return ($LASTEXITCODE -eq 0)
}

function Encender-Bd {
    if (Bd-Corriendo) { return }
    Asegurar-PuertoBd
    $log = Join-Path $BD_DIR 'registro.log'
    # Sin redirigir la salida: PostgreSQL se queda corriendo y heredaría esa salida, y el script
    # se quedaría esperando para siempre a que se cerrara.
    $si = New-Object Diagnostics.ProcessStartInfo
    $si.FileName = Join-Path $PG_BIN 'pg_ctl.exe'
    $si.Arguments = "-D `"$BD_DATOS`" -l `"$log`" -w -t 60 start"
    $si.UseShellExecute = $false
    $si.CreateNoWindow = $true
    $p = [Diagnostics.Process]::Start($si)
    $p.WaitForExit()
    if ($p.ExitCode -ne 0) {
        $quien = Quien-UsaPuerto $BD_PUERTO
        if ($quien) { Falla "La base no encendió: el puerto $BD_PUERTO lo tiene $quien. Revisa $log" }
        Falla "La base no encendió. Revisa $log"
    }
}

function Apagar-Bd {
    if (Bd-Corriendo) { & (Join-Path $PG_BIN 'pg_ctl.exe') -D $BD_DATOS -m fast -w stop *> $null }
}

function Url-Bd { "postgres://${BD_USUARIO}:$(Clave-Bd)@127.0.0.1:$BD_PUERTO/$BD_NOMBRE" }

function Leer-Conf([string]$ruta) {
    $d = @{}
    if (Test-Path $ruta) {
        foreach ($l in Get-Content $ruta -Encoding UTF8) {
            if ($l -match '^\s*([A-Za-z_][A-Za-z0-9_]*)=(.*)$') { $d[$Matches[1]] = $Matches[2] }
        }
    }
    return $d
}

function Tailscale-Exe {
    $normal = Join-Path $env:ProgramFiles 'Tailscale\tailscale.exe'
    if (Test-Path $normal) { return $normal }
    $c = Get-Command tailscale.exe -ErrorAction SilentlyContinue
    if ($c) { return $c.Source }
    return $null
}

function Ip-Tailscale {
    $t = Tailscale-Exe
    if (-not $t) { return '' }
    $ip = (& $t ip -4 2>$null | Select-Object -First 1)
    if ($ip -match '^\d+\.\d+\.\d+\.\d+$') { return $ip }
    return ''
}

function Servidor-Corriendo {
    $p = Get-Process server -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $SERVER_EXE }
    return [bool]$p
}

function Puerto-Pos {
    $e = Leer-Conf $ENV_FILE
    if ($e['PORT']) { return [int]$e['PORT'] }
    return 3000
}

# Pone en el panel de TraceDraw de esta carpeta la bandeja del POS (local o la del servidor).
function Poner-BandejaPanel([string]$bandeja) {
    foreach ($bas in Get-ChildItem (Join-Path $RAIZ 'tracedraw-scripts\panel') -Filter '*.bas' -ErrorAction SilentlyContinue) {
        $t = [IO.File]::ReadAllText($bas.FullName)
        $n = [regex]::Replace($t, '(?m)^Public Const BANDEJA_POR_DEFECTO As String = .*$', "Public Const BANDEJA_POR_DEFECTO As String = `"$bandeja`"`r")
        if ($n -ne $t) { Escribir-Utf8 $bas.FullName $n }
    }
}

# ------------------------------------------------------------------ puertos y otras copias
# Una instalación vieja de Punto de corte en otra carpeta (por ejemplo en Descargas) que se quedó
# encendida, o que se enciende sola al iniciar sesión, ocupa el mismo puerto de la base (5433) o del
# POS (3000) y esta ya no enciende. Estas funciones la encuentran y la apagan.

# Procesos que escuchan en un puerto TCP de esta computadora.
function Pids-EnPuerto([int]$puerto) {
    $pids = @()
    try {
        $pids = @(Get-NetTCPConnection -LocalPort $puerto -State Listen -ErrorAction Stop | Select-Object -ExpandProperty OwningProcess)
    } catch {
        # Sin Get-NetTCPConnection: netstat (en español el estado dice ESCUCHANDO).
        foreach ($l in (netstat.exe -ano -p tcp 2>$null)) {
            if ($l -match "^\s*TCP\s+\S+:$puerto\s+\S+:0\s+\S+\s+(\d+)\s*$") { $pids += [int]$Matches[1] }
        }
    }
    return @($pids | Where-Object { $_ -gt 0 } | Select-Object -Unique)
}

function Ruta-DeProceso([int]$id) {
    $p = Get-CimInstance Win32_Process -Filter "ProcessId = $id" -ErrorAction SilentlyContinue
    if ($p -and $p.ExecutablePath) { return $p.ExecutablePath }
    $g = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($g -and $g.Path) { return $g.Path }
    return ''
}

function Quien-UsaPuerto([int]$puerto) {
    $r = @()
    foreach ($id in (Pids-EnPuerto $puerto)) {
        $ruta = Ruta-DeProceso $id
        $r += $(if ($ruta) { "$ruta (proceso $id)" } else { "el proceso $id" })
    }
    return ($r -join ', ')
}

function Es-DeEstaCarpeta([string]$ruta) {
    return $ruta -and $ruta.StartsWith($RAIZ + '\', [StringComparison]::OrdinalIgnoreCase)
}

# Carpeta raíz de otra copia del POS a partir de la ruta de uno de sus programas, o ''.
function Raiz-DeOtraCopia([string]$ruta) {
    if (-not $ruta -or (Es-DeEstaCarpeta $ruta)) { return '' }
    foreach ($fin in @('\base-datos\pgsql\bin\', '\pos\servidor\bin\', '\windows\')) {
        $i = $ruta.IndexOf($fin, [StringComparison]::OrdinalIgnoreCase)
        if ($i -gt 0) {
            $r = $ruta.Substring(0, $i)
            if (Test-Path (Join-Path $r 'windows\comun.ps1')) { return $r }
        }
    }
    return ''
}

# Quita los accesos de «Inicio» de Windows (los que encienden el POS al iniciar sesión) que apuntan a
# otra carpeta: si no, la copia vieja vuelve a encenderse en cada inicio de sesión.
function Quitar-ArranqueDeOtrasCopias {
    $carpeta = [Environment]::GetFolderPath('Startup')
    $shell = New-Object -ComObject WScript.Shell
    foreach ($lnk in Get-ChildItem $carpeta -Filter '*.lnk' -ErrorAction SilentlyContinue) {
        $a = $shell.CreateShortcut($lnk.FullName)
        $args_ = "$($a.Arguments)"
        if ($args_ -like '*iniciar.ps1*' -and $args_.IndexOf((Join-Path $RAIZ 'windows\iniciar.ps1'), [StringComparison]::OrdinalIgnoreCase) -lt 0) {
            Remove-Item $lnk.FullName -Force -ErrorAction SilentlyContinue
            Aviso "Quité el arranque automático de otra copia del POS ($($lnk.Name))."
        }
    }
}

# Apaga lo que esté encendido de OTRAS copias del POS (vigilancia, servidor y base de datos).
# Devuelve las carpetas de esas copias.
function Apagar-OtrasCopias {
    $copias = @{}
    # 1. Su vigilancia primero (si no, las vuelve a encender en 30 s).
    Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandLine -and $_.CommandLine -like '*iniciar.ps1*-Vigilar*' -and $_.CommandLine.IndexOf((Join-Path $RAIZ 'windows\iniciar.ps1'), [StringComparison]::OrdinalIgnoreCase) -lt 0 } |
        ForEach-Object {
            if ($_.CommandLine -match '-File\s+"?([^"]+?)\\windows\\iniciar\.ps1') { $copias[$Matches[1]] = 1 }
            Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue
        }
    # 2. Su servidor.
    Get-Process server -ErrorAction SilentlyContinue | ForEach-Object {
        $r = Raiz-DeOtraCopia $_.Path
        if ($r) { $copias[$r] = 1; Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
    }
    # 3. Su base de datos: se apaga con su propio pg_ctl (limpio, sin perder nada).
    Get-Process postgres -ErrorAction SilentlyContinue | ForEach-Object {
        $r = Raiz-DeOtraCopia $_.Path
        if ($r) { $copias[$r] = 1 }
    }
    foreach ($r in @($copias.Keys)) {
        $ctl = Join-Path $r 'base-datos\pgsql\bin\pg_ctl.exe'
        $datos = Join-Path $r 'base-datos\datos'
        if ((Test-Path $ctl) -and (Test-Path (Join-Path $datos 'postmaster.pid'))) {
            & $ctl -D $datos -m fast -w -t 30 stop *> $null
        }
        Get-Process postgres -ErrorAction SilentlyContinue | Where-Object { (Raiz-DeOtraCopia $_.Path) -eq $r } |
            Stop-Process -Force -ErrorAction SilentlyContinue
        Aviso "Apagué otra copia del POS que estaba encendida: $r"
    }
    if ($copias.Count -gt 0) { Start-Sleep -Seconds 2 }
    Quitar-ArranqueDeOtrasCopias
    return @($copias.Keys)
}

# Cambia el puerto de la base (puerto.txt y la configuración de PostgreSQL si ya existe).
function Cambiar-PuertoBd([int]$nuevo) {
    Escribir-Utf8 (Join-Path $BD_DIR 'puerto.txt') "$nuevo"
    $script:BD_PUERTO = $nuevo
    $conf = Join-Path $BD_DATOS 'postgresql.conf'
    if (Test-Path $conf) {
        $l = @(Get-Content $conf | Where-Object { $_ -notmatch '^\s*port\s*=' })
        $l += "port = $nuevo"
        Set-Content -Path $conf -Value $l -Encoding ASCII
    }
}

# Antes de encender la base: que su puerto esté libre. Si lo tiene otra copia del POS, se apaga;
# si lo tiene otro programa, la base se cambia al siguiente puerto libre (y el .env lo toma solo).
function Asegurar-PuertoBd {
    if (-not (Pids-EnPuerto $BD_PUERTO)) { return }
    Apagar-OtrasCopias | Out-Null
    if (-not (Pids-EnPuerto $BD_PUERTO)) { return }
    # Un PostgreSQL de esta misma carpeta que quedó suelto (sin su archivo postmaster.pid).
    foreach ($id in (Pids-EnPuerto $BD_PUERTO)) {
        if (Es-DeEstaCarpeta (Ruta-DeProceso $id)) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
    }
    Start-Sleep -Seconds 1
    if (-not (Pids-EnPuerto $BD_PUERTO)) { return }
    $quien = Quien-UsaPuerto $BD_PUERTO
    $nuevo = $BD_PUERTO + 1
    while ((Pids-EnPuerto $nuevo) -and $nuevo -lt $BD_PUERTO + 100) { $nuevo++ }
    Aviso "El puerto $BD_PUERTO lo usa otro programa ($quien). La base usará el puerto $nuevo."
    Cambiar-PuertoBd $nuevo
}

# Antes de encender el servidor: si su puerto lo tiene otra copia del POS, se apaga.
function Asegurar-PuertoPos {
    $p = Puerto-Pos
    $ids = Pids-EnPuerto $p
    if (-not $ids) { return $true }
    foreach ($id in $ids) { if ((Ruta-DeProceso $id) -eq $SERVER_EXE) { return $true } }
    Apagar-OtrasCopias | Out-Null
    if (-not (Pids-EnPuerto $p)) { return $true }
    Aviso "El puerto $p del POS lo usa otro programa ($(Quien-UsaPuerto $p)). Cámbialo en pos\servidor\.env (PORT=) o cierra ese programa."
    return $false
}

# Acceso directo de Windows a un script de esta carpeta (oculto = sin ventana).
function Crear-Acceso([string]$ruta, [string]$script, [string]$extra = '', [bool]$oculto = $true) {
    $icono = Join-Path $PSScriptRoot 'punto-corte.ico'
    $shell = New-Object -ComObject WScript.Shell
    $l = $shell.CreateShortcut($ruta)
    $l.TargetPath = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
    $l.Arguments = "-NoProfile -ExecutionPolicy Bypass $(if ($oculto) { '-WindowStyle Hidden ' })-File `"$(Join-Path $PSScriptRoot $script)`" $extra"
    $l.WorkingDirectory = $RAIZ
    if ($oculto) { $l.WindowStyle = 7 }
    if (Test-Path $icono) { $l.IconLocation = $icono }
    $l.Description = 'Punto de corte'
    $l.Save()
}

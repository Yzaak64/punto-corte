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
    if ($p.ExitCode -ne 0) { Falla "La base no encendió. Revisa $log (¿el puerto $BD_PUERTO está ocupado? cámbialo en base-datos\puerto.txt)" }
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

# Prepara la base de datos del POS: la crea la primera vez, la enciende y aplica los cambios
# de cada versión. Se puede correr las veces que sea. No se ejecuta solo (lo usan iniciar e instalar).
. (Join-Path $PSScriptRoot 'comun.ps1')

function Preparar-Bd {
    if (-not (Test-Path (Join-Path $PG_BIN 'pg_ctl.exe'))) {
        Falla "Falta PostgreSQL en base-datos\pgsql. Corre «Instalar.cmd»."
    }
    # 1. Crear la base la primera vez (solo acepta conexiones de esta computadora, con clave).
    if (-not (Test-Path (Join-Path $BD_DATOS 'PG_VERSION'))) {
        Write-Host "• Creando la base de datos por primera vez…"
        $pw = Join-Path $env:TEMP "pc-clave-$PID.txt"
        Escribir-Utf8 $pw (Clave-Bd)
        $initlog = Join-Path $BD_DIR 'initdb.log'
        & (Join-Path $PG_BIN 'initdb.exe') -D $BD_DATOS -U $BD_USUARIO "--pwfile=$pw" -A scram-sha-256 -E UTF8 --locale=C *> $initlog
        $ok = ($LASTEXITCODE -eq 0)
        Remove-Item $pw -Force -ErrorAction SilentlyContinue
        if (-not $ok) { Falla "No se pudo crear la base. Revisa base-datos\initdb.log" }
        Add-Content -Path (Join-Path $BD_DATOS 'postgresql.conf') -Encoding ASCII -Value "listen_addresses = '127.0.0.1'", "port = $BD_PUERTO"
    }
    # 2. Encender
    Encender-Bd
    # 3. Tablas
    $existe = Psql -d postgres -qAtc "SELECT 1 FROM pg_database WHERE datname = '$BD_NOMBRE'"
    if ("$existe".Trim() -ne '1') {
        Psql -d postgres -qc "CREATE DATABASE $BD_NOMBRE" | Out-Null
        if ($LASTEXITCODE -ne 0) { Falla "No se pudo crear la base $BD_NOMBRE" }
    }
    $esquema = Join-Path $BD_DIR 'esquema'
    $log = Join-Path $BD_DIR 'esquema.log'
    $tickets = Psql -qAtc "SELECT to_regclass('public.tickets')"
    if (-not "$tickets".Trim()) {
        Write-Host "• Creando las tablas…"
        $base = Join-Path $esquema '000_base.sql'
        Psql -q -v ON_ERROR_STOP=1 -f $base *> $log
        if ($LASTEXITCODE -ne 0) { Falla "No se pudieron crear las tablas. Revisa base-datos\esquema.log" }
    }
    # Antes de aplicar cambios de una versión nueva, un respaldo de cómo estaba.
    $cambios = Get-ChildItem $esquema -Filter '*.sql' | Where-Object { $_.Name -ne '000_base.sql' } | Sort-Object Name
    $version = ($cambios | Select-Object -Last 1).Name.Substring(0, 3)
    $vf = Join-Path $BD_DIR 'version-esquema.txt'
    $actual = if (Test-Path $vf) { (Get-Content $vf -Raw).Trim() } else { '' }
    if ($actual -ne $version) {
        $hay = Psql -qAtc "SELECT count(*) FROM tickets"
        if ([int]("0" + "$hay".Trim()) -gt 0) {
            Write-Host "• Versión nueva: respaldo de la base antes de actualizarla…"
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $BD_DIR 'windows\respaldo-auto.ps1') antes-de-actualizar | Out-Null
        }
    }
    # Los cambios se aplican siempre: solo agregan lo que falte.
    Remove-Item $log -ErrorAction SilentlyContinue
    foreach ($c in $cambios) {
        Psql -q -v ON_ERROR_STOP=1 -f $c.FullName *>> $log
        if ($LASTEXITCODE -ne 0) { Falla "No se pudo actualizar la base ($($c.Name)). Revisa base-datos\esquema.log" }
    }
    Escribir-Utf8 $vf $version
    # 4. Primer usuario (solo si no hay ninguno). Lo pide instalar.ps1 ($env:POS_ADMIN_*); si no,
    #    se crea con una contraseña al azar que se muestra y se guarda en base-datos\primer-acceso.txt.
    $usuarios = Psql -qAtc "SELECT count(*) FROM usuarios"
    if ("$usuarios".Trim() -eq '0') {
        $nombre = if ($env:POS_ADMIN_NOMBRE) { $env:POS_ADMIN_NOMBRE } else { 'Administrador' }
        $correo = if ($env:POS_ADMIN_CORREO) { $env:POS_ADMIN_CORREO } else { 'admin@taller.local' }
        $clave = if ($env:POS_ADMIN_CLAVE) { $env:POS_ADMIN_CLAVE } else { -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 12 | ForEach-Object { [char]$_ }) }
        $sql = "INSERT INTO usuarios (nombre, email, password_hash, rol) VALUES ('$($nombre.Replace("'", "''"))', '$($correo.Replace("'", "''"))', '$($clave.Replace("'", "''"))', 'admin')"
        $tmp = Join-Path $env:TEMP "pc-admin-$PID.sql"
        Escribir-Utf8 $tmp $sql
        Psql -q -f $tmp | Out-Null
        Remove-Item $tmp -Force -ErrorAction SilentlyContinue
        if (-not $env:POS_ADMIN_CLAVE) {
            Escribir-Utf8 (Join-Path $BD_DIR 'primer-acceso.txt') "Primer acceso al POS`r`nCorreo:     $correo`r`nContraseña: $clave`r`n"
            Write-Host ""
            Write-Host "  Usuario creado para entrar al POS" -ForegroundColor Yellow
            Write-Host "  Correo:     $correo" -ForegroundColor Yellow
            Write-Host "  Contraseña: $clave" -ForegroundColor Yellow
            Write-Host "  (guardado en base-datos\primer-acceso.txt; cámbiala en el POS › Usuarios)" -ForegroundColor Yellow
            Write-Host ""
        }
    }
}

# Escribe la configuración del servidor (.env) con las rutas de esta carpeta.
function Escribir-Env {
    $viejo = Leer-Conf $ENV_FILE
    $secreto = $viejo['JWT_SECRET']
    if (-not $secreto) { $secreto = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 48 | ForEach-Object { [char]$_ }) }
    $puerto = if ($viejo['PORT']) { $viejo['PORT'] } else { '3000' }
    $red = if ($viejo['BIND_ADDR']) { $viejo['BIND_ADDR'] } else { '127.0.0.1' }
    $ts = if ($viejo['ESCUCHAR_TAILSCALE']) { $viejo['ESCUCHAR_TAILSCALE'] } else { 'si' }
    $ip = ''
    if ($ts -ne 'no') { $ip = Ip-Tailscale }
    New-Item -ItemType Directory -Force -Path (Join-Path $ARCHIVOS 'bandeja'), (Join-Path $ARCHIVOS 'tickets') | Out-Null
    $c = Leer-Conf $COMPARTIR
    $lineas = @(
        "# Lo genera windows\iniciar.ps1. Puedes cambiar PORT, BIND_ADDR y ESCUCHAR_TAILSCALE (si/no).",
        "DATABASE_URL=$(Url-Bd)",
        "PORT=$puerto",
        "BIND_ADDR=$red",
        "JWT_SECRET=$secreto",
        "STORAGE_DIR=$ARCHIVOS",
        "BANDEJA_DIR=$(Join-Path $ARCHIVOS 'bandeja')",
        "MAX_UPLOAD_MB=100",
        "NESTBOLT_BIN=$(Join-Path $RAIZ 'nestbolt\bin\nestbolt.exe')",
        "UI_DIR=$(Join-Path $RAIZ 'pos\pos-laser-v2')",
        "BD_DIR=$BD_DIR",
        "ESCUCHAR_TAILSCALE=$ts",
        "TAILSCALE_IP=$ip",
        "COMPARTIDA=$($c['COMPARTIDA'])",
        "COMPARTIDA_USUARIO=$($c['USUARIO'])",
        "COMPARTIDA_CLAVE=$($c['CLAVE'])"
    )
    Escribir-Utf8 $ENV_FILE (($lineas -join "`n") + "`n")
    # El panel de TraceDraw apunta a la bandeja de esta carpeta.
    Poner-BandejaPanel ((Join-Path $ARCHIVOS 'bandeja').Replace('\', '/'))
}

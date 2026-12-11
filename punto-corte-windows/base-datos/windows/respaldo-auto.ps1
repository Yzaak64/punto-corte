# Respaldo por capas de la base del POS (y copia de la carpeta archivos).
#   respaldo-auto.ps1                       automático: diario; domingo también semanal; día 1 mensual; 1 de enero anual
#   respaldo-auto.ps1 manual                un respaldo «manual» (botón Respaldar ahora del POS)
#   respaldo-auto.ps1 antes-de-actualizar
# Cuántos se guardan: diario 7, semanal 5, mensual 12, anual todos, manual 10, antes-de-* 3.
# Cada respaldo se comprueba restaurándolo en una base temporal. Si hay una memoria USB o disco con
# una carpeta «punto-corte-respaldos» en la raíz, se copian ahí también.
param([string]$Modo = 'auto')
. (Join-Path $PSScriptRoot '..\..\windows\comun.ps1')
$R = Join-Path $BD_DIR 'respaldos'
New-Item -ItemType Directory -Force -Path $R | Out-Null
$fecha = (Get-Date).ToString('yyyy-MM-dd_HHmm')

function Guardar-Estado([bool]$ok, [string]$mensaje) {
    $j = @{ fecha = (Get-Date).ToString('yyyy-MM-dd HH:mm'); ok = $ok; mensaje = $mensaje } | ConvertTo-Json -Compress
    Escribir-Utf8 (Join-Path $R 'estado.json') $j
}
function Avisar-EnPos([string]$titulo, [string]$mensaje) {
    $m = $mensaje.Replace("'", "''")
    Psql -qc "INSERT INTO notificaciones (tipo, titulo, mensaje) VALUES ('respaldo', '$titulo', '$m')" *> $null
}

$encendi = $false
if (-not (Bd-Corriendo)) {
    try { Encender-Bd; $encendi = $true } catch { Guardar-Estado $false 'No se pudo encender la base de datos para respaldar'; exit 1 }
}
Usar-ClaveBd
$tmp = Join-Path $R '.en-proceso.dump'
$errlog = Join-Path $R 'ultimo-error.log'
$ok = $true; $mensaje = ''
& (Join-Path $PG_BIN 'pg_dump.exe') -h 127.0.0.1 -p $BD_PUERTO -U $BD_USUARIO -Fc --no-owner --no-privileges -f $tmp $BD_NOMBRE 2> $errlog
if ($LASTEXITCODE -ne 0) { $ok = $false; $mensaje = 'pg_dump falló: ' + ((Get-Content $errlog -ErrorAction SilentlyContinue | Select-Object -Last 1) -join '') }

# Comprobación: se restaura en una base temporal y se cuentan los tickets.
if ($ok) {
    $verif = 'pos_laser_verificacion'
    Psql -d postgres -qc "DROP DATABASE IF EXISTS $verif" *> $null
    Psql -d postgres -qc "CREATE DATABASE $verif" *> $null
    & (Join-Path $PG_BIN 'pg_restore.exe') -h 127.0.0.1 -p $BD_PUERTO -U $BD_USUARIO --no-owner -d $verif $tmp 2>> $errlog
    $tickets = "$(Psql -d $verif -qAtc 'SELECT count(*) FROM tickets' 2>$null)".Trim()
    $originales = "$(Psql -qAtc 'SELECT count(*) FROM tickets' 2>$null)".Trim()
    Psql -d postgres -qc "DROP DATABASE IF EXISTS $verif" *> $null
    if (-not $tickets -or $tickets -ne $originales) { $ok = $false; $mensaje = "El respaldo no se pudo comprobar (tickets: '$tickets' de '$originales')" }
}
if (-not $ok) {
    Remove-Item $tmp -Force -ErrorAction SilentlyContinue
    Guardar-Estado $false $mensaje
    Avisar-EnPos '⚠️ Falló el respaldo' $mensaje
    if ($encendi -and -not (Servidor-Corriendo)) { Apagar-Bd }
    Write-Host "✗ $mensaje"
    exit 1
}

$capas = @()
if ($Modo -eq 'auto') {
    $capas += 'diario'
    $hoy = Get-Date
    if ($hoy.DayOfWeek -eq 'Sunday') { $capas += 'semanal' }
    if ($hoy.Day -eq 1) { $capas += 'mensual' }
    if ($hoy.Day -eq 1 -and $hoy.Month -eq 1) { $capas += 'anual' }
} else { $capas += $Modo }
$guardar = @{ diario = 7; semanal = 5; mensual = 12; anual = 0; manual = 10 }
foreach ($capa in $capas) {
    $d = Join-Path $R $capa
    New-Item -ItemType Directory -Force -Path $d | Out-Null
    Copy-Item $tmp (Join-Path $d "$fecha.dump") -Force
    $n = if ($guardar.ContainsKey($capa)) { $guardar[$capa] } else { 3 }
    if ($n -gt 0) {
        $todos = @(Get-ChildItem $d -Filter '*.dump' | Sort-Object Name)
        if ($todos.Count -gt $n) { $todos[0..($todos.Count - $n - 1)] | Remove-Item -Force }
    }
}
Remove-Item $tmp -Force
$tam = '{0:N1} MB' -f ((Get-Item (Join-Path (Join-Path $R $capas[0]) "$fecha.dump")).Length / 1MB)

# Copia de la carpeta archivos (imágenes y diseños), sin la bandeja.
$nota = ''
if ($Modo -eq 'auto' -and (Test-Path $ARCHIVOS)) {
    robocopy $ARCHIVOS (Join-Path $R 'archivos') /MIR /XD bandeja /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
}
# Memoria USB o disco con la carpeta «punto-corte-respaldos».
foreach ($u in Get-PSDrive -PSProvider FileSystem) {
    $destino = Join-Path $u.Root 'punto-corte-respaldos'
    if ($u.Root -and (Test-Path $destino) -and -not $R.StartsWith($u.Root)) {
        robocopy $R $destino /E /XF .en-proceso.dump /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
        $nota = " · copiado a $($u.Root)"
    }
}
Guardar-Estado $true "Respaldo $($capas[0]) ($tam) comprobado$nota"
if ($encendi -and -not (Servidor-Corriendo)) { Apagar-Bd }
Write-Host "✓ Respaldo $fecha en: $($capas -join ', ') ($tam, comprobado)$nota"
exit 0

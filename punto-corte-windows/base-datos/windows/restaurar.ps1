# Vuelve la base del POS a un respaldo.
#   restaurar.ps1 <archivo .dump> [SI]   (SI = sin preguntar)
# Antes guarda un respaldo de cómo está ahora (respaldos\antes-de-restaurar). La base actual no se
# borra: queda como pos_laser_anterior_<fecha> (se guardan las 2 últimas).
param([string]$Archivo, [string]$Si)
. (Join-Path $PSScriptRoot '..\..\windows\comun.ps1')
if (-not $Archivo -or -not (Test-Path $Archivo)) {
    Write-Host "Uso: restaurar.ps1 <archivo .dump>"
    Get-ChildItem (Join-Path $BD_DIR 'respaldos') -Recurse -Filter '*.dump' | Sort-Object Name | Select-Object -Last 20 | ForEach-Object { "  $($_.FullName)" }
    exit 1
}
$Archivo = (Resolve-Path $Archivo).Path
if ($Si -ne 'SI' -and $Si -ne '--si') {
    $r = Read-Host "¿Restaurar $Archivo? Los cambios hechos después de ese respaldo se perderán. Escribe SI"
    if ($r -ne 'SI') { Write-Host 'Cancelado.'; exit 1 }
}
Encender-Bd
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'respaldo-auto.ps1') antes-de-restaurar | Out-Null
if ($LASTEXITCODE -ne 0) { Write-Host '✗ No se pudo respaldar el estado actual; no se restauró nada.'; exit 1 }
Usar-ClaveBd
$nueva = 'pos_laser_restaurando'
$log = Join-Path $BD_DIR 'restaurar.log'
Psql -d postgres -qc "DROP DATABASE IF EXISTS $nueva" *> $null
Psql -d postgres -qc "CREATE DATABASE $nueva" *> $null
& (Join-Path $PG_BIN 'pg_restore.exe') -h 127.0.0.1 -p $BD_PUERTO -U $BD_USUARIO --no-owner -d $nueva $Archivo 2> $log
$tickets = "$(Psql -d $nueva -qAtc 'SELECT count(*) FROM tickets' 2>$null)".Trim()
if (-not $tickets) {
    Psql -d postgres -qc "DROP DATABASE IF EXISTS $nueva" *> $null
    Write-Host "✗ El respaldo no se pudo leer. Detalles en $log. No se cambió nada."
    exit 1
}
# Si el respaldo es de una versión anterior, se le agregan las tablas nuevas.
Get-ChildItem (Join-Path $BD_DIR 'esquema') -Filter '*.sql' | Where-Object { $_.Name -ne '000_base.sql' } | Sort-Object Name |
    ForEach-Object { Psql -d $nueva -q -f $_.FullName *>> $log }
$anterior = 'pos_laser_anterior_' + (Get-Date).ToString('yyyyMMddHHmmss')
Psql -d postgres -qAtc "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '$BD_NOMBRE' AND pid <> pg_backend_pid()" *> $null
Psql -d postgres -qc "ALTER DATABASE $BD_NOMBRE RENAME TO $anterior" *> $null
if ($LASTEXITCODE -eq 0) { Psql -d postgres -qc "ALTER DATABASE $nueva RENAME TO $BD_NOMBRE" *> $null }
if ($LASTEXITCODE -ne 0) { Write-Host '✗ No se pudo hacer el cambio de base. Inténtalo otra vez.'; exit 1 }
foreach ($vieja in (Psql -d postgres -qAtc "SELECT datname FROM pg_database WHERE datname LIKE 'pos_laser_anterior_%' ORDER BY datname DESC OFFSET 2")) {
    if ($vieja) { Psql -d postgres -qc "DROP DATABASE IF EXISTS $vieja" *> $null }
}
Write-Host "✓ Restaurado ($tickets tickets). La base de antes quedó como $anterior."
exit 0

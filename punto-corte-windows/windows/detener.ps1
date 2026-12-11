# Apaga el POS: la vigilancia, el servidor y la base de datos.
. (Join-Path $PSScriptRoot 'comun.ps1')
Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" -ErrorAction SilentlyContinue |
    Where-Object { $_.CommandLine -like '*iniciar.ps1*-Vigilar*' } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
$s = Get-Process server -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $SERVER_EXE }
if ($s) { $s | Stop-Process -Force; Start-Sleep -Seconds 1; Bien "Servidor apagado." }
if (Test-Path (Join-Path $PG_BIN 'pg_ctl.exe')) {
    if (Bd-Corriendo) { Apagar-Bd; Bien "Base de datos apagada." } else { Write-Host "La base de datos ya estaba apagada." }
}

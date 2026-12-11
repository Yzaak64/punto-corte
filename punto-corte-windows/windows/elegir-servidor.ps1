# Elige qué servidor del POS usa esta computadora:
#   - Esta computadora: aquí corren la base de datos y el servidor (lo normal en la PC principal).
#   - Otra computadora: aquí no se enciende nada; «Punto de corte» abre el POS de esa PC por Tailscale.
# Se guarda en servidor.conf (SERVIDOR=http://100.x.x.x:3000; sin el archivo = esta computadora).
. (Join-Path $PSScriptRoot 'comun.ps1')
$conf = Join-Path $RAIZ 'servidor.conf'
$actual = (Leer-Conf $conf)['SERVIDOR']
Write-Host "Servidor del POS que usa esta computadora: $(if ($actual) { $actual } else { 'esta computadora' })" -ForegroundColor Cyan
Write-Host "  1 = Esta computadora"
Write-Host "  2 = Otra computadora (por Tailscale; su dirección está en su POS › Configuración › Celular)"
$r = Read-Host "Elige 1 o 2"
$inicio = Join-Path ([Environment]::GetFolderPath('Startup')) 'Punto de corte (servidor).lnk'
if ($r -eq '2') {
    $url = (Read-Host "Dirección (por ejemplo http://100.x.x.x:3000)").Trim().TrimEnd('/')
    if (-not $url) { Write-Host "Cancelado."; exit 1 }
    if ($url -notmatch '^https?://') { $url = "http://$url" }
    $url = $url -replace '/(app|api)$', ''
    if ($url -notmatch '://[^/]+:\d+') { $url = "${url}:3000" }
    try {
        $ok = (Invoke-WebRequest -Uri "$url/api/health" -UseBasicParsing -TimeoutSec 8).StatusCode -eq 200
    } catch { $ok = $false }
    if (-not $ok) {
        Aviso "No contesta el POS en $url (¿esa PC está prendida con el POS encendido? ¿Tailscale activo aquí y allá?)."
        if ((Read-Host "¿Guardarlo de todos modos? (s/n)") -notmatch '^[sS]') { exit 1 }
    }
    Escribir-Utf8 $conf "# Servidor del POS que usa esta computadora (sin este archivo = esta misma)`nSERVIDOR=$url`n"
    # Aquí ya no hace falta el servidor propio.
    if (Test-Path $inicio) { Remove-Item $inicio -Force }
    & (Join-Path $PSScriptRoot 'detener.ps1') | Out-Null
    Bien "Esta computadora usa el POS de $url"
} elseif ($r -eq '1') {
    Remove-Item $conf -Force -ErrorAction SilentlyContinue
    Bien "Esta computadora usa su propio servidor. (Si no lo instalaste aquí, corre Instalar.cmd.)"
    if (-not (Test-Path $inicio) -and (Test-Path (Join-Path $PG_BIN 'pg_ctl.exe'))) {
        $shell = New-Object -ComObject WScript.Shell
        $l = $shell.CreateShortcut($inicio)
        $l.TargetPath = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
        $l.Arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$(Join-Path $PSScriptRoot 'iniciar.ps1')`" -Vigilar"
        $l.WorkingDirectory = $RAIZ
        $l.WindowStyle = 7
        $l.Save()
    }
} else {
    Write-Host "Cancelado."; exit 1
}
& (Join-Path $PSScriptRoot 'abrir.ps1')

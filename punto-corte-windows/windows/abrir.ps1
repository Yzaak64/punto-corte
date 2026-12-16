# Abre el POS en su propia ventana (Microsoft Edge en modo aplicación).
# Si el POS está apagado lo enciende y deja la vigilancia corriendo.
# Con servidor.conf (Elegir servidor) abre el POS de otra computadora y aquí no enciende nada.
. (Join-Path $PSScriptRoot 'comun.ps1')
# Todavía sin configurar (la configuración no se terminó): el acceso abre la configuración.
if (-not (Test-Path $ENV_FILE) -and -not (Test-Path (Join-Path $RAIZ 'servidor.conf'))) {
    Start-Process (Join-Path $RAIZ 'Instalar.cmd') -WorkingDirectory $RAIZ
    exit 0
}
$sc = Leer-Conf (Join-Path $RAIZ 'servidor.conf')
$remoto = $sc['SERVIDOR']
# Después de actualizar, el panel de TraceDraw vuelve a apuntar a la bandeja del servidor.
if ($remoto -and $sc['BANDEJA']) { Poner-BandejaPanel $sc['BANDEJA'] }

function Vigilancia-Corriendo {
    $p = Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandLine -like '*iniciar.ps1*-Vigilar*' }
    return [bool]$p
}

$base = "http://127.0.0.1:$(Puerto-Pos)"
if ($remoto) { $base = $remoto.TrimEnd('/') }
if (-not $remoto -and -not (Vigilancia-Corriendo)) {
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden',
        '-File', "`"$(Join-Path $PSScriptRoot 'iniciar.ps1')`"", '-Vigilar')
}

$url = "$base/app/"
$listo = $false
for ($i = 0; $i -lt $(if ($remoto) { 8 } else { 60 }); $i++) {
    try {
        if ((Invoke-WebRequest -Uri "$base/api/health" -UseBasicParsing -TimeoutSec 3).StatusCode -eq 200) { $listo = $true; break }
    } catch { }
    Start-Sleep -Seconds 1
}
if (-not $listo) {
    Add-Type -AssemblyName PresentationFramework
    if ($remoto) {
        [Windows.MessageBox]::Show("No se pudo conectar con el POS en $remoto.`n`nRevisa que esa computadora esté prendida con el POS encendido y que Tailscale esté activo aquí y allá.`nPara cambiar de servidor: «Elegir servidor» en el menú Inicio.", "Punto de corte") | Out-Null
    } else {
        [Windows.MessageBox]::Show("El POS no encendió. Revisa pos\servidor\servidor.log y base-datos\registro.log.", "Punto de corte") | Out-Null
    }
    exit 1
}

$edge = @(
    (Join-Path ${env:ProgramFiles(x86)} 'Microsoft\Edge\Application\msedge.exe'),
    (Join-Path $env:ProgramFiles 'Microsoft\Edge\Application\msedge.exe')
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if ($edge) {
    # Perfil propio: la ventana del POS no se mezcla con tus pestañas y recuerda la sesión.
    $perfil = Join-Path $env:LOCALAPPDATA 'PuntoDeCorte\ventana'
    Start-Process $edge -ArgumentList @("--app=$url", "--user-data-dir=`"$perfil`"", '--no-first-run', '--window-size=1400,900')
} else {
    Start-Process $url
}

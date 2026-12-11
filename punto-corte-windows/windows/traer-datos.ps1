# Trae a ESTA computadora los datos del POS de otro servidor (base de datos + archivos de los tickets),
# por Tailscale. Úsalo cuando esta computadora pase a ser el servidor.
#   traer-datos.ps1 [100.x.x.x]
# Pide el correo y la contraseña de un administrador del POS de allá. Allá no se borra nada; aquí, la
# base que había queda en un respaldo (base-datos\respaldos\antes-de-restaurar).
param([string]$Ip)
. (Join-Path $PSScriptRoot 'comun.ps1')
if (-not $Ip) { $Ip = Read-Host "IP de Tailscale del servidor de donde se traen los datos" }
$url = $Ip.Trim().TrimEnd('/')
if ($url -notmatch '^https?://') { $url = "http://$url" }
if ($url -notmatch '://[^/]+:\d+') { $url = "${url}:3000" }
try { $null = Invoke-WebRequest -Uri "$url/api/health" -UseBasicParsing -TimeoutSec 8 }
catch { Falla "No contesta el POS en $url (¿prendido, con el POS encendido y Tailscale activo?)." }

$correo = Read-Host "Correo de un administrador del POS de allá"
$seguro = Read-Host "Contraseña" -AsSecureString
$clave = [Runtime.InteropServices.Marshal]::PtrToStringAuto([Runtime.InteropServices.Marshal]::SecureStringToBSTR($seguro))
try {
    $login = Invoke-RestMethod -Uri "$url/api/auth/login" -Method Post -ContentType 'application/json; charset=utf-8' `
        -Body ([Text.Encoding]::UTF8.GetBytes((@{ email = $correo; password = $clave } | ConvertTo-Json)))
} catch { Falla "Correo o contraseña incorrectos (o ese usuario no es administrador)." }
$h = @{ Authorization = "Bearer $($login.token)" }
$tmp = Join-Path $env:TEMP "pc-traer-$PID"
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$ProgressPreference = 'SilentlyContinue'
try {
    Write-Host "• Respaldo en el servidor de allá…"
    Invoke-RestMethod -Uri "$url/api/respaldos/ahora" -Method Post -Headers $h -TimeoutSec 900 | Out-Null
    $lista = Invoke-RestMethod -Uri "$url/api/respaldos" -Headers $h
    $r = $lista.respaldos | Where-Object { $_.capa -eq 'manual' } | Select-Object -First 1
    if (-not $r) { throw "No encontré el respaldo recién hecho." }
    Write-Host "• Descargando la base ($($r.archivo))…"
    Invoke-WebRequest -Uri ("$url/api/respaldos/descargar?archivo=" + [Uri]::EscapeDataString($r.archivo)) -Headers $h -OutFile (Join-Path $tmp 'datos.dump') -UseBasicParsing -TimeoutSec 1800
    Write-Host "• Descargando los archivos de los tickets (puede tardar)…"
    Invoke-WebRequest -Uri "$url/api/respaldos/archivos.tar" -Headers $h -OutFile (Join-Path $tmp 'archivos.tar') -UseBasicParsing -TimeoutSec 7200
} catch {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    Falla "No se pudieron traer los datos: $($_.Exception.Message) (¿el servidor de allá está actualizado a esta versión?)"
}
Write-Host "• Poniendo la base en esta computadora…"
Get-Process server -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $SERVER_EXE } | Stop-Process -Force
Encender-Bd
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $BD_DIR 'windows\restaurar.ps1') (Join-Path $tmp 'datos.dump') SI
if ($LASTEXITCODE -ne 0) { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue; Falla "No se pudo poner la base. Esta computadora sigue como estaba." }
New-Item -ItemType Directory -Force -Path $ARCHIVOS | Out-Null
& (Join-Path $env:SystemRoot 'System32\tar.exe') -xf (Join-Path $tmp 'archivos.tar') -C $ARCHIVOS
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
Bien "Datos traídos de $url. Entra con los usuarios de allá."

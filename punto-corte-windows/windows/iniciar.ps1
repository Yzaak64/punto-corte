# Enciende el POS: base de datos + servidor (en segundo plano, sin ventana).
#   iniciar.ps1            enciende y termina (el servidor sigue corriendo)
#   iniciar.ps1 -Vigilar   se queda vigilando: si el servidor se cae lo vuelve a encender y
#                          hace el respaldo diario. Es lo que corre al iniciar sesión.
param([switch]$Vigilar)
. (Join-Path $PSScriptRoot 'base-datos.ps1')

function Encender-Servidor {
    if (Servidor-Corriendo) { return }
    if (-not (Asegurar-PuertoPos)) { return }
    $log = Join-Path $SERV 'servidor.log'
    if ((Test-Path $log) -and ((Get-Item $log).Length -gt 5MB)) { Move-Item $log "$log.anterior" -Force }
    # Por medio de cmd con la salida a un archivo: el servidor nunca escribe a una ventana cerrada.
    $si = New-Object Diagnostics.ProcessStartInfo
    $si.FileName = "$env:SystemRoot\System32\cmd.exe"
    $si.Arguments = "/d /c `"`"$SERVER_EXE`" >> `"$log`" 2>&1`""
    $si.WorkingDirectory = $SERV
    $si.CreateNoWindow = $true
    $si.UseShellExecute = $false
    [Diagnostics.Process]::Start($si) | Out-Null
}

function Esperar-Servidor([int]$segundos = 40) {
    $url = "http://127.0.0.1:$(Puerto-Pos)/api/health"
    for ($i = 0; $i -lt $segundos; $i++) {
        try {
            $r = Invoke-WebRequest -Uri $url -UseBasicParsing -TimeoutSec 2
            if ($r.StatusCode -eq 200) { return $true }
        } catch { }
        Start-Sleep -Seconds 1
    }
    return $false
}

function Toca-Respaldo {
    $d = Join-Path $BD_DIR 'respaldos\diario'
    $ultimo = Get-ChildItem $d -Filter '*.dump' -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -Last 1
    if (-not $ultimo) { return ((Get-Date).Hour -ge 12) }
    $hoy = (Get-Date).ToString('yyyy-MM-dd')
    if ($ultimo.Name.StartsWith($hoy)) { return $false }
    # Cada noche a las 23:00; si la computadora estuvo apagada, en cuanto se prende.
    return ((Get-Date).Hour -ge 23 -or ((Get-Date) - $ultimo.LastWriteTime).TotalHours -gt 30)
}

# Una copia vieja del POS en otra carpeta encendida (o que se enciende sola) choca con esta.
Apagar-OtrasCopias | Out-Null
Preparar-Bd
Escribir-Env
Encender-Servidor
if (-not $Vigilar) {
    if (Esperar-Servidor) {
        Bien "POS encendido: http://127.0.0.1:$(Puerto-Pos)/app/"
        $ip = Ip-Tailscale
        if ($ip) { Bien "En tu red de Tailscale: http://${ip}:$(Puerto-Pos)/app/" }
    } else {
        Aviso "El servidor no contestó. Revisa pos\servidor\servidor.log"
    }
    exit 0
}

# Vigilancia (sin ventana): que la base y el servidor sigan encendidos.
$ipVista = Ip-Tailscale
while ($true) {
    Start-Sleep -Seconds 30
    try {
        if (-not (Bd-Corriendo)) {
            $antes = $BD_PUERTO
            Encender-Bd
            if ($BD_PUERTO -ne $antes) {
                # La base cambió de puerto: el servidor se reinicia con la dirección nueva.
                Escribir-Env
                Get-Process server -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $SERVER_EXE } | Stop-Process -Force -ErrorAction SilentlyContinue
            }
        }
        $ip = Ip-Tailscale
        if ($ip -ne $ipVista) {
            # Tailscale se encendió o cambió: el .env lleva la IP nueva (el servidor la detecta solo).
            $ipVista = $ip
            Escribir-Env
        }
        if (-not (Servidor-Corriendo)) { Encender-Servidor }
        if (Toca-Respaldo) {
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $BD_DIR 'windows\respaldo-auto.ps1') | Out-Null
        }
    } catch { }
}

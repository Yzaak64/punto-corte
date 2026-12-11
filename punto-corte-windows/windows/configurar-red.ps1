# Parte de la instalación que necesita permisos de administrador (lo abre instalar.ps1 con un aviso de Windows):
#   - Firewall: el POS (puerto) y la carpeta compartida (SMB 445) SOLO desde Tailscale (100.64.0.0/10).
#   - Carpeta compartida «PuntoCorte» = la carpeta archivos, con un usuario propio «puntocorte».
param([string]$Raiz, [string]$Puerto = '3000', [string]$Dueno = '', [switch]$Compartir)
$ErrorActionPreference = 'Continue'
$RedTailscale = '100.64.0.0/10'
$server = Join-Path $Raiz 'pos\servidor\bin\server.exe'
$archivos = Join-Path $Raiz 'archivos'
$conf = Join-Path $Raiz 'compartir.conf'

function Escribir-Utf8([string]$ruta, [string]$texto) { [IO.File]::WriteAllText($ruta, $texto, (New-Object Text.UTF8Encoding $false)) }

Write-Host "== Firewall" -ForegroundColor Cyan
Get-NetFirewallRule -DisplayName 'Punto de corte*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
New-NetFirewallRule -DisplayName 'Punto de corte (POS por Tailscale)' -Direction Inbound -Action Allow -Protocol TCP `
    -LocalPort $Puerto -RemoteAddress $RedTailscale -Profile Any | Out-Null
New-NetFirewallRule -DisplayName 'Punto de corte (servidor)' -Direction Inbound -Action Allow -Program $server `
    -RemoteAddress $RedTailscale -Profile Any | Out-Null
Write-Host "✓ El POS solo se puede abrir desde esta PC y desde tu red de Tailscale" -ForegroundColor Green

if ($Compartir) {
    Write-Host "== Carpeta compartida" -ForegroundColor Cyan
    New-Item -ItemType Directory -Force -Path (Join-Path $archivos 'bandeja'), (Join-Path $archivos 'tickets') | Out-Null
    $usuario = 'puntocorte'
    $clave = ''
    if (Test-Path $conf) {
        foreach ($l in Get-Content $conf) { if ($l -match '^CLAVE=(.*)$') { $clave = $Matches[1] } }
    }
    if (-not $clave) {
        $clave = -join ((50..57) + (65..72) + (74..78) + (80..90) + (97..107) + (109..110) + (112..122) | Get-Random -Count 14 | ForEach-Object { [char]$_ })
    }
    $seguro = ConvertTo-SecureString $clave -AsPlainText -Force
    $u = Get-LocalUser -Name $usuario -ErrorAction SilentlyContinue
    if ($u) {
        Set-LocalUser -Name $usuario -Password $seguro -PasswordNeverExpires $true
    } else {
        New-LocalUser -Name $usuario -Password $seguro -FullName 'Punto de corte (carpeta)' -Description 'Solo para la carpeta compartida del POS' `
            -PasswordNeverExpires -UserMayNotChangePassword | Out-Null
    }
    # Que no aparezca en la pantalla de inicio de sesión.
    $k = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList'
    New-Item -Path $k -Force | Out-Null
    New-ItemProperty -Path $k -Name $usuario -Value 0 -PropertyType DWord -Force | Out-Null
    # Permisos: el usuario de la carpeta puede leer y modificar solo «archivos».
    icacls $archivos /grant "${env:COMPUTERNAME}\${usuario}:(OI)(CI)M" /T /C /Q | Out-Null
    Set-Service -Name LanmanServer -StartupType Automatic -ErrorAction SilentlyContinue
    Start-Service -Name LanmanServer -ErrorAction SilentlyContinue
    Get-SmbShare -Name 'PuntoCorte' -ErrorAction SilentlyContinue | Remove-SmbShare -Force
    New-SmbShare -Name 'PuntoCorte' -Path $archivos -ChangeAccess "${env:COMPUTERNAME}\$usuario" -FullAccess $(if ($Dueno) { $Dueno } else { "$env:USERDOMAIN\$env:USERNAME" }) `
        -Description 'Punto de corte: bandeja de TraceDraw, diseños e imágenes' | Out-Null
    New-NetFirewallRule -DisplayName 'Punto de corte (carpeta compartida por Tailscale)' -Direction Inbound -Action Allow -Protocol TCP `
        -LocalPort 445 -RemoteAddress $RedTailscale -Profile Any | Out-Null
    Escribir-Utf8 $conf "COMPARTIDA=PuntoCorte`nUSUARIO=$usuario`nCLAVE=$clave`n"
    Write-Host "✓ Carpeta compartida PuntoCorte (usuario $usuario)" -ForegroundColor Green
}

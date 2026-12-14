# Lo corren el instalador (PuntoCorte-Setup.exe) y Actualizar.cmd después de poner los programas
# nuevos encima de los viejos. Tus datos no se tocan.
#   1. Apaga otras copias del POS que choquen con esta (mismo puerto) y quita su arranque automático.
#   2. Borra archivos de versiones anteriores que ya no se usan (windows\obsoletos.txt).
#   3. Vuelve a abrir el POS: al encender, la base aplica los cambios de la versión nueva (con un
#      respaldo antes) y el servidor toma su configuración otra vez.
#   -SinAbrir: solo 1 y 2 (el instalador abre el POS al final, si dejas marcada la casilla).
param([switch]$SinAbrir)
. (Join-Path $PSScriptRoot 'comun.ps1')
Apagar-OtrasCopias | Out-Null
# Accesos nuevos de esta versión (solo en la computadora servidor).
if ((Test-Path (Join-Path $BD_DATOS 'PG_VERSION')) -and -not (Test-Path (Join-Path $RAIZ 'servidor.conf'))) {
    $lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Punto de corte - Cambiar contraseña.lnk'
    if (-not (Test-Path $lnk)) { Crear-Acceso $lnk 'cambiar-clave.ps1' '' $false }
}
$lista = Join-Path $PSScriptRoot 'obsoletos.txt'
if (Test-Path $lista) {
    foreach ($l in Get-Content $lista -Encoding UTF8) {
        $l = $l.Trim()
        if (-not $l -or $l.StartsWith('#') -or $l.Contains('..')) { continue }
        $f = Join-Path $RAIZ $l
        if (Test-Path $f) { Remove-Item $f -Recurse -Force -ErrorAction SilentlyContinue }
    }
}
if (-not $SinAbrir) { & (Join-Path $PSScriptRoot 'abrir.ps1') }

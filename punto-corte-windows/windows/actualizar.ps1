# Actualiza Punto de corte con el zip más nuevo de Descargas o de la carpeta de arriba: el del
# repositorio de GitHub («Code › Download ZIP», punto-corte-main.zip) o punto-corte-v2-windows.zip.
# Tus datos (base de datos, archivos, respaldos, configuración) no se tocan.
. (Join-Path $PSScriptRoot 'comun.ps1')
$lugares = @((Join-Path $env:USERPROFILE 'Downloads'), (Join-Path $env:USERPROFILE 'Descargas'), (Split-Path $RAIZ -Parent))
$zip = Get-ChildItem $lugares -Filter 'punto-corte*.zip' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
if (-not $zip) { Falla "No encontré el zip de Punto de corte (punto-corte*.zip) en Descargas ni junto a la carpeta del POS." }
Write-Host "Zip: $($zip.FullName)  ($($zip.LastWriteTime))"
& (Join-Path $PSScriptRoot 'detener.ps1')
$tmp = Join-Path $env:TEMP "pcv2-$PID"
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$tar = Join-Path $env:SystemRoot 'System32\tar.exe'
if (Test-Path $tar) { & $tar -xf $zip.FullName -C $tmp } else { Expand-Archive -Path $zip.FullName -DestinationPath $tmp -Force }
# La carpeta de Windows dentro del zip (en el del repositorio va en punto-corte-windows).
$exe = Get-ChildItem $tmp -Recurse -Filter 'server.exe' -ErrorAction SilentlyContinue | Where-Object { $_.FullName -like '*\pos\servidor\bin\server.exe' } | Select-Object -First 1
if (-not $exe) { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue; Falla "El zip no trae Punto de corte para Windows." }
$nuevo = $exe.Directory.Parent.Parent.Parent.FullName
# Se copia encima: lo que no viene en el zip (datos) se queda como está.
robocopy $nuevo $RAIZ /E /R:2 /W:2 /NFL /NDL /NJH /NJS /NP | Out-Null
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
Get-ChildItem $RAIZ -Recurse -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue
Bien "Actualizado. Encendiendo…"
# El al-actualizar.ps1 que acaba de llegar (el de la versión nueva).
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'al-actualizar.ps1')

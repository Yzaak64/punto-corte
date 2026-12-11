#!/usr/bin/env fish
# Copia los respaldos a cada memoria USB o disco externo que tenga una carpeta "punto-corte-respaldos".
# Se ejecuta solo al conectar una memoria (si instalaste los respaldos automáticos).
source (dirname (realpath (status --current-filename)))/comun.fish
set -l copiado 0
for usb in /run/media/$USER/*/punto-corte-respaldos /media/$USER/*/punto-corte-respaldos
    test -d $usb; or continue
    if command -q rsync
        rsync -a $BD_DIR/respaldos/ $usb/ --exclude '.en-proceso.dump'
    else
        cp -ru $BD_DIR/respaldos/. $usb/
    end
    and echo "✓ Respaldos copiados a $usb"; and set copiado 1
end
test $copiado = 1; or echo "No hay ninguna memoria con la carpeta punto-corte-respaldos."

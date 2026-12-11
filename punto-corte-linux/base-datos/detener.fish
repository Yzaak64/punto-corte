#!/usr/bin/env fish
# Apaga la base de datos del POS.
source (dirname (status --current-filename))/comun.fish
if bd_corriendo
    $BD_PGCTL -D $BD_DATOS -m fast -w stop >/dev/null; and echo "Base de datos apagada."
else
    echo "La base de datos ya estaba apagada."
end

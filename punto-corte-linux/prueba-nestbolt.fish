#!/usr/bin/env fish
# Prueba de Nestbolt: acomoda copias de un diseño en una placa y abre el resultado.
#   fish prueba-nestbolt.fish                         (pieza de ejemplo, 60 piezas, placa 120×240, 30 s, giro 15°)
#   fish prueba-nestbolt.fish otro.svg 20 600 400 60 90 2
#        archivo  cantidad ancho alto segundos giro separación(mm)
set -l aqui (dirname (status filename))
set -l args $argv
if test (count $args) -eq 0
    set args $aqui/pruebas/ejemplo.svg
end
python3 $aqui/pruebas/prueba-nestbolt.py $args

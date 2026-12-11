#!/usr/bin/env fish
# Apaga el POS (si quedó corriendo) y la base de datos.
set RAIZ (realpath (dirname (status --current-filename)))
set PUERTO 3000
if test -f $RAIZ/pos/servidor/.env
    set -l p (grep -E '^PORT=' $RAIZ/pos/servidor/.env | tail -1 | cut -d= -f2)
    test -n "$p"; and set PUERTO $p
end
set -l apagado 0
pkill -f "$RAIZ/pos/servidor/bin/server"; and set apagado 1
# Si se abrió de otra forma (desde la app o con otra ruta), se busca quién tiene el puerto.
for pid in (ss -ltnpH "sport = :$PUERTO" 2>/dev/null | string match -ar 'pid=(\d+)' | string match -r '^\d+$')
    set -l exe (readlink /proc/$pid/exe 2>/dev/null)
    if string match -q '*/bin/server' -- $exe
        kill $pid; and set apagado 1
    end
end
test $apagado -eq 1; and sleep 1; and echo "POS apagado."
fish $RAIZ/base-datos/detener.fish

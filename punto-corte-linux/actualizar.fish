#!/usr/bin/env fish
# Actualiza Punto de corte. Tus datos (base de datos, archivos, respaldos, configuración) no se tocan.
#   - Si lo bajaste con git:  hace «git pull».
#   - Si no: usa el zip más nuevo de Descargas (el del repositorio de GitHub, «Code › Download ZIP»).
set RAIZ (realpath (dirname (status --current-filename)))
set repo (realpath $RAIZ/..)
set servicio 0
systemctl --user is-active --quiet pos-laser; and set servicio 1
if test $servicio = 1
    systemctl --user stop pos-laser
else
    pkill -f "$RAIZ/pos/servidor/bin/server"
    fish $RAIZ/detener.fish >/dev/null 2>&1
end

if test -d $repo/.git
    echo "• git pull en $repo"
    git -C $repo pull --ff-only --autostash; or begin; echo "✗ git pull falló."; exit 1; end
else
    set -l zip (find ~/Descargas ~/Downloads $repo -maxdepth 1 -iname 'punto-corte*.zip' -printf '%T@ %p\n' 2>/dev/null | sort -nr | head -1 | cut -d' ' -f2-)
    test -n "$zip"; or begin; echo "✗ No encontré el zip de Punto de corte en Descargas."; exit 1; end
    echo "Zip: $zip"
    set -l tmp (mktemp -d)
    bsdtar -xf $zip -C $tmp; or begin; rm -rf $tmp; exit 1; end
    # La carpeta de Linux dentro del zip (en el del repositorio va en punto-corte-linux).
    set -l srv (find $tmp -path '*/pos/servidor/bin/server' -type f | head -1)
    test -n "$srv"; or begin; rm -rf $tmp; echo "✗ El zip no trae Punto de corte para Linux."; exit 1; end
    set -l nuevo (realpath (dirname $srv)/../../..)
    cp -a $nuevo/. $RAIZ/; or begin; rm -rf $tmp; exit 1; end
    rm -rf $tmp
end
chmod +x $RAIZ/punto-corte $RAIZ/pos/servidor/bin/server $RAIZ/nestbolt/bin/nestbolt 2>/dev/null
test -f ~/.config/punto-corte/carpeta.conf; and fish $RAIZ/montar-carpeta.fish --auto
echo "✓ Actualizado."
if test $servicio = 1
    systemctl --user start pos-laser; and echo "✓ Servidor encendido."
else
    echo "Abre «Punto de corte» desde el menú (o ./punto-corte)."
end

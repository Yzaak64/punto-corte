#!/bin/bash
# Arranque del instalador .run de Linux (lo ejecuta makeself desde una carpeta temporal).
# Primera vez: copia el POS a ~/punto-corte (o la carpeta que elijas) y abre la instalación guiada.
# Si ya estaba: apaga el POS, actualiza los programas (tus datos no se tocan) y lo vuelve a encender.
set -u
ORIGEN="$(cd "$(dirname "$0")" && pwd)/punto-corte-linux"
DEST="${PUNTO_CORTE_DIR:-$HOME/punto-corte}"
if [ -t 0 ]; then
    read -r -p "Carpeta de Punto de corte [$DEST]: " r
    [ -n "$r" ] && DEST="$r"
fi
DEST="${DEST/#\~/$HOME}"

if [ -f "$DEST/instalar.sh" ]; then
    echo "Ya está instalado en $DEST: se actualiza (tus datos no se tocan)."
    servicio=0
    systemctl --user is-active --quiet pos-laser 2>/dev/null && servicio=1
    if [ $servicio = 1 ]; then systemctl --user stop pos-laser; else pkill -f "$DEST/pos/servidor/bin/server" 2>/dev/null; command -v fish >/dev/null && fish "$DEST/detener.fish" >/dev/null 2>&1; fi
    cp -a "$ORIGEN/." "$DEST/" || { echo "✗ No se pudo copiar a $DEST"; exit 1; }
    chmod +x "$DEST/punto-corte" "$DEST/pos/servidor/bin/server" "$DEST/nestbolt/bin/nestbolt" "$DEST"/*.sh "$DEST"/*.fish 2>/dev/null
    [ -f "$HOME/.config/punto-corte/carpeta.conf" ] && fish "$DEST/montar-carpeta.fish" --auto
    # Acceso en el menú de aplicaciones y el escritorio (si no estaba, o apunta a otra carpeta).
    grep -qs "Exec=\"$DEST/punto-corte\"" "$HOME/.local/share/applications/punto-corte.desktop" || fish "$DEST/instalar-acceso.fish" >/dev/null 2>&1
    [ $servicio = 1 ] && systemctl --user start pos-laser && echo "✓ Servidor encendido."
    echo "✓ Actualizado. Abre «Punto de corte» desde el menú."
    exit 0
fi

mkdir -p "$DEST" || { echo "✗ No se pudo crear $DEST"; exit 1; }
cp -a "$ORIGEN/." "$DEST/" || { echo "✗ No se pudo copiar a $DEST"; exit 1; }
chmod +x "$DEST/punto-corte" "$DEST/pos/servidor/bin/server" "$DEST/nestbolt/bin/nestbolt" "$DEST"/*.sh "$DEST"/*.fish 2>/dev/null
echo "✓ Copiado a $DEST"
cd "$DEST" && exec ./instalar.sh

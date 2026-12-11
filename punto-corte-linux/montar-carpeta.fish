#!/usr/bin/env fish
# Abre en esta computadora Linux la carpeta compartida del POS del SERVIDOR (por Tailscale), para que
# TraceDraw use su bandeja.
#   fish montar-carpeta.fish --guardar 100.x.x.x   pide la clave, la guarda (solo para tu usuario),
#                                                  abre la carpeta al iniciar sesión y deja el panel listo
#   fish montar-carpeta.fish --auto                 (lo usa el inicio de sesión) la abre con lo guardado
#   fish montar-carpeta.fish 100.x.x.x              solo la abre esta vez
set RAIZ (realpath (dirname (status --current-filename)))
set CONF ~/.config/punto-corte/carpeta.conf
set modo una
contains -- --guardar $argv; and set modo guardar
contains -- --auto $argv; and set modo auto
set ip (string match -v -- '--*' $argv)[1]
set clave ""
if test $modo = auto
    test -f $CONF; or exit 0
    set ip (grep '^IP=' $CONF | cut -d= -f2-)
    set clave (grep '^CLAVE=' $CONF | cut -d= -f2-)
else
    test -n "$ip"; or read -P "IP de Tailscale del servidor del POS: " ip
    read -P "Clave del usuario «puntocorte» del servidor (su POS › Configuración › Celular): " -s clave
    echo
end
set ip (string replace -r '^https?://' '' -- $ip | string replace -r '[:/].*$' '')
set -l punto /run/user/(id -u)/gvfs/smb-share:server=$ip,share=puntocorte
if not test -d $punto
    printf 'puntocorte\nWORKGROUP\n%s\n' $clave | gio mount smb://$ip/PuntoCorte >/dev/null 2>&1
end
if not test -d $punto/bandeja
    test $modo = auto; or echo "✗ No se pudo abrir smb://$ip/PuntoCorte. Revisa la IP, la clave, Tailscale y que el servidor comparta la carpeta."
    exit 1
end
function poner_panel --argument-names ruta
    for bas in $RAIZ/tracedraw-scripts/panel/*.bas
        grep -q "BANDEJA_POR_DEFECTO As String = \"$ruta\"" $bas
        or sed -i "s|^Public Const BANDEJA_POR_DEFECTO As String = .*|Public Const BANDEJA_POR_DEFECTO As String = \"$ruta\"\r|" $bas
    end
end
# Después de actualizar, el panel vuelve a apuntar a la bandeja del servidor.
test $modo = auto; and poner_panel $punto/bandeja
if test $modo = guardar
    mkdir -p (dirname $CONF)
    printf '%s\n' "IP=$ip" "CLAVE=$clave" >$CONF
    chmod 600 $CONF
    mkdir -p ~/.config/autostart
    printf '%s\n' "[Desktop Entry]" "Type=Application" "Name=Punto de corte (carpeta del servidor)" \
        "Exec=fish \"$RAIZ/montar-carpeta.fish\" --auto" "X-GNOME-Autostart-enabled=true" "NoDisplay=true" \
        >~/.config/autostart/punto-corte-carpeta.desktop
    # El panel de TraceDraw de esta computadora apunta a la bandeja del servidor.
    poner_panel $punto/bandeja
end
if test $modo != auto
    echo "✓ Carpeta del servidor abierta: $punto"
    echo "  TraceDraw › panel › Carpeta bandeja del POS:  $punto/bandeja"
    test $modo = guardar; and echo "  (Se abre sola al iniciar sesión; el panel de esta carpeta ya trae esa ruta.)"
end

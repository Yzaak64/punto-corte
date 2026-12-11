#!/usr/bin/env bash
# Instala Punto de corte en una computadora nueva (desde cero):
#   1. Programas que hacen falta (PostgreSQL, fish, Tailscale, etc.)
#   2. Tailscale con tu cuenta (para usar el POS desde el teléfono)
#   3. Pregunta si esta computadora es el SERVIDOR o se conecta a otro
#   4. Servidor: base de datos con tu administrador (o los datos de otro servidor), carpeta compartida,
#      arranque solo. Cliente: guarda la IP del servidor y abre su bandeja para TraceDraw.
# Uso:  ./instalar.sh        (se puede volver a correr: lo que ya está hecho lo salta)

cd "$(dirname "$(readlink -f "$0")")" || exit 1
RAIZ="$(pwd)"

azul()  { printf '\n\033[1;34m== %s\033[0m\n' "$*"; }
bien()  { printf '\033[32m✓ %s\033[0m\n' "$*"; }
aviso() { printf '\033[33m! %s\033[0m\n' "$*"; }
falla() { printf '\033[31m✗ %s\033[0m\n' "$*"; exit 1; }
pregunta() { # pregunta "texto" s|n  → 0 si es sí
    local r
    read -r -p "$1 [$( [ "$2" = s ] && echo S/n || echo s/N )] " r
    r="${r:-$2}"
    [[ "$r" =~ ^[sSyY] ]]
}

if [ "$(id -u)" = 0 ]; then
    falla "Córrelo con tu usuario normal (sin sudo). Te pedirá la contraseña cuando haga falta."
fi

printf '\033[1m'
echo "┌──────────────────────────────────────────────┐"
echo "│   Punto de corte · instalación               │"
echo "└──────────────────────────────────────────────┘"
printf '\033[0m'
echo "Carpeta: $RAIZ"

# ------------------------------------------------------------------ 1. programas
azul "1/6 Programas necesarios"
if command -v pacman >/dev/null; then
    sudo pacman -S --needed --noconfirm fish postgresql webkit2gtk-4.1 tailscale libarchive curl python rsync \
        || falla "No se pudieron instalar los programas con pacman."
elif command -v apt-get >/dev/null; then
    sudo apt-get update
    sudo apt-get install -y fish postgresql libwebkit2gtk-4.1-0 libarchive-tools curl python3 rsync \
        || falla "No se pudieron instalar los programas con apt."
    # PostgreSQL de Debian/Ubuntu arranca su propia base; el POS usa la suya y no la necesita.
    sudo systemctl disable --now postgresql >/dev/null 2>&1 || true
elif command -v dnf >/dev/null; then
    sudo dnf install -y fish postgresql-server webkit2gtk4.1 bsdtar curl python3 rsync \
        || falla "No se pudieron instalar los programas con dnf."
else
    aviso "No reconozco tu sistema. Instala a mano: fish, postgresql, webkit2gtk 4.1, tailscale, bsdtar, curl, python3."
fi
if ! command -v tailscale >/dev/null; then
    echo "Instalando Tailscale (instalador oficial de tailscale.com)…"
    curl -fsSL https://tailscale.com/install.sh | sh || aviso "No se pudo instalar Tailscale. El POS funciona igual en esta computadora; el teléfono no."
fi
command -v fish >/dev/null || falla "Falta fish."
bien "Programas listos"

# ------------------------------------------------------------------ 2. Tailscale
azul "2/6 Tailscale (teléfono y otras computadoras)"
TS_IP=""
if command -v tailscale >/dev/null; then
    sudo systemctl enable --now tailscaled >/dev/null 2>&1
    sleep 2
    TS_IP="$(tailscale ip -4 2>/dev/null | head -1)"
    if [ -z "$TS_IP" ]; then
        echo "Tailscale une esta computadora y tu teléfono en una red privada, aunque estén en redes distintas."
        echo "Al continuar aparece un enlace: ábrelo, inicia sesión (si no tienes cuenta puedes crear una"
        echo "gratis con Google, Microsoft o GitHub) y autoriza esta computadora."
        echo "Usa la MISMA cuenta después en el teléfono."
        if pregunta "¿Conectar Tailscale ahora?" s; then
            sudo tailscale up --operator="$USER" || aviso "Tailscale no terminó de conectar."
            for _ in $(seq 1 15); do
                TS_IP="$(tailscale ip -4 2>/dev/null | head -1)"
                [ -n "$TS_IP" ] && break
                sleep 1
            done
        fi
    else
        sudo tailscale set --operator="$USER" >/dev/null 2>&1 || true
    fi
    if [ -n "$TS_IP" ]; then
        bien "Tailscale conectado: esta computadora es $TS_IP"
    else
        aviso "Tailscale no quedó conectado. Después puedes correr: sudo tailscale up"
    fi
else
    aviso "Sin Tailscale: el POS solo se podrá usar en esta computadora."
fi

# ------------------------------------------------------------------ 3. papel de esta computadora
azul "3/6 ¿Esta computadora es el servidor?"
echo "El servidor es la computadora donde viven los datos del POS. Las demás computadoras y los"
echo "teléfonos se conectan a ella por Tailscale, y solo pueden entrar mientras esté prendida."
[ -n "$TS_IP" ] && echo "La IP de Tailscale de esta computadora es: $TS_IP"
echo "  1 = Esta computadora será el servidor"
echo "  2 = Me conecto al servidor de otra computadora"
PAPEL=""
while [ -z "$PAPEL" ]; do
    read -r -p "Elige 1 o 2: " r
    case "$r" in 1) PAPEL=servidor ;; 2) PAPEL=cliente ;; esac
done

chmod +x "$RAIZ/punto-corte" "$RAIZ/pos/servidor/bin/server" "$RAIZ/nestbolt/bin/nestbolt" 2>/dev/null
chmod -R u+w "$RAIZ"
SERVICIO=no
REMOTO=""

if [ "$PAPEL" = servidor ]; then
    rm -f "$RAIZ/servidor.conf"
    TRAER=""
    if pregunta "¿Traer los datos de otro servidor (por ejemplo, la computadora que usabas antes)?" n; then
        read -r -p "IP de Tailscale de ese servidor: " TRAER
    fi
    if [ -z "$TRAER" ] && [ ! -d "$RAIZ/base-datos/datos" ]; then
        echo "Cuenta del administrador del POS (con ella entras la primera vez):"
        read -r -p "  Nombre: " POS_ADMIN_NOMBRE
        read -r -p "  Correo: " POS_ADMIN_CORREO
        while :; do
            read -r -s -p "  Contraseña (mínimo 8): " c1; echo
            read -r -s -p "  Repite la contraseña: " c2; echo
            [ "$c1" = "$c2" ] && [ ${#c1} -ge 8 ] && break
            aviso "No coinciden o es muy corta."
        done
        export POS_ADMIN_NOMBRE POS_ADMIN_CORREO POS_ADMIN_CLAVE="$c1"
    elif [ -n "$TRAER" ]; then
        # Los usuarios vendrán del otro servidor: el administrador temporal no se muestra.
        export POS_ADMIN_CLAVE="$(head -c 32 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 16)"
    fi

    azul "4/6 Base de datos del POS"
    if ldd "$RAIZ/pos/servidor/bin/server" 2>/dev/null | grep -q "not found"; then
        aviso "El servidor no corre tal cual en este sistema: hay que compilarlo (tarda unos minutos)."
        fish "$RAIZ/compilar.fish" || falla "No se pudo compilar. Revisa lo que salió."
    fi
    fish "$RAIZ/base-datos/iniciar.fish" || falla "La base de datos no arrancó."
    unset POS_ADMIN_CLAVE c1 c2
    if [ -n "$TRAER" ]; then
        fish "$RAIZ/traer-datos.fish" "$TRAER" || aviso "No se pudieron traer los datos. Después puedes correr: fish traer-datos.fish $TRAER"
    fi
    bien "Base de datos lista"

    azul "5/6 Accesos y carpeta compartida"
    fish "$RAIZ/instalar-acceso.fish"
    echo "La carpeta del POS (bandeja de TraceDraw, diseños, imágenes) se puede abrir y modificar desde"
    echo "otras computadoras o el teléfono, solo por Tailscale."
    if [ -n "$TS_IP" ] && pregunta "¿Compartir la carpeta?" s; then
        fish "$RAIZ/compartir.fish" || aviso "No se pudo compartir. Después puedes correr: fish compartir.fish"
    fi

    azul "6/6 ¿Siempre encendido?"
    echo "Para que los demás se conecten, el servidor debe estar encendido aunque no tengas la ventana abierta."
    if pregunta "¿Que el POS arranque solo al prender la computadora?" s; then
        fish "$RAIZ/base-datos/detener.fish" >/dev/null 2>&1
        fish "$RAIZ/instalar-servicio.fish" >/dev/null && SERVICIO=si
        [ "$SERVICIO" = si ] && bien "El POS queda encendido siempre (servicio pos-laser)" || aviso "No se pudo crear el servicio."
    fi
else
    azul "4/6 Servidor al que se conecta esta computadora"
    while :; do
        read -r -p "IP de Tailscale del servidor (la ves en su POS › Configuración › Celular): " ipr
        ipr="${ipr#http://}"; ipr="${ipr#https://}"; ipr="${ipr%%/*}"
        case "$ipr" in *:*) REMOTO="http://$ipr" ;; *) REMOTO="http://$ipr:3000" ;; esac
        if curl -sf -m 8 "$REMOTO/api/health" >/dev/null; then bien "El POS de $REMOTO contesta"; break; fi
        aviso "No contesta $REMOTO (¿prendido, con el POS encendido y Tailscale activo allá y aquí?)."
        pregunta "¿Guardarlo de todos modos?" n && break
    done
    printf '%s\n' "# Servidor del POS que usa esta computadora (sin este archivo = esta misma)" "SERVIDOR=$REMOTO" > "$RAIZ/servidor.conf"
    # Aquí no corre un servidor propio.
    systemctl --user disable --now pos-laser >/dev/null 2>&1 || true

    azul "5/6 Acceso en el menú de aplicaciones"
    fish "$RAIZ/instalar-acceso.fish"

    azul "6/6 TraceDraw: bandeja del servidor"
    echo "Para que TraceDraw mande al POS del servidor, se abre su carpeta compartida (usuario «puntocorte»)."
    if pregunta "¿Configurarlo ahora?" s; then
        fish "$RAIZ/montar-carpeta.fish" --guardar "${REMOTO#http://}" || aviso "No se pudo abrir la carpeta. Después: fish montar-carpeta.fish --guardar ${REMOTO#http://}"
    fi
fi

# ------------------------------------------------------------------ resumen
PUERTO=3000
[ -f "$RAIZ/pos/servidor/.env" ] && PUERTO="$(grep -E '^PORT=' "$RAIZ/pos/servidor/.env" | tail -1 | cut -d= -f2)"
PUERTO="${PUERTO:-3000}"
echo
printf '\033[1;32m'
echo "══════════════════════ LISTO ══════════════════════"
printf '\033[0m'
echo "Abrir el POS:  busca «Punto de corte» en el menú, o  ./punto-corte"
if [ "$PAPEL" = cliente ]; then
    echo "Esta computadora usa el POS de $REMOTO (para cambiarlo: menú Servidor › Elegir servidor…)."
    exit 0
fi
echo "En el navegador de esta computadora: http://127.0.0.1:$PUERTO/app/"
if [ -f "$RAIZ/base-datos/primer-acceso.txt" ]; then
    echo
    sed 's/^/  /' "$RAIZ/base-datos/primer-acceso.txt"
    echo "  Cámbiala después:  fish base-datos/cambiar-clave.fish"
fi
echo
if [ -n "$TS_IP" ]; then
    echo "Teléfono (Android):"
    echo "  1. Instala Tailscale (Play Store) y entra con la MISMA cuenta. Déjalo en «Activo»."
    echo "     En Ajustes › Apps › Tailscale › Batería pon «Sin restricciones»."
    echo "  2. Con el POS encendido, abre en el navegador del teléfono:"
    echo "        http://$TS_IP:$PUERTO/app/punto-corte.apk"
    echo "     e instala la app (acepta instalar apps de origen desconocido)."
    echo "  3. Abre «Punto de corte» y escribe:  http://$TS_IP:$PUERTO"
    [ "$SERVICIO" = si ] || echo "  (La ventana del POS debe estar abierta para que el teléfono entre.)"
else
    echo "Teléfono: cuando conectes Tailscale (sudo tailscale up), el POS te dice la dirección en"
    echo "Configuración › Celular."
fi
echo
if [ -f "$RAIZ/compartir.conf" ]; then
    echo "Carpeta compartida: \\\\$TS_IP\\PuntoCorte (Windows) · smb://$TS_IP/PuntoCorte"
    echo "  usuario puntocorte, clave: $(grep '^CLAVE=' "$RAIZ/compartir.conf" | cut -d= -f2-)"
    echo
fi
echo "TraceDraw: carga juntos tracedraw-scripts/panel/PosLaser.bas y frmPOS.frm y corre la macro PanelPOS."
echo "           (Instrucciones en tracedraw-scripts/LEEME.md)"

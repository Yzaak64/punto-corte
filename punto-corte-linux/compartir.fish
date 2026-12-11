#!/usr/bin/env fish
# Comparte la carpeta «archivos» del POS (bandeja de TraceDraw, diseños e imágenes de los tickets)
# para abrirla y modificarla desde otras computadoras o el teléfono, SOLO por Tailscale.
#   - Windows:  \\100.x.x.x\PuntoCorte      - Linux/Mac: smb://100.x.x.x/PuntoCorte
#   - Teléfono: una app de archivos con SMB (por ejemplo CX File Explorer).
# Usuario: puntocorte (la clave la genera este script y la muestra el POS en Configuración › Celular).
# Para dejar de compartir:  fish compartir.fish --quitar
set RAIZ (realpath (dirname (status --current-filename)))
set NOMBRE PuntoCorte
set USUARIO puntocorte
set CONF /etc/samba/smb.conf

if contains -- --quitar $argv
    sudo sed -i '/^# punto-corte: inicio/,/^# punto-corte: fin/d' $CONF
    sudo systemctl reload smb 2>/dev/null; or sudo systemctl reload smbd 2>/dev/null
    rm -f $RAIZ/compartir.conf
    echo "Ya no se comparte la carpeta. (Reinicia el POS para que lo deje de mostrar.)"
    exit 0
end

# 1. Samba
if not command -q smbd
    if command -q pacman
        sudo pacman -S --needed --noconfirm samba; or exit 1
    else if command -q apt-get
        sudo apt-get install -y samba; or exit 1
    else if command -q dnf
        sudo dnf install -y samba; or exit 1
    else
        echo "✗ Instala Samba a mano y vuelve a correr esto."; exit 1
    end
end

# 2. Usuario solo para la carpeta (no puede entrar a la computadora).
if not id $USUARIO >/dev/null 2>&1
    sudo useradd -M -s (command -s nologin; or echo /bin/false) $USUARIO; or exit 1
end
set -l clave
if test -f $RAIZ/compartir.conf
    set clave (grep '^CLAVE=' $RAIZ/compartir.conf | cut -d= -f2-)
end
test -n "$clave"; or set clave (head -c 32 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 12)
printf '%s\n%s\n' $clave $clave | sudo smbpasswd -a -s $USUARIO >/dev/null; or exit 1
sudo smbpasswd -e $USUARIO >/dev/null

# 3. La carpeta compartida: solo para direcciones de Tailscale (100.64.0.0/10) y esta computadora.
mkdir -p $RAIZ/archivos/bandeja $RAIZ/archivos/tickets
if not test -f $CONF
    printf '%s\n' "[global]" "   workgroup = WORKGROUP" "   server string = %h" "   map to guest = never" "   server min protocol = SMB2" | sudo tee $CONF >/dev/null
end
sudo sed -i '/^# punto-corte: inicio/,/^# punto-corte: fin/d' $CONF
printf '%s\n' \
    "# punto-corte: inicio (lo escribe compartir.fish de Punto de corte)" \
    "[$NOMBRE]" \
    "   path = $RAIZ/archivos" \
    "   valid users = $USUARIO" \
    "   force user = $USER" \
    "   force group = "(id -gn) \
    "   read only = no" \
    "   browseable = yes" \
    "   create mask = 0664" \
    "   directory mask = 0775" \
    "   hosts allow = 100.64.0.0/10 127.0.0.1" \
    "   hosts deny = 0.0.0.0/0" \
    "# punto-corte: fin" | sudo tee -a $CONF >/dev/null
testparm -s $CONF >/dev/null 2>&1; or begin; echo "✗ La configuración de Samba quedó mal: revisa $CONF"; exit 1; end

set -l servicio smb
systemctl list-unit-files smbd.service >/dev/null 2>&1; and set servicio smbd
sudo systemctl enable --now $servicio >/dev/null; or exit 1
sudo systemctl restart $servicio

# 4. Firewall (si hay uno encendido): abrir SMB solo en la interfaz de Tailscale.
if command -q ufw; and sudo ufw status | grep -q 'Status: active'
    sudo ufw allow in on tailscale0 to any port 445 proto tcp >/dev/null
end
if command -q firewall-cmd; and sudo firewall-cmd --state >/dev/null 2>&1
    sudo firewall-cmd --permanent --zone=trusted --add-interface=tailscale0 >/dev/null
    sudo firewall-cmd --reload >/dev/null
end

printf '%s\n' "COMPARTIDA=$NOMBRE" "USUARIO=$USUARIO" "CLAVE=$clave" >$RAIZ/compartir.conf
chmod 600 $RAIZ/compartir.conf
set -l ip (tailscale ip -4 2>/dev/null | head -1)
test -n "$ip"; or set ip 100.x.x.x
echo
echo "✓ Carpeta compartida por Tailscale"
echo "  Windows:   \\\\$ip\\$NOMBRE"
echo "  Linux/Mac: smb://$ip/$NOMBRE"
echo "  Usuario:   $USUARIO"
echo "  Clave:     $clave"
echo "  TraceDraw en otra PC: en el panel, Carpeta bandeja = \\\\$ip\\$NOMBRE\\bandeja (Windows)"
echo "  (Reinicia el POS para que aparezca en Configuración › Celular.)"

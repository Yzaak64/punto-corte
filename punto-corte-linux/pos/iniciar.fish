#!/usr/bin/env fish
# Arranca el POS: enciende la base de datos (si hace falta), prepara la configuración
# con las rutas de esta carpeta y corre el servidor. Se detiene con Ctrl+C.

set POS (realpath (dirname (status --current-filename)))
set RAIZ (realpath $POS/..)
set SERV $POS/servidor
set ENV $SERV/.env

# 1. Base de datos
fish $RAIZ/base-datos/iniciar.fish; or exit 1
source $RAIZ/base-datos/comun.fish

# 2. Configuración: se conservan la clave de sesión, el puerto y la red; las rutas se
#    recalculan cada vez, así la carpeta se puede mover a otro lugar.
function valor --argument-names nombre defecto
    set -l v
    test -f $ENV; and set v (grep -E "^$nombre=" $ENV | tail -1 | cut -d= -f2-)
    test -n "$v"; and echo $v; or echo $defecto
end
set -l secreto (valor JWT_SECRET (head -c 48 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 48))
set -l puerto (valor PORT 3000)
set -l red (valor BIND_ADDR 127.0.0.1)
# Tailscale: si está encendido, el servidor también escucha en su IP (100.x.x.x) para el celular
# y otras PCs de tu red de Tailscale. Para no usarlo, pon ESCUCHAR_TAILSCALE=no en el .env.
set -l escuchar_ts (valor ESCUCHAR_TAILSCALE si)
set -l ts_ip ""
if test "$escuchar_ts" != no; and command -q tailscale
    set ts_ip (tailscale ip -4 2>/dev/null | head -1)
end
mkdir -p $RAIZ/archivos/bandeja $RAIZ/archivos/tickets
# Carpeta compartida (la configura compartir.fish).
function conf --argument-names nombre
    test -f $RAIZ/compartir.conf; and grep -E "^$nombre=" $RAIZ/compartir.conf | tail -1 | cut -d= -f2-
end
printf '%s\n' \
    "# Lo genera pos/iniciar.fish. Puedes cambiar PORT, BIND_ADDR y ESCUCHAR_TAILSCALE (si/no)." \
    "DATABASE_URL="(bd_url) \
    "PORT=$puerto" \
    "BIND_ADDR=$red" \
    "JWT_SECRET=$secreto" \
    "STORAGE_DIR=$RAIZ/archivos" \
    "BANDEJA_DIR=$RAIZ/archivos/bandeja" \
    "MAX_UPLOAD_MB=100" \
    "NESTBOLT_BIN=$RAIZ/nestbolt/bin/nestbolt" \
    "UI_DIR=$POS/pos-laser-v2" \
    "BD_DIR=$RAIZ/base-datos" \
    "ESCUCHAR_TAILSCALE=$escuchar_ts" \
    "TAILSCALE_IP=$ts_ip" \
    "COMPARTIDA="(conf COMPARTIDA) \
    "COMPARTIDA_USUARIO="(conf USUARIO) \
    "COMPARTIDA_CLAVE="(conf CLAVE) >$ENV
chmod 600 $ENV

# 3. Los scripts de TraceDraw apuntan a la bandeja de esta carpeta.
for s in $RAIZ/tracedraw-scripts/panel/*.bas
    sed -i "s|^Public Const BANDEJA_POR_DEFECTO As String = .*|Public Const BANDEJA_POR_DEFECTO As String = \"$RAIZ/archivos/bandeja\"\r|" $s
end

# 4. Respaldos automáticos: se programan solos la primera vez.
if not test -f ~/.config/systemd/user/punto-corte-respaldo.timer; and command -q systemctl
    fish $RAIZ/instalar-respaldos.fish
end

chmod +x $SERV/bin/server $RAIZ/nestbolt/bin/nestbolt 2>/dev/null
if ldd $SERV/bin/server 2>/dev/null | grep -q "not found"
    echo "✗ El servidor no puede arrancar en esta computadora: corre ./compilar.fish"
    exit 1
end

set_color --bold green
echo "• POS listo en http://127.0.0.1:$puerto/app/"
test -n "$ts_ip"; and echo "• En tu red de Tailscale: http://$ts_ip:$puerto/app/"
set_color normal
cd $SERV
exec $SERV/bin/server

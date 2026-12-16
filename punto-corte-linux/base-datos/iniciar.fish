#!/usr/bin/env fish
# Base de datos privada del POS (PostgreSQL dentro de esta carpeta).
# La primera vez la crea con todas las tablas; después solo la enciende.
# Se puede correr las veces que sea: si ya está encendida, no hace nada.

source (dirname (status --current-filename))/comun.fish

function aviso
    set_color red
    echo "✗ $argv"
    set_color normal
    exit 1
end

for p in initdb pg_ctl psql
    bd_programa $p >/dev/null; or aviso "Falta PostgreSQL. Instálalo con: sudo pacman -S --needed postgresql"
end

mkdir -p $BD_SOCKET

# 1. Crear la base la primera vez
if not test -f $BD_DATOS/PG_VERSION
    echo "• Creando la base de datos por primera vez…"
    $BD_INITDB -D $BD_DATOS -U $BD_USUARIO --auth=trust -E UTF8 --locale=C >$BD_DIR/initdb.log 2>&1
    or aviso "No se pudo crear la base. Revisa $BD_DIR/initdb.log"
    # Solo por socket local: nadie desde la red puede conectarse directo a la base.
    printf '%s\n' "listen_addresses = ''" "port = $BD_PUERTO" "unix_socket_directories = '$BD_SOCKET'" >>$BD_DATOS/postgresql.conf
end

# 2. Encender
if not bd_corriendo
    $BD_PGCTL -D $BD_DATOS -l $BD_DIR/registro.log -o "-p $BD_PUERTO -k '$BD_SOCKET'" -w -t 30 start >/dev/null
    or aviso "La base no encendió. Revisa $BD_DIR/registro.log (¿el puerto $BD_PUERTO está ocupado? cámbialo en base-datos/puerto.txt)"
end

# 3. Tablas
if not bd_psql -d postgres -qAtc "SELECT 1 FROM pg_database WHERE datname = '$BD_NOMBRE'" | grep -q 1
    bd_psql -d postgres -qc "CREATE DATABASE $BD_NOMBRE" >/dev/null; or aviso "No se pudo crear la base $BD_NOMBRE"
end
if test -z (bd_psql -d $BD_NOMBRE -qAtc "SELECT to_regclass('public.tickets')")
    echo "• Creando las tablas…"
    bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/000_base.sql >/dev/null 2>$BD_DIR/esquema.log
    or aviso "No se pudieron crear las tablas. Revisa $BD_DIR/esquema.log"
end
# Antes de aplicar cambios de una versión nueva, un respaldo de cómo estaba (respaldos/antes-de-actualizar/).
set -l VERSION_ESQUEMA 019
set -l version_actual (cat $BD_DIR/version-esquema.txt 2>/dev/null)
if test "$version_actual" != $VERSION_ESQUEMA
    set -l hay_datos (bd_psql -d $BD_NOMBRE -qAtc "SELECT count(*) FROM tickets" 2>/dev/null)
    if test -n "$hay_datos"; and test "$hay_datos" -gt 0
        echo "• Versión nueva: respaldo de la base antes de actualizarla…"
        fish $BD_DIR/respaldo-auto.fish antes-de-actualizar >/dev/null
    end
end

# La migración se aplica siempre: solo agrega lo que falte (sirve también para bases importadas).
bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/010_flujo_v2_diseno_pedaceria.sql >/dev/null 2>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/011_bitacora_pendientes_unidades_roles.sql >/dev/null 2>>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/012_material_por_comprar.sql >/dev/null 2>>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/013_maquinas_y_acomodo_manual.sql >/dev/null 2>>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/014_apartado_parcial_placas.sql >/dev/null 2>>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/015_color_material_y_tracedraw.sql >/dev/null 2>>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/016_historial_placas.sql >/dev/null 2>>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/017_bajas_de_placas.sql >/dev/null 2>>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/018_costos_separados_y_etiqueta_placas.sql >/dev/null 2>>$BD_DIR/esquema.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/019_merma_por_material_y_revision_pedaceria.sql >/dev/null 2>>$BD_DIR/esquema.log
and echo $VERSION_ESQUEMA >$BD_DIR/version-esquema.txt
or aviso "No se pudo actualizar la base. Revisa $BD_DIR/esquema.log"

# 4. Primer usuario (solo si no hay ninguno). Lo pide instalar.sh (POS_ADMIN_*); si no, se crea
#    con una contraseña al azar que se muestra y se guarda en base-datos/primer-acceso.txt.
if test (bd_psql -d $BD_NOMBRE -qAtc "SELECT count(*) FROM usuarios") = 0
    set -l nombre Administrador
    set -q POS_ADMIN_NOMBRE; and test -n "$POS_ADMIN_NOMBRE"; and set nombre $POS_ADMIN_NOMBRE
    set -l correo admin@taller.local
    set -q POS_ADMIN_CORREO; and test -n "$POS_ADMIN_CORREO"; and set correo $POS_ADMIN_CORREO
    set -l clave (head -c 32 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 12)
    set -q POS_ADMIN_CLAVE; and test -n "$POS_ADMIN_CLAVE"; and set clave $POS_ADMIN_CLAVE
    set -l q_nombre (string replace -a "'" "''" -- $nombre)
    set -l q_correo (string replace -a "'" "''" -- $correo)
    set -l q_clave (string replace -a "'" "''" -- $clave)
    bd_psql -d $BD_NOMBRE -qc "INSERT INTO usuarios (nombre, email, password_hash, rol) VALUES ('$q_nombre', '$q_correo', '$q_clave', 'admin')" >/dev/null
    if not set -q POS_ADMIN_CLAVE
        printf '%s\n' "Primer acceso al POS" "Correo:     $correo" "Contraseña: $clave" >$BD_DIR/primer-acceso.txt
        chmod 600 $BD_DIR/primer-acceso.txt
        set_color --bold yellow
        echo
        echo "  Usuario creado para entrar al POS"
        echo "  Correo:     $correo"
        echo "  Contraseña: $clave"
        echo "  (guardado en base-datos/primer-acceso.txt; cámbiala en el POS › Usuarios)"
        set_color normal
        echo
    end
end

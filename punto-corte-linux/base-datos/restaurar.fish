#!/usr/bin/env fish
# Vuelve la base del POS a un respaldo.
#   ./base-datos/restaurar.fish base-datos/respaldos/diario/2026-12-09_2330.dump
# Antes guarda un respaldo de cómo está ahora (respaldos/antes-de-restaurar/), por si te equivocas de fecha.
# La base actual no se borra: queda como pos_laser_anterior_<fecha> (se guardan las 2 últimas).

source (dirname (realpath (status --current-filename)))/comun.fish
set -l archivo $argv[1]
if test -z "$archivo"; or not test -f "$archivo"
    echo "Uso: ./base-datos/restaurar.fish <archivo .dump>"
    echo "Respaldos disponibles:"
    set -l lista $BD_DIR/respaldos/*/*.dump
    printf '  %s\n' $lista[-20..-1]
    exit 1
end
set archivo (realpath $archivo)
if not contains -- --si $argv
    read -P "¿Restaurar $archivo? Los cambios hechos después de ese respaldo se perderán (quedan en el respaldo de antes de restaurar). Escribe SI: " r
    test "$r" = SI; or begin; echo "Cancelado."; exit 1; end
end

bd_corriendo; or $BD_PGCTL -D $BD_DATOS -l $BD_DIR/postgres.log -o "-p $BD_PUERTO -k '$BD_SOCKET'" -w start >/dev/null; or exit 1

fish $BD_DIR/respaldo-auto.fish antes-de-restaurar; or begin
    echo "✗ No se pudo respaldar el estado actual; no se restauró nada."
    exit 1
end

set -l nueva pos_laser_restaurando
bd_psql -d postgres -qc "DROP DATABASE IF EXISTS $nueva" >/dev/null 2>&1
bd_psql -d postgres -qc "CREATE DATABASE $nueva"; or exit 1
$BD_PGRESTORE -h $BD_SOCKET -p $BD_PUERTO -U $BD_USUARIO --no-owner -d $nueva $archivo 2>$BD_DIR/restaurar.log
set -l tickets (bd_psql -d $nueva -qAtc "SELECT count(*) FROM tickets" 2>/dev/null)
if test -z "$tickets"
    bd_psql -d postgres -qc "DROP DATABASE IF EXISTS $nueva" >/dev/null
    echo "✗ El respaldo no se pudo leer. Detalles en $BD_DIR/restaurar.log. No se cambió nada."
    exit 1
end
# Si el respaldo es de una versión anterior, se le agregan las tablas nuevas.
bd_psql -d $nueva -q -f $BD_DIR/esquema/010_flujo_v2_diseno_pedaceria.sql >/dev/null 2>>$BD_DIR/restaurar.log
bd_psql -d $nueva -q -f $BD_DIR/esquema/011_bitacora_pendientes_unidades_roles.sql >/dev/null 2>>$BD_DIR/restaurar.log
bd_psql -d $nueva -q -f $BD_DIR/esquema/012_material_por_comprar.sql >/dev/null 2>>$BD_DIR/restaurar.log
bd_psql -d $nueva -q -f $BD_DIR/esquema/013_maquinas_y_acomodo_manual.sql >/dev/null 2>>$BD_DIR/restaurar.log
bd_psql -d $nueva -q -f $BD_DIR/esquema/014_apartado_parcial_placas.sql >/dev/null 2>>$BD_DIR/restaurar.log
bd_psql -d $nueva -q -f $BD_DIR/esquema/015_color_material_y_tracedraw.sql >/dev/null 2>>$BD_DIR/restaurar.log
bd_psql -d $nueva -q -f $BD_DIR/esquema/016_historial_placas.sql >/dev/null 2>>$BD_DIR/restaurar.log
bd_psql -d $nueva -q -f $BD_DIR/esquema/017_bajas_de_placas.sql >/dev/null 2>>$BD_DIR/restaurar.log

# Cambio: la actual pasa a "anterior" y la restaurada toma su lugar.
set -l anterior pos_laser_anterior_(date +%Y%m%d%H%M%S)
bd_psql -d postgres -qAt -c "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '$BD_NOMBRE' AND pid <> pg_backend_pid()" >/dev/null
bd_psql -d postgres -qc "ALTER DATABASE $BD_NOMBRE RENAME TO $anterior"
and bd_psql -d postgres -qc "ALTER DATABASE $nueva RENAME TO $BD_NOMBRE"
or begin
    echo "✗ No se pudo hacer el cambio de base. Revisa que el POS no esté a medio guardar e inténtalo otra vez."
    exit 1
end
for vieja in (bd_psql -d postgres -qAtc "SELECT datname FROM pg_database WHERE datname LIKE 'pos_laser_anterior_%' ORDER BY datname DESC OFFSET 2")
    bd_psql -d postgres -qc "DROP DATABASE IF EXISTS $vieja" >/dev/null
end
echo "✓ Restaurado ($tickets tickets). La base de antes quedó como $anterior."

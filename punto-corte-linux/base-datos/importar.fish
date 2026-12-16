#!/usr/bin/env fish
# Trae tus datos de antes a la base del POS. Reemplaza lo que haya ahora (antes guarda un respaldo).
#
#   Desde otra base:      ./importar.fish "postgres://usuario:contraseña@localhost/pos_laser"
#   Desde un respaldo:    ./importar.fish /ruta/al/respaldo.sql
#
# Detén el POS antes (Ctrl+C en su terminal).
source (dirname (status --current-filename))/comun.fish

if test (count $argv) -ne 1
    echo "Uso: ./importar.fish \"postgres://usuario:contraseña@host/base\"   o   ./importar.fish respaldo.sql"
    exit 1
end
set -l origen $argv[1]

bd_corriendo; or fish $BD_DIR/iniciar.fish; or exit 1

set -l volcado
if test -f $origen
    set volcado $origen
else
    set volcado (mktemp --suffix=.sql)
    echo "• Copiando la base de origen…"
    $BD_PGDUMP --no-owner --no-privileges $origen >$volcado
    or begin
        echo "✗ No se pudo leer la base de origen. Revisa la URL y que esa base esté encendida."
        exit 1
    end
end

echo "• Respaldando lo que hay ahora…"
fish $BD_DIR/respaldar.fish; or exit 1

echo "• Reemplazando los datos…"
bd_psql -d postgres -qc "DROP DATABASE IF EXISTS $BD_NOMBRE WITH (FORCE)" >/dev/null
bd_psql -d postgres -qc "CREATE DATABASE $BD_NOMBRE" >/dev/null
bd_psql -d $BD_NOMBRE -q -f $volcado >$BD_DIR/importar.log 2>&1
grep -i "error" $BD_DIR/importar.log | head -5

echo "• Agregando las tablas nuevas…"
bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/010_flujo_v2_diseno_pedaceria.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/011_bitacora_pendientes_unidades_roles.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/012_material_por_comprar.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/013_maquinas_y_acomodo_manual.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/014_apartado_parcial_placas.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/015_color_material_y_tracedraw.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/016_historial_placas.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/017_bajas_de_placas.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/018_costos_separados_y_etiqueta_placas.sql >/dev/null 2>>$BD_DIR/importar.log
and bd_psql -d $BD_NOMBRE -q -v ON_ERROR_STOP=1 -f $BD_DIR/esquema/019_merma_por_material_y_revision_pedaceria.sql >/dev/null 2>>$BD_DIR/importar.log
or begin
    echo "✗ Falló la actualización. Detalles en $BD_DIR/importar.log"
    exit 1
end
echo "Listo: datos importados. Arranca el POS con ./iniciar.fish"

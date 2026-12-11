#!/usr/bin/env fish
# Junta la información para encontrar un error. Copia todo lo que salga y mándalo.
set -l RAIZ (realpath (dirname (status --current-filename)))
source $RAIZ/base-datos/comun.fish
echo "=== Carpeta: $RAIZ"
echo "=== Procesos del POS (debe haber uno solo de cada uno)"
pgrep -fa "pos/servidor/bin/server|punto-corte|postgres -D" | grep -v diagnostico
echo "=== Puerto 3000"
if command -q ss
    ss -ltnp 2>/dev/null | grep ':3000'; or echo "  (nadie escucha en 3000)"
end
echo "=== PostgreSQL"
$BD_PSQL --version 2>/dev/null; or echo "  psql no está instalado"
bd_corriendo; and echo "  base encendida"; or echo "  base apagada"
echo "=== Versión del esquema: "(cat $RAIZ/base-datos/version-esquema.txt 2>/dev/null; or echo "sin archivo")
echo "=== Errores al actualizar la base (esquema.log)"
set -l errores (grep -iE "error|fatal" $RAIZ/base-datos/esquema.log 2>/dev/null | tail -10)
test (count $errores) -gt 0; and printf '  %s\n' $errores; or echo "  ninguno"
if bd_corriendo
    echo "=== Columnas nuevas"
    bd_psql -d $BD_NOMBRE -qAtc "SELECT 'usuarios.roles: ' || EXISTS (SELECT 1 FROM information_schema.columns WHERE table_name='usuarios' AND column_name='roles')
                                 || ' · bitacora: ' || (to_regclass('public.bitacora') IS NOT NULL)
                                 || ' · materiales.en_catalogo: ' || EXISTS (SELECT 1 FROM information_schema.columns WHERE table_name='materiales' AND column_name='en_catalogo')"
end
echo "=== Últimas líneas del servidor"
tail -n 25 $RAIZ/pos/registro-servidor.log 2>/dev/null; or echo "  sin registro"
echo "=== Prueba de salud"
curl -s -m 3 http://127.0.0.1:3000/api/health; or echo "  el servidor no responde"
echo

#!/usr/bin/env fish
# Trae a ESTA computadora los datos del POS de otro servidor (base de datos + archivos de los tickets),
# por Tailscale. Úsalo cuando esta computadora pase a ser el servidor.
#   fish traer-datos.fish 100.x.x.x
# Pide el correo y la contraseña de un administrador del POS de allá. Allá no se borra nada; aquí, la
# base que había queda guardada como respaldo (base-datos/respaldos/antes-de-restaurar).
set RAIZ (realpath (dirname (status --current-filename)))
set ip $argv[1]
test -n "$ip"; or read -P "IP de Tailscale del servidor de donde se traen los datos: " ip
set url (string replace -r '/+$' '' -- $ip)
string match -qr '^https?://' -- $url; or set url "http://$url"
string match -qr '://[^/]+:[0-9]+' -- $url; or set url "$url:3000"

if not curl -sf -m 8 $url/api/health >/dev/null
    echo "✗ No contesta el POS en $url (¿prendido, con el POS encendido y Tailscale activo?)."
    exit 1
end
read -P "Correo de un administrador del POS de allá: " correo
read -P "Contraseña: " -s clave
echo
set -l token (curl -sf -m 20 -X POST $url/api/auth/login -H 'Content-Type: application/json' \
    -d (python3 -c 'import json,sys; print(json.dumps({"email": sys.argv[1], "password": sys.argv[2]}))' $correo $clave) \
    | python3 -c 'import json,sys; print(json.load(sys.stdin).get("token",""))' 2>/dev/null)
test -n "$token"; or begin; echo "✗ Correo o contraseña incorrectos (o ese usuario no es administrador)."; exit 1; end

set -l tmp (mktemp -d)
echo "• Respaldo en el servidor de allá…"
curl -sf -m 900 -X POST $url/api/respaldos/ahora -H "Authorization: Bearer $token" >/dev/null
or begin; echo "✗ El servidor de allá no pudo hacer el respaldo (¿está actualizado a esta versión?)."; rm -rf $tmp; exit 1; end
set -l archivo (curl -sf -m 30 $url/api/respaldos -H "Authorization: Bearer $token" | python3 -c '
import json, sys
r = [x for x in json.load(sys.stdin)["respaldos"] if x["capa"] == "manual"]
print(r[0]["archivo"] if r else "")')
test -n "$archivo"; or begin; echo "✗ No encontré el respaldo recién hecho."; rm -rf $tmp; exit 1; end
echo "• Descargando la base ($archivo)…"
curl -sf -m 1800 -o $tmp/datos.dump -G $url/api/respaldos/descargar --data-urlencode "archivo=$archivo" -H "Authorization: Bearer $token"
or begin; echo "✗ No se pudo descargar la base."; rm -rf $tmp; exit 1; end
echo "• Descargando los archivos de los tickets (puede tardar)…"
curl -sf -m 7200 -o $tmp/archivos.tar $url/api/respaldos/archivos.tar -H "Authorization: Bearer $token"
or begin; echo "✗ No se pudieron descargar los archivos."; rm -rf $tmp; exit 1; end

echo "• Poniendo la base en esta computadora…"
fish $RAIZ/base-datos/restaurar.fish $tmp/datos.dump --si
or begin; echo "✗ No se pudo poner la base. Esta computadora sigue como estaba."; rm -rf $tmp; exit 1; end
mkdir -p $RAIZ/archivos
tar -xf $tmp/archivos.tar -C $RAIZ/archivos
or echo "! Los archivos no se pudieron descomprimir todos; revisa $RAIZ/archivos"
rm -rf $tmp
echo "✓ Datos traídos de $url. Entra con los usuarios de allá."

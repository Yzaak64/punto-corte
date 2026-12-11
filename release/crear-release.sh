#!/bin/bash
# Crea los instaladores de una versión y (con --publicar) la Release de GitHub.
#   release/crear-release.sh            → versión del archivo VERSION
#   release/crear-release.sh 2.1.0 --publicar
# Resultado en dist/:
#   PuntoCorte-Setup-<v>.exe            instalador de Windows (NSIS)
#   punto-corte-linux-<v>.run           instalador de Linux (makeself)
#   punto-corte-<v>.apk                 app de Android
#   punto-corte-windows-<v>.zip / punto-corte-linux-<v>.tar.gz   (sin instalador, por si se prefieren)
# Hace falta: makensis (NSIS), makeself, zip; y gh para publicar.
#   Ubuntu/Debian: sudo apt install nsis makeself zip   ·   Arch/CachyOS: paru -S nsis makeself (AUR)
# (O sin instalar nada: sube una etiqueta vX.Y.Z y GitHub lo hace solo, ver .github/workflows/release.yml)
set -euo pipefail
cd "$(dirname "$0")/.."
RAIZ="$PWD"
VERSION="$(cat VERSION)"
PUBLICAR=0
for a in "$@"; do
    case "$a" in --publicar) PUBLICAR=1 ;; *) VERSION="${a#v}" ;; esac
done
for h in makensis makeself zip; do command -v $h >/dev/null || { echo "✗ Falta $h (ver la cabecera de este script)"; exit 1; }; done
case "$VERSION" in [0-9]*.[0-9]*.[0-9]*) ;; *) echo "✗ Versión no válida: $VERSION (ejemplo 2.1.0)"; exit 1 ;; esac

rm -rf dist && mkdir -p dist
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT

echo "• Windows: instalador"
makensis -V2 -DVERSION="$VERSION" -DORIGEN="$PWD/punto-corte-windows" -DSALIDA="$PWD/dist/PuntoCorte-Setup-$VERSION.exe" release/punto-corte.nsi

echo "• Linux: instalador .run"
mkdir -p "$TMP/run"
cp -a punto-corte-linux "$TMP/run/" && cp release/instalar-run.sh "$TMP/run/"
makeself --quiet --nox11 "$TMP/run" "dist/punto-corte-linux-$VERSION.run" "Punto de corte $VERSION" ./instalar-run.sh

echo "• Android"
cp android/punto-corte.apk "dist/punto-corte-$VERSION.apk"

echo "• Paquetes sin instalador"
mkdir -p "$TMP/p" && cp -a "$RAIZ/punto-corte-windows" "$TMP/p/punto-corte"
(cd "$TMP/p" && zip -qr "$RAIZ/dist/punto-corte-windows-$VERSION.zip" punto-corte)
tar -czf "dist/punto-corte-linux-$VERSION.tar.gz" --transform "s,^punto-corte-linux,punto-corte," punto-corte-linux
(cd dist && sha256sum * > SHA256SUMS.txt)
ls -lh dist

if [ $PUBLICAR = 1 ]; then
    command -v gh >/dev/null || { echo "✗ Falta gh"; exit 1; }
    cat > "$TMP/notas.md" <<NOTAS
## Punto de corte $VERSION

**Windows 10/11:** descarga \`PuntoCorte-Setup-$VERSION.exe\` y ábrelo. Instala en \`C:\PuntoCorte\` y abre la configuración
(Tailscale, servidor o cliente, administrador). Si ya lo tenías, actualiza sin tocar tus datos.

**Linux:** descarga \`punto-corte-linux-$VERSION.run\` y en una terminal:
\`\`\`
bash punto-corte-linux-$VERSION.run
\`\`\`
Instala en \`~/punto-corte\` y abre la instalación guiada (o actualiza si ya estaba).

**Android:** \`punto-corte-$VERSION.apk\` (o desde el servidor: \`http://IP-DEL-SERVIDOR:3000/app/punto-corte.apk\`).

Antes: crea tu cuenta de Tailscale (https://tailscale.com) y usa la misma en todos los dispositivos.
NOTAS
    gh release create "v$VERSION" dist/* --title "Punto de corte $VERSION" --notes-file "$TMP/notas.md"
fi

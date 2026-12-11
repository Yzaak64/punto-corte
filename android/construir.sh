#!/bin/bash
# Construye y firma punto-corte.apk con las herramientas de Debian (sin Gradle).
set -e
cd "$(dirname "$0")"
SDK=/usr/lib/android-sdk/platforms/android-23/android.jar
rm -rf out; mkdir -p out/gen out/obj
aapt package -f -M AndroidManifest.xml -S res -I $SDK -J out/gen -F out/base.apk
javac -nowarn -Xlint:-options --release 8 -encoding UTF-8 -classpath $SDK -d out/obj $(find src out/gen -name '*.java')
dalvik-exchange --dex --output=out/classes.dex out/obj
(cd out && aapt add base.apk classes.dex >/dev/null)
zipalign -f 4 out/base.apk out/alineado.apk
# La firma es TUYA: se crea la primera vez (firma.keystore + firma.clave) y no se sube a GitHub.
# Guárdala: sin ella el teléfono no acepta actualizaciones de la app (habría que desinstalarla).
if [ ! -f firma.keystore ]; then
    head -c 32 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 24 > firma.clave
    chmod 600 firma.clave
    keytool -genkeypair -keystore firma.keystore -alias puntocorte -keyalg RSA -keysize 2048 -validity 36500 \
       -storepass "$(cat firma.clave)" -keypass "$(cat firma.clave)" -dname "CN=Punto de corte, O=Taller, C=MX" >/dev/null 2>&1
fi
CLAVE="$(cat firma.clave)"
apksigner sign --ks firma.keystore --ks-key-alias puntocorte --ks-pass "pass:$CLAVE" --key-pass "pass:$CLAVE" --out out/punto-corte.apk out/alineado.apk
apksigner verify --print-certs out/punto-corte.apk | head -2
ls -la out/punto-corte.apk

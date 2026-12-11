#!/usr/bin/env fish
# Respaldo por capas de la base del POS (y de la carpeta archivos/).
#
#   ./base-datos/respaldo-auto.fish            → automático: diario; domingo también semanal;
#                                                día 1 también mensual; 1 de enero también anual.
#   ./base-datos/respaldo-auto.fish manual     → un respaldo "manual" (botón Respaldar ahora).
#   ./base-datos/respaldo-auto.fish antes-de-actualizar
#
# Cuántos se guardan: diario 7, semanal 5, mensual 12, anual todos, manual 10, antes-de-* 3.
# Cada respaldo se comprueba restaurándolo en una base temporal; si falla, avisa en el POS.
# Si hay una memoria USB con una carpeta "punto-corte-respaldos", se copia ahí también.

source (dirname (realpath (status --current-filename)))/comun.fish
set -l RAIZ (realpath $BD_DIR/..)
set -l R $BD_DIR/respaldos
set -l modo $argv[1]
test -z "$modo"; and set modo auto
set -l fecha (date +%Y-%m-%d_%H%M)
mkdir -p $R

function guardar_estado --argument-names ok mensaje
    set -l f $BD_DIR/respaldos/estado.json
    printf '{"fecha": "%s", "ok": %s, "mensaje": "%s"}\n' (date '+%Y-%m-%d %H:%M') $ok (string replace -a '"' "'" -- $mensaje) >$f
end

function avisar_en_pos --argument-names titulo mensaje
    bd_psql -d $BD_NOMBRE -qc "INSERT INTO notificaciones (tipo, titulo, mensaje) VALUES ('respaldo', '$titulo', '"(string replace -a "'" "''" -- $mensaje)"')" >/dev/null 2>&1
end

# La base puede estar apagada (app cerrada): se enciende solo para el respaldo.
set -l encendi 0
if not bd_corriendo
    $BD_PGCTL -D $BD_DATOS -l $BD_DIR/postgres.log -o "-p $BD_PUERTO -k '$BD_SOCKET'" -w start >/dev/null
    or begin
        guardar_estado false "No se pudo encender la base de datos para respaldar"
        exit 1
    end
    set encendi 1
end


set -l tmp $R/.en-proceso.dump
set -l ok 1
set -l mensaje ""
$BD_PGDUMP -h $BD_SOCKET -p $BD_PUERTO -U $BD_USUARIO -Fc --no-owner --no-privileges -f $tmp $BD_NOMBRE 2>$R/ultimo-error.log
or begin
    set ok 0
    set mensaje "pg_dump falló: "(tail -1 $R/ultimo-error.log)
end

# Comprobación: el respaldo se restaura en una base temporal y se cuentan los tickets.
if test $ok = 1
    set -l verif pos_laser_verificacion
    bd_psql -d postgres -qc "DROP DATABASE IF EXISTS $verif" >/dev/null 2>&1
    bd_psql -d postgres -qc "CREATE DATABASE $verif" >/dev/null 2>>$R/ultimo-error.log
    and $BD_PGRESTORE -h $BD_SOCKET -p $BD_PUERTO -U $BD_USUARIO --no-owner -d $verif $tmp 2>>$R/ultimo-error.log
    set -l tickets (bd_psql -d $verif -qAtc "SELECT count(*) FROM tickets" 2>/dev/null)
    set -l originales (bd_psql -d $BD_NOMBRE -qAtc "SELECT count(*) FROM tickets" 2>/dev/null)
    bd_psql -d postgres -qc "DROP DATABASE IF EXISTS $verif" >/dev/null 2>&1
    if test -z "$tickets"; or test "$tickets" != "$originales"
        set ok 0
        set mensaje "El respaldo no se pudo comprobar (tickets: '$tickets' de '$originales')"
    end
end

if test $ok = 0
    rm -f $tmp
    guardar_estado false $mensaje
    avisar_en_pos "⚠️ Falló el respaldo" $mensaje
    test $encendi = 1; and not pgrep -f "$RAIZ/pos/servidor/bin/server" >/dev/null; and $BD_PGCTL -D $BD_DATOS -m fast stop >/dev/null
    echo "✗ $mensaje"
    exit 1
end

# Capas que tocan hoy.
set -l capas
switch $modo
    case auto
        set capas diario
        test (date +%u) = 7; and set -a capas semanal
        test (date +%d) = 01; and set -a capas mensual
        test (date +%m-%d) = 01-01; and set -a capas anual
    case '*'
        set capas $modo
end

function conservar --argument-names carpeta cuantos
    test "$cuantos" = 0; and return
    # Los nombres llevan la fecha (AAAA-MM-DD_HHMM): en orden alfabético, los más viejos van primero.
    set -l todos $carpeta/*.dump
    set -l sobran
    test (count $todos) -gt $cuantos; and set sobran $todos[1..(math (count $todos) - $cuantos)]
    test (count $sobran) -gt 0; and rm -f $sobran
end

for capa in $capas
    mkdir -p $R/$capa
    cp $tmp $R/$capa/$fecha.dump
    switch $capa
        case diario;  conservar $R/$capa 7
        case semanal; conservar $R/$capa 5
        case mensual; conservar $R/$capa 12
        case anual;   conservar $R/$capa 0
        case manual;  conservar $R/$capa 10
        case '*';     conservar $R/$capa 3
    end
end
rm -f $tmp
set -l tam (du -h $R/$capas[1]/$fecha.dump | cut -f1)

# Archivos (imágenes y diseños): copia incremental; lo que no cambió no ocupa espacio otra vez.
set -l nota_archivos ""
if test $modo = auto; and test -d $RAIZ/archivos
    if command -q rsync
        set -l A $R/archivos
        mkdir -p $A
        set -l instantaneas $A/20*
        set -l previo $instantaneas[-1]
        set -l destino $A/(date +%Y-%m-%d)
        if test -n "$previo"; and test "$previo" != "$destino"
            rsync -a --delete --exclude bandeja --link-dest=$previo $RAIZ/archivos/ $destino/
        else
            rsync -a --delete --exclude bandeja $RAIZ/archivos/ $destino/
        end
        set -l instantaneas $A/20*
        set -l viejos
        test (count $instantaneas) -gt 7; and set viejos $instantaneas[1..(math (count $instantaneas) - 7)]
        test (count $viejos) -gt 0; and rm -rf $viejos
    else
        set nota_archivos " (sin copia de archivos: instala rsync)"
    end
end

# Memoria USB o disco externo con la carpeta "punto-corte-respaldos".
set -l nota_usb ""
for usb in /run/media/$USER/*/punto-corte-respaldos /media/$USER/*/punto-corte-respaldos
    test -d $usb; or continue
    if command -q rsync
        rsync -a $R/ $usb/ --exclude '.en-proceso.dump'
    else
        cp -ru $R/. $usb/
    end
    and set nota_usb " · copiado a "(basename (dirname $usb))
end

guardar_estado true "Respaldo $capas[1] ($tam) comprobado$nota_usb$nota_archivos"
test $encendi = 1; and not pgrep -f "$RAIZ/pos/servidor/bin/server" >/dev/null; and $BD_PGCTL -D $BD_DATOS -m fast stop >/dev/null
echo "✓ Respaldo $fecha en: $capas ($tam, comprobado)$nota_usb$nota_archivos"

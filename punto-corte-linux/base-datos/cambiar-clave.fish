#!/usr/bin/env fish
# Cambia (o crea) la contraseña de un usuario del POS.
# Uso:  ./base-datos/cambiar-clave.fish                       → lista los usuarios
#       ./base-datos/cambiar-clave.fish correo nueva-clave    → pone esa contraseña
set -l DIR (dirname (realpath (status --current-filename)))
source $DIR/comun.fish

set -l encendi 0
if not bd_corriendo
    $BD_PGCTL -D $BD_DATOS -l $BD_DIR/postgres.log -o "-p $BD_PUERTO -k '$BD_SOCKET'" -w start >/dev/null; or begin
        echo "No pude encender la base de datos (revisa $BD_DIR/postgres.log)"; exit 1
    end
    set encendi 1
end

if test (count $argv) -lt 2
    echo "Usuarios registrados:"
    bd_psql -d $BD_NOMBRE -c "SELECT id, email AS correo, nombre, rol, activo FROM usuarios ORDER BY id"
    echo "Para cambiar una contraseña:  ./base-datos/cambiar-clave.fish correo nueva-clave"
else
    set -l correo (string replace -a "'" "''" -- $argv[1])
    set -l clave (string replace -a "'" "''" -- $argv[2])
    set -l n (bd_psql -d $BD_NOMBRE -qAtc "UPDATE usuarios SET password_hash = '$clave', activo = TRUE WHERE lower(email) = lower('$correo') RETURNING id" | count)
    if test $n -gt 0
        echo "✓ Contraseña de $argv[1] cambiada. Entra con ella (se guarda cifrada al primer inicio de sesión)."
    else
        bd_psql -d $BD_NOMBRE -qc "INSERT INTO usuarios (nombre, email, password_hash, rol) VALUES ('Administrador', '$correo', '$clave', 'admin')" >/dev/null
        and echo "✓ No existía $argv[1]: lo creé como administrador con esa contraseña."
    end
end

test $encendi = 1; and $BD_PGCTL -D $BD_DATOS -m fast stop >/dev/null

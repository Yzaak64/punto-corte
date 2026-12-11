# Valores compartidos por los scripts de la base de datos. No se ejecuta solo.

set -g BD_DIR (realpath (dirname (status --current-filename)))
set -g BD_DATOS $BD_DIR/datos
set -g BD_NOMBRE pos_laser
set -g BD_USUARIO $USER

# Puerto propio para no chocar con otro PostgreSQL de la computadora.
set -g BD_PUERTO 5433
if test -f $BD_DIR/puerto.txt
    set BD_PUERTO (string trim (cat $BD_DIR/puerto.txt))
end

# Carpeta del socket. Linux limita la ruta del socket (~107 letras): si la carpeta
# es muy larga se usa una en /tmp.
set -g BD_SOCKET $BD_DIR/socket
if test (string length "$BD_SOCKET/.s.PGSQL.$BD_PUERTO") -gt 100
    set BD_SOCKET /tmp/pos-laser-socket-$USER
end

# Programas de PostgreSQL: en CachyOS/Arch están en /usr/bin; en otras distros en /usr/lib/postgresql/*/bin.
function bd_programa --argument-names nombre
    if command -q $nombre
        command -s $nombre
        return
    end
    for d in /usr/lib/postgresql/*/bin /usr/pgsql-*/bin
        if test -x $d/$nombre
            echo $d/$nombre
            return
        end
    end
    return 1
end

# Rutas de los programas (vacías si no están instalados).
set -g BD_PSQL (bd_programa psql)
set -g BD_PGCTL (bd_programa pg_ctl)
set -g BD_INITDB (bd_programa initdb)
set -g BD_PGDUMP (bd_programa pg_dump)
set -g BD_PGRESTORE (bd_programa pg_restore)

function bd_psql
    $BD_PSQL -h $BD_SOCKET -p $BD_PUERTO -U $BD_USUARIO $argv
end

function bd_url
    # Espacios en la ruta se codifican para que la URL siga siendo válida.
    set -l sock (string replace --all ' ' '%20' $BD_SOCKET)
    echo "postgres://$BD_USUARIO@localhost:$BD_PUERTO/$BD_NOMBRE?host=$sock"
end

function bd_corriendo
    test -n "$BD_PGCTL"; and test -d $BD_DATOS; and $BD_PGCTL -D $BD_DATOS status >/dev/null 2>&1
end

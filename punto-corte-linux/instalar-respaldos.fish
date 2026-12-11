#!/usr/bin/env fish
# Programa los respaldos automáticos (lo hace solo pos/iniciar.fish la primera vez; puedes volver a correrlo).
#   - Cada noche a las 23:30 (si la PC estaba apagada, al encenderla).
#   - Al conectar una memoria USB con la carpeta "punto-corte-respaldos", se copian ahí.
# Para quitarlos:  ./instalar-respaldos.fish --quitar
set -l BASE (realpath (dirname (status --current-filename)))
set -l U ~/.config/systemd/user
set -l fish_bin (command -s fish)

if contains -- --quitar $argv
    systemctl --user disable --now punto-corte-respaldo.timer punto-corte-usb.path 2>/dev/null
    rm -f $U/punto-corte-respaldo.{service,timer} $U/punto-corte-usb.{service,path}
    systemctl --user daemon-reload
    echo "Respaldos automáticos quitados."
    exit 0
end

mkdir -p $U
printf '%s\n' "[Unit]" "Description=Punto de corte: respaldo de la base de datos" \
    "[Service]" "Type=oneshot" "ExecStart=$fish_bin \"$BASE/base-datos/respaldo-auto.fish\"" "Nice=10" >$U/punto-corte-respaldo.service
printf '%s\n' "[Unit]" "Description=Punto de corte: respaldo diario" \
    "[Timer]" "OnCalendar=*-*-* 23:30:00" "Persistent=true" "RandomizedDelaySec=120" \
    "[Install]" "WantedBy=timers.target" >$U/punto-corte-respaldo.timer
printf '%s\n' "[Unit]" "Description=Punto de corte: copiar respaldos a la memoria USB" \
    "[Service]" "Type=oneshot" "ExecStartPre=/bin/sleep 5" "ExecStart=$fish_bin \"$BASE/base-datos/copiar-a-usb.fish\"" >$U/punto-corte-usb.service
printf '%s\n' "[Unit]" "Description=Punto de corte: detectar memorias USB" \
    "[Path]" "PathChanged=/run/media/%u" "Unit=punto-corte-usb.service" \
    "[Install]" "WantedBy=default.target" >$U/punto-corte-usb.path

systemctl --user daemon-reload
and systemctl --user enable --now punto-corte-respaldo.timer punto-corte-usb.path >/dev/null 2>&1
and echo "✓ Respaldos automáticos programados (cada noche 23:30 y al conectar una USB con la carpeta punto-corte-respaldos)."
or echo "⚠ No se pudieron programar con systemd. Puedes respaldar a mano con ./base-datos/respaldar.fish"

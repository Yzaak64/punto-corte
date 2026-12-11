#!/usr/bin/env fish
# Hace que el servidor del POS arranque solo al prender la computadora (servicio de usuario de systemd).
# Para quitarlo:  systemctl --user disable --now pos-laser
set BASE (realpath (dirname (status --current-filename)))

mkdir -p ~/.config/systemd/user
printf '%s\n' \
    "[Unit]" \
    "Description=POS Láser v2 (servidor)" \
    "After=network-online.target" \
    "" \
    "[Service]" \
    "WorkingDirectory=$BASE" \
    "ExecStart="(command -s fish)" $BASE/pos/iniciar.fish" \
    "ExecStopPost="(command -s fish)" $BASE/base-datos/detener.fish" \
    "Restart=on-failure" \
    "RestartSec=5" \
    "" \
    "[Install]" \
    "WantedBy=default.target" >~/.config/systemd/user/pos-laser.service

systemctl --user daemon-reload
systemctl --user enable --now pos-laser
# Para que corra aunque no hayas iniciado sesión en el escritorio.
loginctl enable-linger $USER 2>/dev/null

sleep 2
systemctl --user --no-pager status pos-laser | head -12
echo
echo "Ver lo que escribe el servidor:  journalctl --user -u pos-laser -f"
echo "Reiniciarlo:                     systemctl --user restart pos-laser"

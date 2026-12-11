#!/usr/bin/env fish
# Agrega «Punto de corte» al menú de aplicaciones (y al escritorio si existe la carpeta).
# Para quitarlo: rm ~/.local/share/applications/punto-corte.desktop
set BASE (realpath (dirname (status --current-filename)))
chmod +x $BASE/punto-corte
mkdir -p ~/.local/share/applications
printf '%s\n' \
    "[Desktop Entry]" \
    "Type=Application" \
    "Name=Punto de corte" \
    "Comment=POS del taller de corte láser" \
    "Exec=\"$BASE/punto-corte\"" \
    "Path=$BASE" \
    "Icon=$BASE/escritorio/icons/icon.png" \
    "Terminal=false" \
    "Categories=Office;Graphics;" \
    "StartupWMClass=punto-corte" >~/.local/share/applications/punto-corte.desktop
chmod +x ~/.local/share/applications/punto-corte.desktop
for d in ~/Escritorio ~/Desktop
    if test -d $d
        cp ~/.local/share/applications/punto-corte.desktop $d/
        chmod +x $d/punto-corte.desktop
        gio set $d/punto-corte.desktop metadata::trusted true 2>/dev/null
    end
end
command -q update-desktop-database; and update-desktop-database ~/.local/share/applications 2>/dev/null
echo "Listo: busca «Punto de corte» en el menú de aplicaciones."

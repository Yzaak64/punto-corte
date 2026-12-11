#!/usr/bin/env fish
# Arranca todo: base de datos + POS. Se detiene con Ctrl+C (la base sigue encendida; apágala con ./detener.fish).
exec fish (dirname (status --current-filename))/pos/iniciar.fish

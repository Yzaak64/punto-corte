#!/usr/bin/env fish
# Respaldo manual inmediato (queda en base-datos/respaldos/manual/).
# Para volver a uno:  ./base-datos/restaurar.fish base-datos/respaldos/manual/<archivo>.dump
exec fish (dirname (realpath (status --current-filename)))/respaldo-auto.fish manual

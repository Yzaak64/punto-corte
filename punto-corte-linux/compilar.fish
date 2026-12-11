#!/usr/bin/env fish
# Compila el servidor y Nestbolt desde el código fuente y los deja en sus carpetas bin/.
# Solo hace falta si los programas ya compilados no arrancan en tu computadora,
# o si cambiaste el código.  Requiere: sudo pacman -S --needed rustup base-devel && rustup default stable
set BASE (realpath (dirname (status --current-filename)))

command -q cargo; or begin
    echo "Falta Rust. Instálalo con: sudo pacman -S --needed rustup base-devel; and rustup default stable"
    exit 1
end

echo "==> Servidor del POS"
cd $BASE/pos/servidor
cargo build --release -p server; or exit 1
mkdir -p bin
cp target/release/server bin/server

echo "==> Nestbolt"
cd $BASE/nestbolt
if not cargo build --release -p nestbolt-cli
    echo "Reintentando con la versión de Rust que tienes instalada…"
    env RUSTUP_TOOLCHAIN=stable cargo build --release -p nestbolt-cli --ignore-rust-version; or exit 1
end
mkdir -p bin
cp target/release/nestbolt bin/nestbolt

echo "==> App de escritorio (necesita: sudo pacman -S --needed webkit2gtk-4.1)"
cd $BASE/escritorio
cargo build --release; or exit 1
cp target/release/punto-corte $BASE/punto-corte

echo
echo "Listo. Abre ./punto-corte (o ./iniciar.fish para usarlo en el navegador)."

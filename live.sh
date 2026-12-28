#!/bin/sh
# Build the live view: one page, with the simulation inside it, to open in a browser.
# The first time, add the target: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")"
cargo build --release --lib --target wasm32-unknown-unknown
out=target/live.html
{
    sed -e '/\/\*WASM\*\//,$d' -e '/^\/\*MAP\*\/$/{r src/map.js' -e 'd}' -e '/^\/\*WALK\*\/$/{r src/sprites.js' -e 'r src/walk.js' -e 'd}' src/live.html
    printf 'const WASM="'
    base64 < target/wasm32-unknown-unknown/release/umarete.wasm | tr -d '\n'
    printf '";\n'
    sed '1,/\/\*WASM\*\//d' src/live.html
} > "$out.new"
mv "$out.new" "$out"
echo "Open $PWD/$out"

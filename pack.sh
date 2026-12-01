#!/bin/sh
set -eu

cd "$(dirname "$0")"
output=$(pwd)
cargo build --release
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT HUP INT TERM
cp extension/extension.js extension/metadata.json "$stage/"
install -m 755 target/release/osk "$stage/osk"
gnome-extensions pack --force --extra-source=osk --out-dir="$output" "$stage"

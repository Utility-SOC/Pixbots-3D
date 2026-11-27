#!/usr/bin/env bash
# Package a release (itch.io first, then Steam): target/dist/pixbots-VERSION-linux-x86_64.zip, and the Windows zip when the Windows target and
# the MinGW linker are installed (sudo apt install mingw-w64; rustup target add x86_64-pc-windows-gnu).
# Usage: tools/package_release.sh [VERSION]   (default: 0.1.0-alpha.YYYYMMDD)
# Each zip holds the game, its data (config/), README.txt and a launcher with every new system switched on. The game finds its own folder when
# it is double-clicked from anywhere (main.rs find_game_folder).
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:-0.1.0-alpha.$(date +%Y%m%d)}"
out=target/dist
mkdir -p "$out"
flags="$(grep -v '^#' tools/system_flags.txt | grep -v '^$' | tr '\n' ' ')"

pack() { # pack TARGET_LABEL BINARY EXE_NAME
  local label="$1" bin="$2" exe="$3"
  local name="pixbots-$version-$label"
  local dir="$out/$name"
  rm -rf "$dir" "$out/$name.zip"
  mkdir -p "$dir"
  cp "$bin" "$dir/$exe"
  cp -r config "$dir/config"
  cp tools/release/README.txt "$dir/README.txt"
  if [[ "$exe" == *.exe ]]; then
    printf '@echo off\r\ncd /d "%%~dp0"\r\nstart "" pixbots.exe %s\r\n' "$flags" > "$dir/play-all-systems.bat"
    sed -i 's/$/\r/' "$dir/README.txt"
  else
    printf '#!/usr/bin/env bash\ncd "$(dirname "$0")" && exec ./pixbots %s "$@"\n' "$flags" > "$dir/play-all-systems.sh"
    chmod +x "$dir/play-all-systems.sh" "$dir/$exe"
    strip "$dir/$exe" 2>/dev/null || true
  fi
  (cd "$out" && zip -qr "$name.zip" "$name")
  echo "$out/$name.zip  $(du -h "$out/$name.zip" | cut -f1)  sha256 $(sha256sum "$out/$name.zip" | cut -c1-16)"
}

cargo build --release -p pixbots_app
pack linux-x86_64 target/release/pixbots pixbots

if rustup target list --installed 2>/dev/null | grep -q x86_64-pc-windows-gnu && command -v x86_64-w64-mingw32-gcc >/dev/null; then
  cargo build --release -p pixbots_app --target x86_64-pc-windows-gnu
  pack windows-x86_64 target/x86_64-pc-windows-gnu/release/pixbots.exe pixbots.exe
else
  echo "Windows zip skipped: needs 'sudo apt install mingw-w64' and 'rustup target add x86_64-pc-windows-gnu' (or a GitHub Actions Windows runner)."
fi

#!/usr/bin/env bash
# Package a release (itch.io first, then Steam): target/dist/pixbots-VERSION-linux-x86_64.zip, and the Windows zip when the Windows target and
# the MinGW linker are installed (sudo apt install mingw-w64; rustup target add x86_64-pc-windows-gnu).
# Usage: tools/package_release.sh [VERSION]   (default: 0.1.0-alpha.YYYYMMDD)
# Each zip holds the game, the modtools, the host program, their data (config/), README.txt and a play-classic launcher (every newer system off). The game finds its own folder when
# it is double-clicked from anywhere (main.rs find_game_folder).
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:-0.1.0-alpha.$(date +%Y%m%d)}"
out=target/dist
python3 -I tools/licence_file.py
mkdir -p "$out"

pack() { # pack TARGET_LABEL BUILD_DIR EXE_SUFFIX
  local label="$1" from="$2" ext="$3"
  local exe="pixbots$ext"
  local name="pixbots-$version-$label"
  local dir="$out/$name"
  rm -rf "$dir" "$out/$name.zip"
  mkdir -p "$dir"
  local b
  for b in pixbots pixbots_modtools pixbots_host pixbots_tools; do cp "$from/$b$ext" "$dir/"; done
  cp docs/MODTOOLS.md "$dir/MODTOOLS.md"
  cp crates/pixbots_app/assets/unifont/LICENSE.txt "$dir/UNIFONT-LICENSE.txt"
  cp tools/release/THIRD_PARTY_LICENCES.txt "$dir/"
  cp -r config "$dir/config"
  cp tools/release/README.txt "$dir/README.txt"
  if [[ "$exe" == *.exe ]]; then
    printf '@echo off\r\npushd "%%~dp0"\r\nstart "" "%%~dp0pixbots.exe" %%*\r\npopd\r\n' > "$dir/play.bat"
    printf '@echo off\r\npushd "%%~dp0"\r\nstart "" "%%~dp0pixbots.exe" --classic %%*\r\npopd\r\n' > "$dir/play-classic.bat"
    printf '@echo off\r\npushd "%%~dp0"\r\nstart "" "%%~dp0pixbots_modtools.exe" %%*\r\npopd\r\n' > "$dir/modtools.bat"
    printf '@echo off\r\npushd "%%~dp0"\r\nstart "" "%%~dp0pixbots_host.exe" %%*\r\npopd\r\n' > "$dir/host.bat"
    sed -i 's/$/\r/' "$dir/README.txt"
  else
    printf '#!/usr/bin/env bash\ncd "$(dirname "$0")" && exec ./pixbots --classic "$@"\n' > "$dir/play-classic.sh"
    chmod +x "$dir/play-classic.sh" "$dir"/pixbots*
    strip "$dir"/pixbots* 2>/dev/null || true
  fi
  (cd "$out" && zip -qr "$name.zip" "$name")
  echo "$out/$name.zip  $(du -h "$out/$name.zip" | cut -f1)  sha256 $(sha256sum "$out/$name.zip" | cut -c1-16)"
}

what=(-p pixbots_app -p pixbots_tools -p pixbots_host --features pixbots_tools/gui,pixbots_host/gui)
cargo build --release "${what[@]}"
pack linux-x86_64 target/release ""

if rustup target list --installed 2>/dev/null | grep -q x86_64-pc-windows-gnu && command -v x86_64-w64-mingw32-gcc >/dev/null; then
  cargo build --release "${what[@]}" --target x86_64-pc-windows-gnu
  pack windows-x86_64 target/x86_64-pc-windows-gnu/release .exe
else
  echo "Windows zip skipped: needs 'sudo apt install mingw-w64' and 'rustup target add x86_64-pc-windows-gnu' (or a GitHub Actions Windows runner)."
fi

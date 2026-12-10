#!/usr/bin/env bash
# Install the Ink/Stitch embroidery fonts for Your Embroidery, so a desktop build of the app has them.
#
#   ./scripts/inkstitch-fonts.sh                 # fetch, package, and put them beside the built app
#   ./scripts/inkstitch-fonts.sh --out DIR       # write the library to DIR instead
#   INKSTITCH_FONTS_DIR=../inkstitch-fonts ./scripts/inkstitch-fonts.sh   # use a checkout you have
#
# The fonts come from https://github.com/inkstitch/embroidery-fonts (Ink/Stitch's font library; each
# font keeps its own licence;
# only the ones Your Embroidery may ship are packaged, and FONTS.md lists their credits). No font file goes
# into this repository. `embroidery-fonts` is the folder name the app reads: beside the program
# (target/release and target/debug here), or wherever YOUR_EMBROIDERY_FONTS points.
#
# Then run the app: the lettering window lists the fonts ("Look Again" rescans). Needs git and cargo.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
checkout="$HOME/.your-embroidery/inkstitch-fonts"
font_repo="${INKSTITCH_FONTS_REPO:-https://github.com/inkstitch/embroidery-fonts}"
out=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --out) out=${2:?--out needs a folder}; shift 2 ;;
    -h | --help) sed -n '2,15p' "$0"; exit 0 ;;
    *) echo "error: unknown option $1" >&2; exit 1 ;;
  esac
done
if [ -z "$out" ]; then
  # Beside the checkout is the third place the app looks (your-embroidery-fonts), so a source build finds it.
  out="$repo/../your-embroidery-fonts"
fi
command -v git > /dev/null || { echo "error: git is not on PATH." >&2; exit 1; }
command -v cargo > /dev/null || { echo "error: cargo is not on PATH." >&2; exit 1; }

if [ -n "${INKSTITCH_FONTS_DIR:-}" ]; then
  src="$INKSTITCH_FONTS_DIR/src"
  echo "Using the Ink/Stitch fonts in $src"
else
  if [ -d "$checkout/.git" ]; then
    echo "Updating $checkout"
    git -C "$checkout" fetch --depth 1 origin "${INKSTITCH_FONTS_COMMIT:-main}"
    git -C "$checkout" reset --hard FETCH_HEAD
  else
    echo "Fetching the Ink/Stitch fonts into $checkout"
    mkdir -p "$(dirname "$checkout")"
    git clone --depth 1 --branch "${INKSTITCH_FONTS_COMMIT:-main}" "$font_repo" "$checkout"
  fi
  src="$checkout/src"
fi
if [ ! -d "$src" ]; then
  echo "error: no fonts in $src (want a checkout of inkstitch-fonts, with its src folder)." >&2
  exit 1
fi

mkdir -p "$(dirname "$out")"
echo "Packaging the fonts whose licences allow it into $out"
rm -rf "$out"
cargo run --release -q -p your-embroidery-fonts --example package_library -- "$src" "$out"

# Beside the built programs, which is where the app looks first.
copied=0
for profile in release debug; do
  dir="$repo/target/$profile"
  if [ -d "$dir" ]; then
    rm -rf "$dir/embroidery-fonts"
    cp -r "$out" "$dir/embroidery-fonts"
    copied=$((copied + 1))
  fi
done
n=$(find "$out" -name font.json -o -name 'font.json.gz' | wc -l)
echo
echo "$n font(s) in $out"
if [ "$copied" -gt 0 ]; then
  echo "Also beside the built app in target/release and target/debug."
else
  echo "No target/release or target/debug yet: build the app, then run this script again."
fi

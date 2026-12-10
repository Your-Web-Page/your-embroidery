#!/usr/bin/env bash
# Put Google Fonts families into Your Embroidery's own Fonts folder, where its font scan lists them.
#
#   ./scripts/google-fonts.sh "Roboto Slab" Inter Montserrat
#   ./scripts/google-fonts.sh --common     # a few everyday families
#
# The files come from the google/fonts repository on GitHub (SIL Open Font License, or Apache 2.0
# for a few old families) and go to the app's Fonts folder next to its settings, never into this
# repository: no font file is committed here (see AGENTS.md). Then choose
# Character panel menu ▸ Refresh Font List in Your Embroidery, or restart it.
#
# Fonts installed on the computer are listed already, and need nothing from this script: on Windows
# the font folders and DirectWrite's collection (which also holds fonts a font service loads), so a
# Google Font you download from fonts.google.com and install shows up after Refresh Font List.
#
# Needs: the GitHub CLI (gh), logged in, and curl.
set -euo pipefail

fonts_dir() {
  case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) printf '%s/VectorCraft/Fonts\n' "${APPDATA:-$HOME/AppData/Roaming}" ;;
    Darwin) printf '%s/Library/Application Support/VectorCraft/Fonts\n' "$HOME" ;;
    *) printf '%s/vectorcraft/Fonts\n' "${XDG_CONFIG_HOME:-$HOME/.config}" ;;
  esac
}

if [ "$#" -eq 0 ]; then
  echo "usage: $0 <family> [family...] | --common" >&2
  echo "  e.g. $0 \"Roboto Slab\" Inter Montserrat" >&2
  exit 1
fi
if [ "${1:-}" = "--common" ]; then
  manifest="$(cd "$(dirname "$0")" && pwd)/google-fonts.txt"
  mapfile -t common < <(sed 's/#.*//; s/^[[:space:]]*//; s/[[:space:]]*$//' "$manifest" | grep -v '^$')
  set -- "${common[@]}"
fi
command -v gh > /dev/null || { echo "error: gh (the GitHub CLI) is not on PATH." >&2; exit 1; }
command -v curl > /dev/null || { echo "error: curl is not on PATH." >&2; exit 1; }
gh auth status > /dev/null 2>&1 || { echo "error: run 'gh auth login' first." >&2; exit 1; }

out_root="$(fonts_dir)"
mkdir -p "$out_root"
echo "Fonts folder: $out_root"
echo

# The licence folder of a family in google/fonts: ofl/<slug>, apache/<slug> for the older Apache ones.
license_of() {
  local slug="$1" lic
  for lic in ofl apache ufl; do
    if gh api "repos/google/fonts/contents/$lic/$slug" > /dev/null 2>&1; then
      printf '%s\n' "$lic"
      return 0
    fi
  done
  return 1
}

installed=0
for family in "$@"; do
  slug=$(printf '%s' "$family" | tr '[:upper:]' '[:lower:]' | tr -cd 'a-z0-9')
  if ! lic=$(license_of "$slug"); then
    echo "  $family: not found in google/fonts (try the family's exact name)" >&2
    continue
  fi
  dir="$out_root/$family"
  mkdir -p "$dir"
  url="https://raw.githubusercontent.com/google/fonts/main/$lic/$slug"
  urls=$(gh api "repos/google/fonts/contents/$lic/$slug" --jq '.[] | select(.name | test("\\.(ttf|otf)$")) | .name')
  n=0
  for name in $urls; do
    # Names with [wght] style brackets confuse some tools: keep letters, digits, dot, dash.
    safe=$(printf '%s' "$name" | tr -c 'A-Za-z0-9.-' '-' | sed 's/--*/-/g')
    # -g: a name like Montserrat[wght].ttf is not a curl glob pattern.
    curl -gfsSL "$url/$name" -o "$dir/$safe" && n=$((n + 1))
  done
  if [ "$n" -eq 0 ]; then
    echo "  $family: no font files found" >&2
    continue
  fi
  installed=$((installed + 1))
  echo "  $family: $n file(s) → $dir"
done

echo
if [ "$installed" -eq 0 ]; then
  echo "Nothing was added." >&2
  exit 1
fi
echo "Added $installed family(ies). In Your Embroidery choose Character panel menu ▸ Refresh Font List."

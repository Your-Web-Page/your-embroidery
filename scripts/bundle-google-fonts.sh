#!/usr/bin/env bash
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
manifest="$repo/scripts/google-fonts.txt"
out="${2:-}"
if [ "${1:-}" != "--out" ] || [ -z "$out" ]; then
  echo "usage: $0 --out DIR" >&2
  exit 2
fi

for tool in curl jq openssl base64; do
  command -v "$tool" >/dev/null || { echo "error: $tool is required." >&2; exit 1; }
done

commit=1179807583d55291a13604e30b6affd988d08bb4
api="https://api.github.com/repos/google/fonts/contents"
mkdir -p "$out"
printf '{"files":[]}\n' > "$out/web.json"
: > "$out/FONTS.md"

download_fonts() {
  local listing="$1" folder="$2" name type url relative sublisting safe destination integrity
  while IFS="$(printf '\t')" read -r name type url; do
    case "$type" in
      dir)
        if ! [[ "$name" =~ ^[A-Za-z0-9._-]+$ ]]; then
          echo "error: unsafe font directory '$name'." >&2
          return 1
        fi
        relative="${folder:+$folder/}$name"
        sublisting=$(mktemp)
        curl -fsSL "$api/$license_dir/$relative?ref=$commit" -o "$sublisting"
        download_fonts "$sublisting" "$relative"
        rm -f "$sublisting"
        ;;
      file)
        [[ "$name" =~ \.(ttf|otf)$ ]] || continue
        # Letters, digits, dot, underscore, dash, brackets and commas: Google Fonts names a
        # variable font like Inter-Italic[opsz,wght].ttf. Anything left over (a slash, a space)
        # makes the name unsafe.
        if [ -n "$(printf '%s' "$name" | sed 's/[][,A-Za-z0-9._-]//g')" ]; then
          echo "error: unsafe font filename '$name'." >&2
          return 1
        fi
        safe=$(printf '%s' "$name" | sed 's/[^A-Za-z0-9._-]/-/g')
        relative="${folder:+$folder/}$safe"
        destination="$family_dir/$relative"
        mkdir -p "$(dirname "$destination")"
        curl -gfsSL "$url" -o "$destination"
        integrity=$(openssl dgst -sha256 -binary "$destination" | base64 | tr -d '\r\n')
        jq --arg path "$slug/$relative" --arg integrity "sha256-$integrity" \
          '.files += [{path: $path, integrity: $integrity}]' "$out/web.json" > "$out/web.json.tmp"
        mv "$out/web.json.tmp" "$out/web.json"
        ;;
    esac
  done < <(jq -r '.[] | [.name, .type, (.download_url // "")] | @tsv' "$listing")
}

while IFS= read -r family; do
  family=$(printf '%s' "$family" | sed 's/#.*//; s/^[[:space:]]*//; s/[[:space:]]*$//')
  [ -n "$family" ] || continue
  slug=$(printf '%s' "$family" | tr '[:upper:]' '[:lower:]' | tr -cd 'a-z0-9')
  listing=""
  license_dir=""
  for license in ofl apache ufl; do
    candidate=$(mktemp)
    if curl -fsSL "$api/$license/$slug?ref=$commit" -o "$candidate"; then
      listing="$candidate"
      license_dir="$license/$slug"
      break
    fi
    rm -f "$candidate"
  done
  if [ -z "$listing" ]; then
    echo "error: Google Fonts family '$family' is missing at the pinned commit." >&2
    exit 1
  fi

  family_dir="$out/$slug"
  mkdir -p "$family_dir"
  download_fonts "$listing" ""
  count=$(jq --arg prefix "$slug/" '[.files[] | select(.path | startswith($prefix))] | length' "$out/web.json")
  rm -f "$listing"
  if [ "$count" -eq 0 ]; then
    echo "error: Google Fonts family '$family' has no TTF or OTF files." >&2
    exit 1
  fi

  license_url=$(curl -fsSL "$api/$license_dir?ref=$commit" |
    jq -r '.[] | select(.type == "file" and (.name | test("^(OFL|UFL|LICENSE)(\\.txt)?$"; "i"))) | .download_url' |
    head -n 1)
  if [ -z "$license_url" ]; then
    echo "error: no redistributable licence found for Google Fonts family '$family'." >&2
    exit 1
  fi
  curl -gfsSL "$license_url" -o "$family_dir/LICENSE.txt"
  echo "- $family ($count files)" >> "$out/FONTS.md"
done < "$manifest"

{
  printf '# Bundled Google Fonts\n\n'
  printf 'Source: google/fonts commit `%s`. Each family directory contains its upstream licence.\n\n' "$commit"
  cat "$out/FONTS.md"
} > "$out/FONTS.md.tmp"
mv "$out/FONTS.md.tmp" "$out/FONTS.md"

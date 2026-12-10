# Your Embroidery app icon

**Picture:** a stylized EY monogram sewn in satin inside a deep purple hexagonal embroidery badge.
Purple E stitches overlap a pink Y, and a pink running stitch follows the badge's hexagonal edge.

**Palette:**

| Colour | Hex | Used for |
|---|---|---|
| Purple | `#2e2156` | the badge |
| Hexagon | `#c58ec8`, `#9b67b2`, `#d0a8dd` | the badge layers |
| Cloth | `#fbf6ff` to `#eadff4` | the fabric in the hoop |
| Purple thread | `#7c3aed`, with `#a78bfa` sheen and `#4c1d95` stitch lines | the E |
| Pink thread | `#db2777`, with `#f472b6` sheen and `#831843` stitch lines | the Y and running stitch |

**Tile:** `viewBox="0 0 512 512"`, a rounded square with `rx=112`, clipped, like VectorCraft's
icon, so the files drop into the same places. The macOS files add Apple's transparent margin (tile
= 824/1024 of the canvas); Windows and Linux use the tile edge to edge.

`your-embroidery.svg` is the canonical artwork, written by hand. Licence: see `LICENSE.txt`.

## Files

| File | What | Used by |
|---|---|---|
| `your-embroidery.svg` | master vector | source for everything below |
| `your-embroidery-1024.png` | full tile, 1024 px | docs, store listings |
| `your-embroidery-macos-512.png` | tile with Apple margin, 512 px | runtime Dock icon (`apps/vectorcraft/src/main.rs`) |
| `your-embroidery.icns` | macOS icon set, 16 to 1024 px | the macOS app bundle |
| `your-embroidery.ico` | Windows icon, 16 to 256 px | `apps/vectorcraft/build.rs` (embedded in the `.exe`) |
| `favicon.ico` | 16, 32 and 48 px | the browser version's tab (`apps/vectorcraft-web/index.html`) |
| `apple-touch-icon.png` | 180 px, square and opaque | the browser version saved to a phone's home screen |
| `hicolor/<size>/apps/app.yourembroidery.YourEmbroidery.png` | Linux theme icons, 16 to 512 px; the 256 one is also the runtime icon on Windows and Linux, the 128 one the brand mark in the app bar and About box (`crates/ui-egui/src/brand.rs`) | Linux packages |
| `hicolor/scalable/apps/app.yourembroidery.YourEmbroidery.svg` | Linux scalable icon | as above |

## Regenerate

Edit `your-embroidery.svg`, then run `packaging/your-embroidery-icons.sh` (needs `resvg`). It writes every PNG, the
`.ico` files (via `cargo xtask ico`) and the `.icns` (with `iconutil` on macOS, else `cargo xtask
icns`).

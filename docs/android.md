# Android

Roidery's Android app is the same `VectorcraftApp` (the same menus, tools, panels and canvas) in
an eframe `NativeActivity`, drawn with OpenGL ES 3. `apps/vectorcraft-android` is the shell; the UI
and the engine are the desktop crates, unchanged.

> **Status: first cut, untested on a device.** The CI job builds the APK on every push (the
> `android` job in `.github/workflows/ci.yml`). It is published with the release when it builds.
> Run it on a tablet before trusting it.

## Building

You need the Android SDK with the NDK, Java 17 and the Rust target:

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk --locked
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
cargo apk build --release --target aarch64-linux-android --manifest-path apps/vectorcraft-android/Cargo.toml
```

The APK lands under `target/aarch64-linux-android/release/apk/`. Install it with
`adb install -r <apk>`.

The package is `app.roidery.roidery`; `cargo apk` writes the manifest from
`[package.metadata.android]` in the crate's `Cargo.toml`, with Android's `NativeActivity` as the
activity.

## Signing

CI signs the APK with `apksigner` when the repository has these secrets (Settings ▸ Secrets and
variables ▸ Actions):

| Secret | What it is |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | the release keystore (`.jks`), base64-encoded |
| `ANDROID_KEYSTORE_PASSWORD` | the keystore password |
| `ANDROID_KEY_ALIAS` | the key alias inside the keystore |
| `ANDROID_KEY_PASSWORD` | the key password (optional: the keystore password) |

`scripts/android-keystore.sh` makes a random key and sets the three secrets with `gh secret set`:

```sh
./scripts/android-keystore.sh          # first key
./scripts/android-keystore.sh --force  # replace it (old installs then cannot update)
```

It writes the key and the passwords to `~/.roidery-android/`, outside the repository. **Back that
folder up**: an Android app takes an update only when the new APK has the same key.

Without the secrets the APK is signed with a throwaway key made in CI, with a warning: it installs,
but the next build has another key, so updates need an uninstall first.

## What works and what does not

- Drawing, the embroidery bar, stitch settings, the stitch views (the painter fallback: the
  wgpu thread view is not built for Android), and export to a path work.
- `Services` is the default one, so there are no system file dialogs yet: File › Open, Save and
  Place need a platform picker (Android's Storage Access Framework) before the app can open and
  save documents. This is the next piece of the port.
- The clipboard is egui's own, not the Android clipboard.

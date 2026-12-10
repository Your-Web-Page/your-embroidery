# Releasing Your Embroidery

Every push to the `release` branch runs `.github/workflows/release.yml`. The workflow builds
installers for macOS, Windows, Linux and FreeBSD, plus the web build, and creates or updates a
**draft** GitHub Release named `Your Embroidery v<version>`. Nobody sees a draft until a maintainer
publishes it.

User-facing names say **Your Embroidery**. Files, binaries and ids stay lowercase
(`your-embroidery-<version>-<platform>-<arch>.<ext>`, `app.yourembroidery.YourEmbroidery`).

## The CI build on every push (a pre-release, not the official release)

Every push to `main` runs `.github/workflows/ci.yml`, which builds the Windows desktop app and the
web site at the same time, attempts to publish the web container to GHCR when the web build
succeeds, and then **always creates or updates a GitHub Release** for that push:

- With entries under `## [Unreleased]` in a `CHANGELOG.md` and no `v<version>` tag yet, the
  release is `v<version>`.
- Otherwise it is an automatic pre-release `v<version>-build.<run number>`, notes "Automatic build of
  commit <sha>". This repository has no `CHANGELOG.md` today, so every push makes one of these.

A build that fails does not stop the release: the release holds the builds that worked and its
notes say which platform is missing. These are development builds; the official release for users
is still the `release` branch pipeline described below.

The GHCR image is `ghcr.io/your-web-page/your-embroidery-web`, tagged `latest`, the CI release tag,
and the commit SHA. GHCR visibility is managed in the repository's Packages settings. The downloadable
web archive remains attached to the GitHub Release.

### The release token

An organisation can cap the workflow token (`GITHUB_TOKEN`) at read: Settings ▸ Actions ▸ General ▸
Workflow permissions set to "Read repository contents", which only an organisation owner can change.
The release job then fails with `HTTP 403: Resource not accessible by integration`. Two ways out:

- The organisation owner sets Workflow permissions to **Read and write**.
- Or add a repository secret `RELEASE_TOKEN`: a fine-grained personal access token for this
  repository with **Contents: Read and write**. The release job uses it when it is set
  (`GH_TOKEN: ${{ secrets.RELEASE_TOKEN || github.token }}`).

## Cutting a release

1. **Bump the version** on `main`. It lives in exactly one place, `[workspace.package] version`
   in the root `Cargo.toml`; every crate inherits it and the packaging scripts read it from there:

   ```sh
   cargo xtask version                 # prints the current version, e.g. 0.3.1
   cargo xtask version set 0.4.0       # or 0.4.0-rc.1; updates Cargo.toml and Cargo.lock
   ```

   Commit the change (`Cargo.toml` + `Cargo.lock`) through the normal review flow, as a
   `Release: Your Embroidery v0.4.0` commit whose message says what changed for users.
2. **Merge `main` into `release`** (or fast-forward it) and push. The workflow starts by itself.
3. **Wait for the draft.** When every job is done (macOS notarization is the slow part), the
   Releases page has a draft `Your Embroidery v0.4.0`, targeting the pushed commit, with every
   artifact and `SHA256SUMS.txt`. The notes are generated from the merged pull requests.
4. **Check it.** Download an installer or two and read the job summaries. A `::warning::` there
   means a signing secret was missing and that artifact is unsigned.
5. **Publish** the draft in the GitHub UI. Publishing creates the `v0.4.0` tag. A version with a
   pre-release suffix (`-rc.1`) is marked as a pre-release.

Pushing to `release` again before you publish rebuilds the same draft and replaces its assets.
Once the draft is published, the workflow refuses to touch that version again: bump it first.

**Test runs:** *Actions › Release › Run workflow* runs the whole pipeline by hand. The optional
`version` input (such as `0.4.0-rc.1`) overrides `Cargo.toml` for that run only; each build job
applies it with `cargo xtask version set` before building. The jobs run in the `release`
environment, which only the `release` branch can use, so pick that branch in the dialog.

## What gets built

| Platform | Artifacts | Built on |
|---|---|---|
| macOS 11+ (universal: Apple silicon and Intel) | `your-embroidery-<v>-macos-universal.dmg`, `your-embroidery-cli-<v>-macos-universal.zip` | `macos-15` |
| Windows x64 | `your-embroidery-<v>-windows-x64.msi`, `your-embroidery-<v>-windows-x64-portable.zip` | `windows-latest` |
| Windows x86 (32-bit) | `your-embroidery-<v>-windows-x86.msi`, `your-embroidery-<v>-windows-x86-portable.zip` | `windows-latest` |
| Windows on ARM64 | `your-embroidery-<v>-windows-arm64.msi`, `your-embroidery-<v>-windows-arm64-portable.zip` | `windows-latest` (cross-compiled) |
| Linux x86_64 | `your-embroidery-<v>-linux-x86_64.{AppImage,deb,rpm,tar.gz}` | `ubuntu-22.04` |
| Linux aarch64 | `your-embroidery-<v>-linux-aarch64.{AppImage,deb,rpm,tar.gz}` | `ubuntu-22.04-arm` |
| FreeBSD 14 x86_64 | `your-embroidery-<v>-freebsd-x86_64.tar.gz` | a FreeBSD 14.3 VM on `ubuntu-latest` |
| Web | `your-embroidery-web-<v>.zip`, a static site (see [`packaging/web/README.md`](../packaging/web/README.md)) | `ubuntu-latest` |

`your-embroidery --version` and `your-embroidery-cli --version` print the version from `Cargo.toml`. (Cargo still
builds them as `vectorcraft` and `vectorcraft-cli`, VectorCraft's names, so merges from upstream
stay clean; the packaging scripts install them under Your Embroidery's names.)

**Fonts.** CI checks out [craft-fonts](https://github.com/storytold/craft-fonts) at a pinned commit
and builds with `CRAFT_FONTS_DIR` and `CRAFT_FONTS_REQUIRED=1`, so its declared Japanese, Arabic and
Thai fonts are included (the web build embeds only BIZ UDPGothic Regular and serves its other listed
faces beside the page). CI also downloads the Google families in `scripts/google-fonts.txt` at the
pinned google/fonts commit and packages the redistributable Ink/Stitch lettering library. Each
font's licence is carried with the packaged files. Bump source pins deliberately and verify the
attributions. The rules are in craftrules `standards/fonts.md`; see
[`docs/development.md`](development.md) › Fonts.

### macOS

`packaging/macos/package.sh` builds `aarch64-apple-darwin` and `x86_64-apple-darwin` with
`MACOSX_DEPLOYMENT_TARGET=11.0`, joins them with `lipo` and assembles `Your Embroidery.app`:

- `Info.plist` is generated from `Info.plist.in` (bundle id `app.yourembroidery.YourEmbroidery`,
  `LSMinimumSystemVersion` 11.0, the version and the build commit). The icon is
  `assets/your-embroidery-icon/your-embroidery.icns`. `cargo xtask bundle` fills in the same template for its
  development app.
- **Document types:** `Info.plist.in` declares every format File › Open reads, so Finder opens
  them with Your Embroidery (double-click, Open With, a drop on the Dock icon). Your Embroidery owns its own
  formats and is an alternate for the others. A test keeps the list in step with the engine's
  `OPEN_EXTS`. AppKit hands the files to the app as open-document events, which
  `apps/vectorcraft/src/open_documents.rs` opens like files named on the command line.
- **Signing** goes inside-out with the hardened runtime and a secure timestamp: the executable
  first, then the bundle, with no `--deep` on the final signature. The entitlements
  (`entitlements.plist`) are deliberately empty.
- **Notarization:** the app is zipped and sent with `xcrun notarytool submit --wait`, then the
  ticket is stapled and checked with `stapler validate` and `spctl`. The app goes on a DMG
  (`hdiutil makehybrid` and `convert`, with an `Applications` link to drag onto), which is signed,
  notarized and stapled too.
- **CLI:** the universal `your-embroidery-cli` is signed the same way, zipped, and the zip is
  notarized. A bare executable can't hold a stapled ticket, so Gatekeeper looks the CLI's ticket up
  online the first time a downloaded copy runs.

Locally, without certificates, the script signs ad hoc (`codesign -s -`) and skips notarization,
which is enough to check the bundle and the DMG on your own Mac:

```sh
packaging/macos/package.sh --arch universal   # needs both rustup targets
packaging/macos/package.sh --arch aarch64     # quicker, host only
```

### Windows

`packaging/windows/package.ps1 -Arch x64|x86|arm64` builds with `-C target-feature=+crt-static`,
so neither the MSI nor the portable zip needs the Visual C++ redistributable. The flag is scoped
to the target triple, so host build scripts aren't affected.

- Before packaging, the script checks each binary's PE machine type against `-Arch` (an x64 build
  can never ship labelled arm64), that `Your Embroidery.exe` is a GUI program (no console window) and
  that `your-embroidery-cli.exe` is a console program.
- `your-embroidery.wxs` (WiX) is a per-machine install into Program Files with a Start Menu shortcut
  and an App Paths entry (Win+R `Your Embroidery`). Same-version upgrades are allowed, so release
  candidates replace each other.
- The ARM64 build is cross-compiled on the x64 runner. `.github/workflows/windows-arm64.yml`
  installs that MSI on a Windows 11 ARM64 runner, checks that both installed programs are ARM64,
  runs `your-embroidery-cli --version` natively and uninstalls.
- **Signing:** `packaging/windows/sign.ps1` signs both `.exe` files and then the `.msi` with
  `signtool` (SHA-256, RFC 3161 timestamp), using whichever material is present:
  1. a `.pfx` certificate (`WINDOWS_CERTIFICATE`, base64, and `WINDOWS_CERTIFICATE_PASSWORD`), or
  2. Azure Trusted Signing (`AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`,
     `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_CERT_PROFILE`).

  With neither, it warns and leaves the files unsigned, so test builds still produce installers.
  It is the one place to adapt when the signing setup changes; `WINDOWS_TIMESTAMP_URL` and
  `SIGNTOOL` override the timestamp server and the `signtool.exe` path.

### Linux

`packaging/linux/package.sh` builds the release binaries and packages them as an AppImage, a
`.deb` and an `.rpm` (with [nfpm](https://nfpm.goreleaser.com), from `nfpm.yaml`) and a plain
`.tar.gz` tree (`bin/`, `share/`). The packages install both programs, the desktop entry, the
AppStream metainfo, the MIME type for its documents, the icons and the licence files.

The jobs run on `ubuntu-22.04`, the oldest GitHub-hosted image, so the binaries only need
glibc 2.35 or newer: Ubuntu 22.04+, Debian 12+, Fedora 36+ and RHEL 10. Moving the job to a newer
image raises that floor, so do it deliberately. After packaging, the job prints the `.deb`'s
metadata and contents, runs `ldd` on the binary and runs each AppImage with `--version`.

`packaging/linux/flatpak/app.yourembroidery.YourEmbroidery.yml` is a Flatpak manifest ready for a
Flathub submission (its header says how to build it). The release doesn't build a Flatpak; the
workflows only check the manifest's id.

### FreeBSD

GitHub has no FreeBSD runners, so the job builds in a FreeBSD 14.3 VM on `ubuntu-latest` (the same
image as `.github/workflows/freebsd.yml`). `packaging/freebsd/package.sh` writes a
`/usr/local`-style tree; users install it with
`tar -xzf your-embroidery-*-freebsd-x86_64.tar.gz --strip-components 1 -C /usr/local`.

### Web

The web job builds `apps/vectorcraft-web` with trunk and zips the static site
(`packaging/web/package.sh`). [`packaging/web/README.md`](../packaging/web/README.md) covers
hosting: any path works, `.wasm` must be served as `application/wasm`, and the sample header
files for common hosts.

## The draft release

The last job waits for every build, downloads their artifacts, writes `SHA256SUMS.txt` and creates
the draft `Your Embroidery v<version>` with notes generated from the merged pull requests. If the draft
already exists, it replaces its assets and keeps it a draft. If that version is already published,
the job fails and asks for a version bump (`cargo xtask version set`).

## Secrets

All jobs run in the `release` environment, which only the `release` branch can use and which holds
the signing secrets. Every secret is optional: a missing one produces unsigned artifacts and a
warning, never a failed build.

| Secret | Used for |
|---|---|
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD` | the Developer ID certificate (base64 `.p12`), imported into a temporary keychain by `packaging/macos/import-cert.sh` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | notarization (`APPLE_PASSWORD` is an app-specific password) |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Windows signing with a `.pfx` |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_CERT_PROFILE` | Windows signing with Azure Trusted Signing |

## Update feed

Your Embroidery's Help › Check for Updates… reads an update feed: `your-embroidery-update.json`, published with the
release. Write it from the release's files once they're built:

```sh
cargo xtask update-feed --base-url https://github.com/<owner>/<repo>/releases/download/v<version> \
  --notes notes.txt --date 2026-10-20 --out dist/release/your-embroidery-update.json dist/release/your-embroidery-*
```

Upload it as a release asset with the installers. Build the app with
`YOUR_EMBROIDERY_UPDATE_URL=https://github.com/<owner>/<repo>/releases/latest/download/your-embroidery-update.json`
so every copy finds the newest release's feed. Each download in the feed carries its SHA-256 and
size; the app refuses a download that doesn't match.

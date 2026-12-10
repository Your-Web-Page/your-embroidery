#!/usr/bin/env bash
# Make a random Android release key for Roidery and put it in the repository's Actions secrets.
#
#   ./scripts/android-keystore.sh            # make a new key and set the three secrets
#   ./scripts/android-keystore.sh --force    # replace a key that already exists
#
# It writes the key to ~/.roidery-android/release.jks and the passwords to
# ~/.roidery-android/passwords.txt, outside the repository, so they are never committed.
# KEEP A BACKUP OF THAT FOLDER. Android installs an update only when the new APK is signed with
# the same key: without the backup, every user must uninstall the old app first.
#
# Needs: keytool (Java 17), base64, and the GitHub CLI (gh), logged in with rights on the repo.
set -euo pipefail

force=false
if [ "${1:-}" = "--force" ]; then force=true; fi

out="${ROIDERY_KEYSTORE_DIR:-$HOME/.roidery-android}"
keystore="$out/release.jks"
secrets="$out/passwords.txt"
alias="roidery"

if ! command -v keytool > /dev/null; then
  echo "error: keytool is not on PATH. Install Java 17." >&2
  exit 1
fi
if ! command -v gh > /dev/null; then
  echo "error: gh is not on PATH. Install the GitHub CLI." >&2
  exit 1
fi
gh auth status > /dev/null 2>&1 || { echo "error: run 'gh auth login' first." >&2; exit 1; }

if [ -e "$keystore" ] && [ "$force" != true ]; then
  echo "error: $keystore exists. Use --force to replace it (old installs then cannot update)." >&2
  exit 1
fi

mkdir -p "$out"

# One random password for the store and the key: cargo-apk wants them to be equal.
password=$(openssl rand -base64 32 | tr -dc 'A-Za-z0-9' | cut -c1-24)
if [ "${#password}" -lt 24 ]; then
  echo "error: could not make a random password (openssl missing?)." >&2
  exit 1
fi

rm -f "$keystore"
keytool -genkeypair \
  -keystore "$keystore" \
  -storetype JKS \
  -storepass "$password" \
  -keypass "$password" \
  -alias "$alias" \
  -keyalg RSA \
  -keysize 4096 \
  -validity 10000 \
  -dname "CN=Roidery, O=Roidery" \
  -noprompt

umask 077
cat > "$secrets" <<EOF
ANDROID_KEYSTORE_PASSWORD=$password
ANDROID_KEY_ALIAS=$alias
ANDROID_KEY_PASSWORD=$password
EOF

# Set the secrets. Values go through stdin so they never show up in the process list.
printf '%s' "$password" | gh secret set ANDROID_KEYSTORE_PASSWORD
printf '%s' "$alias" | gh secret set ANDROID_KEY_ALIAS
base64 -w0 "$keystore" | gh secret set ANDROID_KEYSTORE_BASE64

fingerprint=$(keytool -list -v -keystore "$keystore" -storepass "$password" -alias "$alias" \
  | grep 'SHA256:' | head -n 1 | sed 's/.*SHA256: //')

echo
echo "Keystore:    $keystore"
echo "Passwords:   $secrets"
echo "Alias:       $alias"
echo "SHA-256:     $fingerprint"
echo
echo "Secrets set: ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS."
echo "Back up $out now. The next push to main signs the APK with this key."

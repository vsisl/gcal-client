#!/bin/sh
# Builds the Flatpak into a local OSTree repository, and a .flatpak bundle from it.
#
#   packaging/flatpak/build.sh <bundle file>
#
# Run from anywhere; the folders it uses are in the repository:
#   packaging/flatpak/generated/   the crates (cargo vendor) and the key file (gitignored)
#   target/flatpak/                flatpak-builder's state, the build and the repository
#
# The sign-in key is built in only if GCAL_CLIENT_ID and GCAL_CLIENT_SECRET are set,
# as they are in the release workflow; a local build has none.
#
# REPO_URL and GPG_KEY_FILE, if set, go into the bundle: an installed bundle then takes
# its updates from that repository and accepts only what this key signed. Without them
# the bundle installs but never updates.
#
# Needs cargo, and flatpak-builder (or the Flatpak org.flatpak.Builder) with Flathub
# known to Flatpak, from which the runtime and SDK are installed when missing.
set -eu

bundle=$(realpath -m "$1")
id=io.github.vsisl.gcal_client
root=$(cd "$(dirname "$0")/../.." && pwd)
generated="$root/packaging/flatpak/generated"
work="$root/target/flatpak"
arch=${ARCH:-$(flatpak --default-arch)}

if command -v flatpak-builder > /dev/null; then
    builder=flatpak-builder
else
    builder="flatpak run org.flatpak.Builder"
fi

# The crates, checked against the checksums in Cargo.lock, for a build without network.
mkdir -p "$generated"
(cd "$root" && cargo vendor --locked --versioned-dirs --quiet "$generated/vendor" > /dev/null)

# The key goes into a file that the build reads as shell, so only the characters a
# Google client ID and secret have are let through.
id_value=${GCAL_CLIENT_ID:-}
key_value=${GCAL_CLIENT_SECRET:-}
for value in "$id_value" "$key_value"; do
    case $value in
        *[!A-Za-z0-9._-]*) echo "The sign-in key holds a character it should not." >&2; exit 1 ;;
    esac
done
# The file is needed only while flatpak-builder copies the sources; it goes when the
# script ends, also after a failed build.
trap 'rm -f "$generated/key.env"' EXIT
umask 077
if [ -n "$id_value" ] && [ -n "$key_value" ]; then
    printf 'GCAL_CLIENT_ID=%s\nGCAL_CLIENT_SECRET=%s\n' "$id_value" "$key_value" > "$generated/key.env"
else
    : > "$generated/key.env"
fi
umask 022

# rofiles-fuse only guards the build cache against hard links; it needs FUSE, which
# CI runners and other sandboxes do not give.
# "stable" is the branch the published repository and its bundles use.
$builder --user --install-deps-from=flathub --disable-rofiles-fuse --arch="$arch" --force-clean \
    --default-branch=stable \
    --state-dir="$work/state" --repo="$work/repo" \
    "$work/build" "$root/packaging/flatpak/$id.yml"

set -- --arch="$arch" --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo
if [ -n "${REPO_URL:-}" ]; then
    set -- "$@" --repo-url="$REPO_URL"
fi
if [ -n "${GPG_KEY_FILE:-}" ]; then
    set -- "$@" --gpg-keys="$GPG_KEY_FILE"
fi
mkdir -p "$(dirname "$bundle")"
flatpak build-bundle "$@" "$work/repo" "$bundle" "$id" stable
echo "Built $bundle"

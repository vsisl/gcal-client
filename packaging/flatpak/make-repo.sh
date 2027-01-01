#!/bin/bash
# Makes the published Flatpak repository and the bundles users download, from the
# repositories that build.sh made for each processor.
#
#   make-repo.sh <input folder> <site folder> <bundle folder> <version>
#
# <input folder> holds flatpak-repo-<arch>.tar for x86_64 and aarch64 (the folder
# `repo` of build.sh's target/flatpak, packed). <site folder> receives the repository
# (repo/), the files that add it, and a short page: what GitHub Pages serves. <bundle
# folder> receives gcal-client-<version>-<arch>.flatpak.
#
# KEY is the fingerprint of the signing key, which must be in GNUPGHOME. Every commit
# and the summary are signed with it, and its public half goes into the bundles and the
# files that add the repository: installed copies accept only what it signed.
#
# REPO_URL is where the repository is served, and where installed copies look for
# updates.
#
# ARCHES, if set, names the processors to take (default: x86_64 aarch64), for a local
# try with the one build there is.
#
# Needs flatpak and ostree.
set -euo pipefail

input=$1
site=$2
bundles=$3
version=$4
: "${KEY:?KEY must name the signing key}"
: "${REPO_URL:?REPO_URL must say where the repository is served}"
id=io.github.vsisl.gcal_client
homepage=https://www.vaclavsisl.cz/projects/gcal-client
runtime_repo=https://dl.flathub.org/repo/flathub.flatpakrepo
read -r -a arches <<< "${ARCHES:-x86_64 aarch64}"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

public_key="$work/repo.gpg"
gpg --export "$KEY" > "$public_key"
test -s "$public_key"

mkdir -p "$site/repo" "$bundles"
ostree --repo="$site/repo" init --mode=archive-z2
for arch in "${arches[@]}"; do
    mkdir -p "$work/$arch"
    tar -C "$work/$arch" -xf "$input/flatpak-repo-$arch.tar"
    # Copies every ref of that build, each commit signed anew.
    flatpak build-commit-from --gpg-sign="$KEY" --no-update-summary \
        --src-repo="$work/$arch/repo" "$site/repo"
done
flatpak build-update-repo --gpg-sign="$KEY" --generate-static-deltas --prune \
    --title=gcal-client --default-branch=stable "$site/repo"

for arch in "${arches[@]}"; do
    flatpak build-bundle --arch="$arch" --repo-url="$REPO_URL" --gpg-keys="$public_key" \
        --runtime-repo="$runtime_repo" \
        "$site/repo" "$bundles/gcal-client-$version-$arch.flatpak" "$id" stable
done

key_text=$(base64 -w0 "$public_key")
printf '%s\n' "[Flatpak Repo]" "Title=gcal-client" "Url=$REPO_URL" "Homepage=$homepage" \
    "Comment=Updates of gcal-client" "GPGKey=$key_text" > "$site/gcal-client.flatpakrepo"
printf '%s\n' "[Flatpak Ref]" "Name=$id" "Branch=stable" "Title=gcal-client" \
    "Url=$REPO_URL" "SuggestRemoteName=gcal-client" "Homepage=$homepage" \
    "RuntimeRepo=$runtime_repo" "IsRuntime=false" "GPGKey=$key_text" > "$site/$id.flatpakref"
cat > "$site/index.html" <<HTML
<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>gcal-client: Flatpak repository</title></head>
<body>
<h1>gcal-client: Flatpak repository</h1>
<p>Updates for the Flatpak of <a href="$homepage">gcal-client</a>.</p>
<p>To install: <a href="$id.flatpakref">$id.flatpakref</a> (opens in GNOME Software or
Discover), or download a <code>.flatpak</code> file from the
<a href="https://github.com/vsisl/gcal-client/releases/latest">newest release</a>.</p>
</body></html>
HTML
ls -l "$bundles"

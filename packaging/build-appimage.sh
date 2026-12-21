#!/bin/sh
# Packs a built gcal-client into an AppImage.
#
#   build-appimage.sh <binary> <version> <output folder> [<update information>]
#
# ARCH is the processor the binary was built for, as the AppImage names it: x86_64
# (the default) or aarch64. It goes into the file name, which the update information
# must match.
#
# Needs `appimagetool` on the PATH (https://github.com/AppImage/appimagetool) and,
# with update information, `zsyncmake` (package "zsync").
#
# APPIMAGE_RUNTIME, if set, is the runtime file to put at the front of the AppImage
# (https://github.com/AppImage/type2-runtime). Without it appimagetool downloads the
# newest one, which nothing has checked: releases set it to a file with a known
# checksum.
#
# Nothing but the binary goes in. It links to the C library and fontconfig and loads
# the desktop's own Wayland/X11, keyboard and OpenGL libraries when it starts: all of
# them belong to the system the AppImage runs on, and the AppImage project's list of
# libraries not to bundle names them. Build the binary on an old distribution, since
# it then runs on that one and every newer one.
#
# The update information is written into the AppImage, and a .zsync file is made
# beside it: with both published, tools such as Gear Lever find and fetch a newer
# version. See .github/workflows/release.yml for the line used for releases.
set -eu

binary=$1
version=$2
out=$3
update=${4:-}
arch=${ARCH:-x86_64}
case $arch in
    x86_64 | aarch64) ;;
    *) echo "ARCH must be x86_64 or aarch64, not $arch" >&2; exit 1 ;;
esac

id=io.github.vsisl.gcal_client
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app="$work/AppDir"

install -Dm755 "$binary" "$app/usr/bin/gcal-client"
install -Dm644 "$here/$id.desktop" "$app/usr/share/applications/$id.desktop"
install -Dm644 "$here/$id.metainfo.xml" "$app/usr/share/metainfo/$id.metainfo.xml"
install -Dm644 "$here/$id.svg" "$app/usr/share/icons/hicolor/scalable/apps/$id.svg"
# The icon is kept with Git LFS: a checkout without it holds a line of text instead.
if head -c 20 "$here/$id.png" | grep -q "git-lfs"; then
    echo "$id.png is a Git LFS pointer, not the picture: run 'git lfs pull'." >&2
    exit 1
fi
install -Dm644 "$here/$id.png" "$app/usr/share/icons/hicolor/256x256/apps/$id.png"
# What the AppImage format wants at the top: the launcher's entry, its icon, and the
# program to start.
ln -s "usr/share/applications/$id.desktop" "$app/$id.desktop"
ln -s "usr/share/icons/hicolor/256x256/apps/$id.png" "$app/$id.png"
ln -s "$id.png" "$app/.DirIcon"
cat > "$app/AppRun" <<'RUN'
#!/bin/sh
exec "$(dirname "$(readlink -f "$0")")/usr/bin/gcal-client" "$@"
RUN
chmod 755 "$app/AppRun"

mkdir -p "$out"
out=$(cd "$out" && pwd)
name="gcal-client-$version-$arch.AppImage"
# appimagetool writes the .zsync file into the folder it is run in.
cd "$out"
set --
if [ -n "${APPIMAGE_RUNTIME:-}" ]; then
    set -- --runtime-file "$APPIMAGE_RUNTIME"
fi
if [ -n "$update" ]; then
    set -- "$@" --updateinformation "$update"
fi
ARCH=$arch VERSION="$version" appimagetool "$@" "$app" "$name"
echo "$out/$name"

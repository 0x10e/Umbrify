#!/usr/bin/env bash
# Packages a Linux release of umbrify into a .tar.gz archive (with .desktop file and icons)
# and, when appimagetool is available, an AppImage. UMBRIFY_BUILD_VERSION names a nightly build. Nothing is uploaded.
#
# Usage:
#   tools/release-linux.sh [--out <dir>] [--no-build] [--appimage]

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/target/dist"
NO_BUILD=0
FORCE_APPIMAGE=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --out) OUT="$2"; shift 2 ;;
        --no-build) NO_BUILD=1; shift ;;
        --appimage) FORCE_APPIMAGE=1; shift ;;
        *) echo "Unknown option: $1" >&2; exit 2 ;;
    esac
done

VERSION="${UMBRIFY_BUILD_VERSION:-$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)}"
ARCH="$(uname -m)"
# What starts an AppImage. appimagetool alone would take the newest one. THIRD_PARTY.md names this version.
RUNTIME=20251108
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

# Nothing goes out without the licenses of what is in it.
(cd "$ROOT" && CARGO_INCREMENTAL=0 cargo run --locked -p umbrify-release -- licenses --check)

if [[ "$NO_BUILD" -eq 0 ]]; then
    (cd "$ROOT" && CARGO_INCREMENTAL=0 cargo build --release --locked -p umbrify-app)
fi

BIN="$ROOT/target/release/umbrify"
if [[ ! -x "$BIN" ]]; then
    echo "Release binary not found at $BIN" >&2
    exit 1
fi

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

STAGE="$OUT/umbrify-${VERSION}-${ARCH}-linux"
rm -rf "$STAGE"
mkdir -p "$STAGE/icons/hicolor/256x256/apps" "$STAGE/icons/hicolor/scalable/apps"

cp "$BIN" "$STAGE/umbrify"
chmod 0755 "$STAGE/umbrify"
cp "$ROOT/assets/icon/umbrify.png" "$STAGE/icons/hicolor/256x256/apps/umbrify.png"
cp "$ROOT/assets/icon/umbrify.svg" "$STAGE/icons/hicolor/scalable/apps/umbrify.svg"

cat > "$STAGE/umbrify.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Version=1.0
Name=umbrify
Comment=Native Spotify desktop client
Exec=umbrify --protocol-uri=%u
Icon=umbrify
Terminal=false
Categories=Audio;Music;Player;AudioVideo;
MimeType=x-scheme-handler/spotify;
StartupWMClass=umbrify
EOF

cat > "$STAGE/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"

mkdir -p "$BIN_DIR" "$DATA_DIR/applications" \
    "$DATA_DIR/icons/hicolor/256x256/apps" \
    "$DATA_DIR/icons/hicolor/scalable/apps" "$DATA_DIR/doc/umbrify"

install -m 0755 "$HERE/umbrify" "$BIN_DIR/umbrify"
install -m 0644 "$HERE/icons/hicolor/256x256/apps/umbrify.png" "$DATA_DIR/icons/hicolor/256x256/apps/umbrify.png"
install -m 0644 "$HERE/icons/hicolor/scalable/apps/umbrify.svg" "$DATA_DIR/icons/hicolor/scalable/apps/umbrify.svg"
install -m 0644 "$HERE/LICENSE" "$HERE/NOTICE.md" "$HERE/THIRD_PARTY.md" "$DATA_DIR/doc/umbrify"
sed "s|^Exec=.*|Exec=\"$BIN_DIR/umbrify\" --protocol-uri=%u|" "$HERE/umbrify.desktop" > "$DATA_DIR/applications/umbrify.desktop"

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA_DIR/applications" || true
echo "Installed umbrify to $BIN_DIR/umbrify"
EOF
chmod 0755 "$STAGE/install.sh"

cp "$ROOT/LICENSE" "$ROOT/NOTICE.md" "$ROOT/THIRD_PARTY.md" "$STAGE"

TARBALL="$OUT/umbrify-${VERSION}-${ARCH}-linux.tar.gz"
tar -C "$OUT" -czf "$TARBALL" "$(basename "$STAGE")"
ARTIFACTS=("$TARBALL")

if command -v appimagetool >/dev/null 2>&1; then
    if [[ "$ARCH" != x86_64 ]]; then
        echo "The AppImage runtime is only fixed for x86_64" >&2
        exit 1
    fi
    RUNTIME_FILE="$(mktemp)"
    trap 'rm -f "$RUNTIME_FILE"' EXIT
    curl -fsSL "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME/runtime-$ARCH" -o "$RUNTIME_FILE"
    echo "$RUNTIME_SHA256  $RUNTIME_FILE" | sha256sum --check
    APPDIR="$OUT/umbrify.AppDir"
    rm -rf "$APPDIR"
    mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/doc/umbrify"
    cp "$ROOT/LICENSE" "$ROOT/NOTICE.md" "$ROOT/THIRD_PARTY.md" "$APPDIR/usr/share/doc/umbrify"
    cp "$BIN" "$APPDIR/usr/bin/umbrify"
    cp "$STAGE/umbrify.desktop" "$APPDIR/umbrify.desktop"
    cp "$ROOT/assets/icon/umbrify.png" "$APPDIR/umbrify.png"
    ln -sf umbrify.png "$APPDIR/.DirIcon"
    cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/umbrify" "$@"
EOF
    chmod 0755 "$APPDIR/AppRun"
    APPIMAGE="$OUT/umbrify-${VERSION}-${ARCH}.AppImage"
    ARCH="$ARCH" appimagetool --runtime-file "$RUNTIME_FILE" "$APPDIR" "$APPIMAGE"
    rm -rf "$APPDIR"
    ARTIFACTS+=("$APPIMAGE")
elif [[ "$FORCE_APPIMAGE" -eq 1 ]]; then
    echo "appimagetool not found in PATH" >&2
    exit 1
fi

rm -rf "$STAGE"

(cd "$OUT" && sha256sum "${ARTIFACTS[@]##*/}" > SHA256SUMS.txt)
echo "umbrify $VERSION"
ls -lh "${ARTIFACTS[@]}" "$OUT/SHA256SUMS.txt"

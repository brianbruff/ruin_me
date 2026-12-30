#!/bin/bash
# Builds "SDR Waterfall.app" and a zip of it to share, in target/mac.
set -euo pipefail
cd "$(dirname "$0")/.."

name="SDR Waterfall"
target=aarch64-apple-darwin
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=target/mac
folder="$out/$name"
app="$folder/$name.app"
zip="$out/SDR-Waterfall-$version-apple-silicon.zip"

export MACOSX_DEPLOYMENT_TARGET=11.0
# Without this, the app would have your home folder's name in it, in the paths of source files.
separator=$'\x1f'
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=app${separator}--remap-path-prefix=$HOME=home"
cargo build --locked --profile dist --target "$target"

rm -rf "$folder" "$zip"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "target/$target/dist/sdr-waterfall" "$app/Contents/MacOS/"
cp macos/icon.icns "$app/Contents/Resources/"
python3 macos/licenses.py > "$app/Contents/Resources/Licenses.txt"
sed "s/VERSION/$version/" macos/Info.plist > "$app/Contents/Info.plist"
cp "macos/How to open.txt" "$folder/"
cp LICENSE "$folder/License.txt"
cp LICENSE "$app/Contents/Resources/"

# The app has to run on Macs without Homebrew.
if otool -L "$app/Contents/MacOS/sdr-waterfall" | tail -n +2 | grep -vE '^\s+(/usr/lib|/System/Library)/'; then
    echo "The app needs the libraries above, which other Macs don't have." >&2
    exit 1
fi

if grep -aqF "$HOME" "$app/Contents/MacOS/sdr-waterfall" "$app/Contents/Resources/Licenses.txt"; then
    echo "The app has the path of your home folder in it." >&2
    exit 1
fi

# "-" signs it for no one in particular, so other Macs ask before they open it. With a Developer ID certificate, set
# SIGN_AS to its name; Apple also has to notarize the app before that question goes away.
sign_as="${SIGN_AS:--}"
if [ "$sign_as" = "-" ]; then
    codesign --force --sign - "$app"
else
    codesign --force --options runtime --timestamp --sign "$sign_as" "$app"
fi
codesign --verify --strict "$app"

ditto -c -k --norsrc --noextattr --keepParent "$folder" "$zip"
du -h "$zip"

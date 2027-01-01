#!/usr/bin/env bash
# Uses the finished downloads like a person would: installs the app from the disk image, opens a
# folder, looks at a photo and marks it. Fails when one of these does not work.
set -euo pipefail

files=$(cd "$1" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
mkdir -p screens "$work/data" "$work/Sample photos" "$work/cli" "$work/disk"

swiftc -O -o "$work/screen" "$here/screen.swift"
screen() { "$work/screen" "$@"; }

echo "== Command line"
for n in 1 2 3; do screen photo "$work/Sample photos/IMG_$n.jpg" "$n"; done
unzip -q "$files"/nanopott-cli-*.zip -d "$work/cli"
lipo -archs "$work/cli/nanopott"
"$work/cli/nanopott" pack "$work/Sample photos" "$work/sample.npot" --keep-bursts
"$work/cli/nanopott" verify "$work/sample.npot"
"$work/cli/nanopott" restore "$work/sample.npot" "$work/restored"
diff -r "$work/Sample photos" "$work/restored"

echo "== Disk image"
hdiutil attach -nobrowse -readonly -mountpoint "$work/disk" "$files"/NanoPott-*.dmg
cp -R "$work/disk/NanoPott.app" "$work/NanoPott.app"
hdiutil detach "$work/disk"
app="$work/NanoPott.app"
codesign --verify --deep --strict --verbose=2 "$app"
program=$(/usr/libexec/PlistBuddy -c "Print CFBundleExecutable" "$app/Contents/Info.plist")
lipo -archs "$app/Contents/MacOS/$program"
/usr/libexec/PlistBuddy -c "Print LSMinimumSystemVersion" "$app/Contents/Info.plist"

echo "== App"
printf '{"recent_dirs":["%s"],"last_source_dir":"%s"}' "$work/Sample photos" "$work/Sample photos" > "$work/data/config.json"
close_app() { pkill -x "$program" || true; }
trap close_app EXIT
open -n --env "NANOPOTT_DATA_DIR=$work/data" "$app"
screen expect screens/1-start.png "Sample photos"
screen click "Sample photos"
screen expect screens/2-folder.png "IMG_1"
# The sample photos are magenta, a colour the app itself does not use
screen colour screens/3-photo.png
screen key k
screen expect screens/4-kept.png "Kept 1"
pgrep -x "$program" > /dev/null
echo "::notice title=macOS::The app starts, opens a folder, shows a photo and keeps it ($(sw_vers -productVersion), $(uname -m))"

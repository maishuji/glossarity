#!/usr/bin/env bash
# Acceptance check: install and uninstall, in a temporary directory.
# Needs desktop-file-validate. Run `cargo build --release` first.
cd "$(dirname "$0")/.." || exit 1
DIR=$(mktemp -d); trap 'rm -r "$DIR"' EXIT
set -e
make -s install DESTDIR="$DIR" PREFIX=/opt/test
(cd "$DIR" && find . -type f | sort)
"$DIR/opt/test/bin/glossarity" --version
for entry in "$DIR/opt/test/share/applications" "$DIR/etc/xdg/autostart"; do
  desktop-file-validate "$entry/glossarity.desktop"
  grep -q '^Exec=/opt/test/bin/glossarity$' "$entry/glossarity.desktop"
done
xmllint --noout "$DIR/opt/test/share/icons/hicolor/scalable/apps/glossarity.svg"
make -s uninstall DESTDIR="$DIR" PREFIX=/opt/test
test -z "$(find "$DIR" -type f)"
echo "install and uninstall: ok"

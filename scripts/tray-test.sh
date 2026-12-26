#!/usr/bin/env bash
# Acceptance check: the tray icon and the settings window, in a private session.
# The desktop's part, showing the icon, is replaced by the D-Bus calls it makes.
# Run `cargo build --release` first and keep the mouse out of the nested window.
SCREEN=700x500
. "$(dirname "$0")/nested.sh"
SETTINGS=$DIR/config/glossarity/settings.toml
passed=0; total=0
check() { # description, command...
  local text=$1; shift; total=$((total + 1))
  if "$@"; then passed=$((passed + 1)); echo "ok    $text"; else echo "MISS  $text"; fi
}
item() { # interface.method, arguments...
  local method=$1; shift
  gdbus call --session --dest "org.kde.StatusNotifierItem-$app-1" --object-path "$OBJECT" \
    --method "$method" "$@"
}
property() { item org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierItem "$1"; }
menu_click() { # label
  local id
  id=$(OBJECT=/MenuBar item com.canonical.dbusmenu.GetLayout 0 -- -1 '[]' |
    grep -oP "\((uint32 )?\K\d+(?=, \{[^{}]*'label': <'$1)" | tail -1)
  OBJECT=/MenuBar item com.canonical.dbusmenu.Event "$id" clicked '<0>' 0 >/dev/null
  sleep 1
}
windows() { xdotool search --name '^Glossarity settings$' 2>/dev/null | wc -l; }
OBJECT=/StatusNotifierItem

start_glossarity; sleep 0.5
check "the icon may be hidden by the desktop" grep -q Passive <<<"$(property Status)"
check "no window is open at first" test "$(windows)" -eq 0
on=$(property IconPixmap | md5sum)
[ -n "$ICONS" ] && property IconPixmap >"$ICONS-on.txt"
item org.kde.StatusNotifierItem.Activate 0 0 >/dev/null; sleep 2.5
check "a click opens the settings" test "$(windows)" -eq 1
import -window root "${SHOT:-$DIR/shot}-window.png" 2>/dev/null
item org.kde.StatusNotifierItem.Activate 0 0 >/dev/null; sleep 2.5
check "a second click does not open a second window" test "$(windows)" -eq 1
xdotool mousemove 30 30 click 1; sleep 1
check "the switch in the window turns it off" grep -q '^off' "$DIR/out.log"
check "the choice is saved" grep -q 'enabled = false' "$SETTINGS"
check "the icon changes" test "$(property IconPixmap | md5sum)" != "$on"
[ -n "$ICONS" ] && property IconPixmap >"$ICONS-off.txt"
menu_click 'Translate labels'
check "the menu turns it on again" grep -q 'enabled = true' "$SETTINGS"
xdotool mousemove 30 30 click 1; sleep 1
check "the open window has followed" grep -q 'enabled = false' "$SETTINGS"
import -window root "${SHOT:-$DIR/shot}-window2.png" 2>/dev/null
xdotool search --name '^Glossarity settings$' windowkill; sleep 0.5
second=$("$BIN" --debug); sleep 2.5
check "a second copy stops" grep -q 'already running' <<<"$second"
check "and opens the settings of the first" test "$(windows)" -eq 1
menu_click Quit
check "the menu quits" test -z "$(ps -o pid= -p $app)"
grep glossarity: "$DIR/out.log"
echo "$passed/$total passed"
pkill -P $$ glossarity; xdotool search --name '^Glossarity settings$' windowkill 2>/dev/null
[ "$passed" -eq "$total" ]

#!/usr/bin/env bash
# Acceptance check: labels of a GTK 3 window with a shadow, its menu and a
# submenu, in a nested X server. Needs KWin and the GTK 3 bindings for Python.
# Run `cargo build --release` first and keep the mouse out of the nested window.
SCREEN=1000x800
. "$(dirname "$0")/nested.sh"
cat >"$DIR/window.py" <<'P'
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk

window = Gtk.Window()
window.set_default_size(500, 400)
window.set_titlebar(Gtk.HeaderBar(show_close_button=True))
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
label = Gtk.Label(label="휴지통")
label.set_size_request(-1, 60)
box.pack_start(label, False, False, 0)
button = Gtk.MenuButton(label="편집")
box.pack_start(button, False, False, 0)
menu, inner = Gtk.Menu(), Gtk.Menu()
for text in ("잘라내기", "새 창"):
    menu.append(Gtk.MenuItem(label=text))
inner.append(Gtk.MenuItem(label="저장"))
submenu = Gtk.MenuItem(label="보기")
submenu.set_submenu(inner)
menu.append(submenu)
menu.show_all()
button.set_popup(menu)
window.add(box)
window.show_all()
Gtk.main()
P
kwin_x11 >/dev/null 2>&1 &
kwin=$!
sleep 2
GDK_BACKEND=x11 python3 "$DIR/window.py" >"$DIR/window.log" 2>&1 &
window=$!
# The first start waits for desktop services that are missing here.
for _ in $(seq 60); do
  for id in $(xdotool search --onlyvisible --pid $window 2>/dev/null); do
    shadow=$(xprop -id "$id" _GTK_FRAME_EXTENTS | sed -n 's/.*= //p' | tr -d ,)
    [ -n "$shadow" ] && break 2
  done
  sleep 1
done
[ -n "$shadow" ] || { echo "the GTK 3 window did not appear"; kill $window $kwin; exit 1; }
sleep 2
start_glossarity

passed=0; total=0
check() { # x y label english
  local before line shown=MISS
  xdotool mousemove "$1" "$2"; sleep 0.6
  before=$(wc -l <"$DIR/out.log")
  double_tap
  sleep 1
  line=$(tail -n +$((before + 1)) "$DIR/out.log" | head -1)
  total=$((total + 1))
  if [ "${line%%  =>*}" = "$3" ] && grep -qE "(=>  |/ )$4( /|  \[)" <<<"$line"; then
    passed=$((passed + 1)); shown=ok
  fi
  printf '%-4s expected "%s": %s\n' "$shown" "$4" "$line"
}

read -r left _ top _ <<<"$shadow"
read -r x y <<<"$(xwininfo -id "$id" | awk '/Absolute upper-left/{print $NF}' | xargs)"
x=$((x + left)); y=$((y + top + 47))
check $((x + 250)) $((y + 30)) '휴지통' 'Trash'
check $((x + 250)) $((y + 77)) '편집' 'Edit'
xdotool click 1; sleep 1
check $((x + 40)) $((y + 110)) '잘라내기' 'Cut'
check $((x + 40)) $((y + 136)) '새 창' 'New Window'
check $((x + 40)) $((y + 160)) '보기' 'View'
check $((x + 150)) $((y + 160)) '저장' 'Save'
import -window root "${SHOT:-$DIR/shot.png}" 2>/dev/null
echo "$passed/$total right"
grep glossarity: "$DIR/out.log"

kill $app $window $kwin
[ $passed = $total ]

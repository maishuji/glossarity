#!/usr/bin/env bash
# Acceptance check: labels of a GTK 4 window with a shadow, its context menu and
# a submenu, in a nested X server. Needs KWin and the GTK 4 bindings for Python.
# Run `cargo build --release` first and keep the mouse out of the nested window.
SCREEN=1000x800
. "$(dirname "$0")/nested.sh"
cat >"$DIR/window.py" <<'P'
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, Gio, Gtk

def start(app):
    window = Gtk.ApplicationWindow(application=app, title="gtk4-test")
    window.set_default_size(500, 400)
    window.set_titlebar(Gtk.HeaderBar())
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    for text in ("휴지통", "바탕 화면"):
        box.append(Gtk.Label(label=text, height_request=60))
    for name in ("one", "two"):
        app.add_action(Gio.SimpleAction.new(name))
    menu, inner = Gio.Menu(), Gio.Menu()
    menu.append("잘라내기(_T)", "app.one")
    menu.append("붙여넣기(_P)", "app.missing")  # shown as unavailable
    inner.append("Zed(으)로 열기", "app.two")
    inner.append("저장", "app.missing")
    menu.append_submenu("보기", inner)
    popover = Gtk.PopoverMenu.new_from_model(menu)
    popover.set_parent(box)
    popover.set_has_arrow(False)
    click = Gtk.GestureClick(button=3)
    def show(_gesture, _count, x, y):
        area = Gdk.Rectangle()
        area.x, area.y, area.width, area.height = int(x), int(y), 1, 1
        popover.set_pointing_to(area)
        popover.popup()
    click.connect("pressed", show)
    box.add_controller(click)
    window.set_child(box)
    window.present()

app = Gtk.Application()
app.connect("activate", start)
app.run()
P
export XDG_CACHE_HOME="$DIR/cache" XDG_DATA_HOME="$DIR/data"
kwin_x11 >/dev/null 2>&1 &
kwin=$!
sleep 2
GDK_BACKEND=x11 python3 "$DIR/window.py" >"$DIR/window.log" 2>&1 &
window=$!
# The first start waits for desktop services that are missing here.
for _ in $(seq 60); do
  main=$(xdotool search --onlyvisible --name '^gtk4-test$' | tail -1)
  [ -n "$main" ] && break
  sleep 1
done
[ -n "$main" ] || { echo "the GTK 4 window did not appear"; kill $window $kwin; exit 1; }
sleep 2
start_glossarity

place() { # window: position and size
  xwininfo -id "$1" | awk '/Absolute upper-left/{print $NF} /Width|Height/{print $NF}' | xargs
}
passed=0; total=0
check() { # x y label english
  local before line shown=MISS
  xdotool mousemove "$1" "$2"; sleep 0.4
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

shadow=$(xprop -id "$main" _GTK_FRAME_EXTENTS | sed 's/.*= //; s/,//g')
read -r left _ top _ <<<"$shadow"
[ "$left" -gt 0 ] || echo "warning: the window has no shadow, so it is not tested"
read -r x y width _ <<<"$(place "$main")"
middle=$((x + width / 2)); content=$((y + top + 47))
check $middle $((content + 30)) '휴지통' 'Trash'
check $middle $((content + 90)) '바탕 화면' 'Desktop'

xdotool mousemove $middle $((content + 200)) click 3; sleep 1.5
menu=$(xdotool search --onlyvisible --pid "$(xdotool getwindowpid "$main")" | grep -vx "$main" | tail -1)
read -r x y width height <<<"$(place "$menu")"
middle=$((x + width / 2)); row=$((y + height / 2))
check $middle $((row - 32)) '잘라내기(T)' 'Cut'
check $middle $row '붙여넣기(P)' 'Paste'
check $middle $((row + 32)) '보기' 'View'
import -window root "${SHOT:-$DIR/shot.png}" 2>/dev/null
xdotool click 1; sleep 1.5
read -r x y width height <<<"$(place "$menu")"
middle=$((x + width / 2)); row=$((y + height / 2))
check $middle $row 'Zed(으)로 열기' 'Open [Ww]ith Zed'
check $middle $((row + 32)) '저장' 'Save'
xdotool mousemove $middle $((row - 32)) click 1; sleep 1.5
read -r x y width height <<<"$(place "$menu")"
check $((x + width / 2)) $((y + height / 2)) '붙여넣기(P)' 'Paste'
echo "$passed/$total right"
grep glossarity: "$DIR/out.log"

kill $app $window $kwin
[ $passed = $total ]

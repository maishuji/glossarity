#!/usr/bin/env bash
# Acceptance check: the trigger and popup with an open Qt menu, in a nested X
# server. Needs Xephyr, xdotool, xprop and PyQt5. Run `cargo build --release`
# first and keep the mouse out of the nested window.
BIN=$(cd "$(dirname "$0")/.." && pwd)/target/release/glossarity
DIR=$(mktemp -d)
cat >"$DIR/menu.py" <<'P'
from PyQt5 import QtWidgets

def log(*words):
    print(*words, flush=True)

app = QtWidgets.QApplication([])
window = QtWidgets.QMainWindow()
window.setGeometry(50, 50, 500, 300)
menu = window.menuBar().addMenu("파일")
for text in ("새 창", "열기", "저장"):
    menu.addAction(text)
menu.aboutToHide.connect(lambda: log("closed"))
menu.triggered.connect(lambda action: log("clicked", action.text()))
window.show()
app.exec()
P
address=$(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.a11y.Bus.GetAddress | sed "s/^('//;s/',)\$//")
Xephyr :79 -noreset -screen 800x600 -title "Glossarity test" >/dev/null 2>&1 &
server=$!
sleep 2
export DISPLAY=:79
xprop -root -f AT_SPI_BUS 8s -set AT_SPI_BUS "$address"
stdbuf -oL "$BIN" --debug >"$DIR/out.log" 2>&1 &
app=$!
QT_QPA_PLATFORM=xcb QT_ACCESSIBILITY=1 python3 "$DIR/menu.py" >"$DIR/menu.log" 2>&1 &
menu=$!
sleep 3

count() { grep -c "$1" "$2"; }
answers() { count '=>' "$DIR/out.log"; }
tap() { xdotool keydown Control_L; sleep 0.05; xdotool keyup Control_L; sleep 0.1; }

xdotool mousemove 70 62 click 1; sleep 0.6
xdotool mousemove 75 92; sleep 0.3
for _ in $(seq 20); do tap; tap; sleep 0.6; done
echo "menu open: $(answers)/20 answers, $(count 'New Window' "$DIR/out.log")/20 right," \
  "menu closed $(count closed "$DIR/menu.log") times"
import -window root "${SHOT:-$DIR/shot.png}" 2>/dev/null
xdotool click 1; sleep 0.5
echo "click through to the menu: $(grep clicked "$DIR/menu.log")"

before=$(answers)
for _ in $(seq 20); do xdotool key ctrl+c; sleep 0.05; xdotool key ctrl+v; sleep 0.15; done
echo "20 fast copy and paste pairs: $(($(answers) - before)) false answers"
before=$(answers)
for _ in $(seq 5); do xdotool keydown Control_L click 1 keyup Control_L; sleep 0.1; done
echo "5 Ctrl+clicks: $(($(answers) - before)) false answers"
grep glossarity: "$DIR/out.log"

kill $app $menu
sleep 0.5
kill $server
rm -r "$DIR"

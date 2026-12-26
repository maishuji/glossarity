#!/usr/bin/env bash
# Acceptance check: the trigger and popup with an open Qt menu, in a nested X
# server. Needs PyQt5. Run `cargo build --release` first and keep the mouse out
# of the nested window.
SCREEN=800x600
. "$(dirname "$0")/nested.sh"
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
start_glossarity
QT_QPA_PLATFORM=xcb QT_ACCESSIBILITY=1 python3 "$DIR/menu.py" >"$DIR/menu.log" 2>&1 &
menu=$!
sleep 3

count() { grep -c "$1" "$2"; }

xdotool mousemove 70 62 click 1; sleep 0.6
xdotool mousemove 75 92; sleep 0.3
for _ in $(seq 20); do double_tap; sleep 0.6; done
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

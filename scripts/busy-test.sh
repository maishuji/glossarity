#!/usr/bin/env bash
# Regression check: labels stay readable in an application that sends bursts of
# accessibility events, as Anki does. Runs in a nested X server. Needs Xephyr,
# xdotool, xprop and PyQt5. Run `cargo build --release` first.
BIN=$(cd "$(dirname "$0")/.." && pwd)/target/release/glossarity
DIR=$(mktemp -d)
cat >"$DIR/busy.py" <<'P'
from PyQt5 import QtCore, QtWidgets

app = QtWidgets.QApplication([])
window = QtWidgets.QWidget()
window.setGeometry(50, 50, 600, 400)
button = QtWidgets.QPushButton("새 창", window)
button.setGeometry(10, 10, 200, 40)
labels = [QtWidgets.QLabel(str(n), window) for n in range(400)]
for label in labels:
    label.move(10, 200)

def toggle():
    for label in labels:
        label.setVisible(not label.isVisible())

timer = QtCore.QTimer()
timer.timeout.connect(toggle)
timer.start(200)
window.show()
app.exec()
P
address=$(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.a11y.Bus.GetAddress | sed "s/^('//;s/',)\$//")
Xephyr :77 -noreset -screen 800x600 -title "Glossarity test" >/dev/null 2>&1 &
server=$!
sleep 2
export DISPLAY=:77
xprop -root -f AT_SPI_BUS 8s -set AT_SPI_BUS "$address"
stdbuf -oL "$BIN" --debug >"$DIR/out.log" 2>&1 &
app=$!
sleep 1
QT_QPA_PLATFORM=xcb QT_ACCESSIBILITY=1 python3 "$DIR/busy.py" >/dev/null 2>&1 &
busy=$!
sleep 3
xdotool mousemove 120 80
for _ in $(seq 10); do
  for _ in 1 2; do xdotool keydown Control_L; sleep 0.05; xdotool keyup Control_L; sleep 0.1; done
  sleep 0.8
done
tail -n +2 "$DIR/out.log"
echo "busy application: $(grep -c 'New Window' "$DIR/out.log")/10 right"
kill $app $busy
sleep 0.5
kill $server
rm -r "$DIR"

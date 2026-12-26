#!/usr/bin/env bash
# Regression check: labels stay readable in an application that sends bursts of
# accessibility events, as Anki does. Needs PyQt5. Run
# `cargo build --release` first and keep the mouse out of the nested window.
SCREEN=800x600
. "$(dirname "$0")/nested.sh"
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
start_glossarity
QT_QPA_PLATFORM=xcb QT_ACCESSIBILITY=1 python3 "$DIR/busy.py" >/dev/null 2>&1 &
busy=$!
sleep 3
xdotool mousemove 120 80
for _ in $(seq 10); do
  double_tap
  sleep 0.8
done
tail -n +2 "$DIR/out.log"
echo "busy application: $(grep -c 'New Window' "$DIR/out.log")/10 right"
kill $app $busy

#!/usr/bin/env bash
# Checks the trigger and popup with an open Qt menu inside a nested X server.
# Needs Xephyr, xdotool, ImageMagick and PyQt5. Build the prototype first.
B=$(cd "$(dirname "$0")" && pwd)/target/debug; T=$(mktemp -d)
cat > $T/menu.py <<'P'
import sys
from PyQt5 import QtWidgets
app=QtWidgets.QApplication(sys.argv); w=QtWidgets.QMainWindow(); w.setGeometry(50,50,500,300)
m=w.menuBar().addMenu('File'); [m.addAction(t) for t in ('New','Open','Save')]
def log(*x): print(*x,flush=True)
m.aboutToShow.connect(lambda: log('MENU open')); m.aboutToHide.connect(lambda: log('MENU closed'))
m.hovered.connect(lambda x: log('hover',x.text())); m.triggered.connect(lambda x: log('clicked',x.text()))
w.show(); app.exec()
P
Xephyr :79 -screen 800x600 -title "Glossarity test - please keep the mouse out" >$T/x.log 2>&1 & XP=$!
sleep 2; export DISPLAY=:79
QT_QPA_PLATFORM=xcb python3 $T/menu.py >$T/menu.log 2>&1 & MP=$!
stdbuf -oL $B/popup >$T/popup.log 2>&1 & PP=$!
sleep 2
n(){ grep -c "$1" $2 || true; }
dt(){ xdotool keydown Control_L; sleep .05; xdotool keyup Control_L; sleep .1; xdotool keydown Control_L; sleep .05; xdotool keyup Control_L; }
xdotool mousemove 70 62 click 1; sleep .6; xdotool mousemove 75 92; sleep .3
ok=0; moved=0; for i in $(seq 20); do b=$(n shown $T/popup.log); dt; sleep .5; [ $(n shown $T/popup.log) -gt $b ] && ok=$((ok+1)); xdotool getmouselocation | grep -q 'x:75 y:92' || moved=$((moved+1)); done
echo "menu open: detected $ok/20, menu closed $(n closed $T/menu.log) times, pointer disturbed $moved times"
import -window root $T/shot.png
echo "--mouse through menu"; for y in 116 140; do xdotool mousemove 80 $y; sleep .4; done; grep hover $T/menu.log | uniq | tail -4
xdotool click 1; sleep .4; tail -2 $T/menu.log
echo "--menu closed: 20 copy/paste"; b=$(n shown $T/popup.log); for i in $(seq 20); do xdotool key ctrl+c; sleep .05; xdotool key ctrl+v; sleep .15; done; echo "false triggers $(( $(n shown $T/popup.log)-b ))"
echo "--ctrl-click pairs"; b=$(n shown $T/popup.log); for i in 1 2 3 4 5; do xdotool keydown Control_L click 1 keyup Control_L; sleep .1; done; echo "false triggers $(( $(n shown $T/popup.log)-b ))"
grep -iE 'error|panic' $T/popup.log $T/menu.log || true
kill $PP $MP $XP; echo $T/shot.png

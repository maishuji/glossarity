#!/usr/bin/env bash
# Acceptance check: settings, text size, and on/off, in a private session. Needs PyQt5. Run `cargo build --release` first and keep the mouse out
# of the nested window.
SCREEN=1000x700
. "$(dirname "$0")/nested.sh"
cat >"$DIR/window.py" <<'P'
from PyQt5 import QtWidgets

class Window(QtWidgets.QWidget):
    def wheelEvent(self, event):
        print("wheel", flush=True)

app = QtWidgets.QApplication([])
window = Window()
window.setGeometry(50, 50, 500, 300)
label = QtWidgets.QLabel("설정", window)
label.setGeometry(0, 0, 500, 220)
japanese = QtWidgets.QLabel("設定", window)
japanese.setGeometry(0, 220, 500, 80)
window.show()
app.exec()
P
SETTINGS=$DIR/config/glossarity/settings.toml
reload() {
  gdbus call --session --dest io.github.maishuji.Glossarity --object-path \
    /io/github/maishuji/Glossarity --method io.github.maishuji.Glossarity1.Reload >/dev/null
  sleep 0.8
}
passed=0; total=0
check() { # description, command...
  local text=$1; shift; total=$((total + 1))
  if "$@"; then passed=$((passed + 1)); echo "ok    $text"; else echo "MISS  $text"; fi
}
last() { tail -1 "$DIR/out.log" | grep -q "$1"; }
wheel_events() { grep -c wheel "$DIR/window.log"; }
ctrl_wheel() { # button, times
  xdotool keydown Control_L
  for _ in $(seq "$2"); do xdotool click "$1"; sleep 0.1; done
  xdotool keyup Control_L; sleep 0.3
}
shot() { import -window root "$1" 2>/dev/null; }

start_glossarity
QT_QPA_PLATFORM=xcb QT_ACCESSIBILITY=1 python3 "$DIR/window.py" >"$DIR/window.log" 2>&1 &
window=$!
sleep 2
xdotool mousemove 80 200; sleep 0.3

ctrl_wheel 4 2
check "without a popup, Ctrl + wheel reaches the application" test "$(wheel_events)" -eq 2
double_tap; sleep 0.5
check "the label is translated to English" last "Settings"
shot "${SHOT:-$DIR/shot}-100.png"
xdotool click 4; sleep 0.3
check "with a popup, the wheel alone still reaches it" test "$(wheel_events)" -eq 3
ctrl_wheel 4 5
check "with a popup, Ctrl + wheel does not" test "$(wheel_events)" -eq 3
check "each step changes the size once" last "150 %"
shot "${SHOT:-$DIR/shot}-150.png"
check "the size is not saved at each step" test ! -e "$SETTINGS"
sleep 4.5
check "it is saved when the popup closes" grep -q '= 150' "$SETTINGS"
ctrl_wheel 5 1
check "then the application has Ctrl + wheel again" test "$(wheel_events)" -eq 4
double_tap; sleep 0.4; ctrl_wheel 5 2
check "the size is remembered" last "130 %"
sleep 4.5

sed -i 's/^target.*/target = "fr"/' "$SETTINGS"; reload; double_tap; sleep 0.5
check "the target language changes while running" last "Paramètres\|Configur"
sed -i 's/^enabled.*/enabled = false/' "$SETTINGS"; reload
before=$(answers); double_tap; sleep 0.5
check "nothing happens while off" test "$(answers)" -eq "$before"
sed -i 's/^enabled.*/enabled = true/' "$SETTINGS"; reload; double_tap; sleep 0.5
check "it works again when on" test "$(answers)" -gt "$before"

kill $app; sleep 0.5; start_glossarity; double_tap; sleep 0.5
check "settings survive a restart" last "Paramètres\|Configur"

sed -i 's/^source.*/source = "ja"/; s/^target.*/target = "en"/' "$SETTINGS"; reload
xdotool mousemove 80 310; sleep 0.3
double_tap; sleep 0.5
check "the source language changes while running" last "設定.*Setting\|設定.*Configur"
shot "${SHOT:-$DIR/shot}-ja.png"
sleep 4.5
xdotool mousemove 80 200; sleep 0.3; double_tap; sleep 0.5
check "labels of the former language are no longer translated" last "No translation found"
grep glossarity: "$DIR/out.log"
echo "$passed/$total passed"
kill $app $window
[ "$passed" -eq "$total" ]

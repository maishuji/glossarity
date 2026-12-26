# Shared by the acceptance scripts, which source it with a screen size in SCREEN.
# It runs the calling script again in a private desktop session: a nested X
# server, its own D-Bus and its own settings. Simulated keys and settings never
# reach the real session, and a running Glossarity is not disturbed.
# Needs Xephyr, xdotool, xprop, xrdb and dbus-run-session.
BIN=$(cd "$(dirname "$0")/.." && pwd)/target/release/glossarity

if [ -z "$NESTED_DIR" ]; then
  [ -x "$BIN" ] || { echo "run cargo build --release first" >&2; exit 1; }
  NESTED_DIR=$(mktemp -d)
  mkfifo "$NESTED_DIR/display"
  # Without -noreset the server forgets its properties between two programs.
  Xephyr -displayfd 3 -noreset -screen "$SCREEN" \
    -title "Glossarity test: keep the mouse out" \
    3>"$NESTED_DIR/display" >/dev/null 2>&1 &
  server=$!
  read -r display <"$NESTED_DIR/display"
  env -u XDG_CURRENT_DESKTOP NESTED_DIR="$NESTED_DIR" DISPLAY=":$display" \
    XDG_CONFIG_HOME="$NESTED_DIR/config" dbus-run-session -- "$0" "$@" \
    2>"$NESTED_DIR/errors" > >(grep --line-buffered -v SpiRegistry)
  # Not a pipe: helpers of the desktop would keep it open and block this script.
  status=$?
  grep -E "$(basename "$0"): line" "$NESTED_DIR/errors" >&2
  kill $server
  rm -r "$NESTED_DIR"
  exit $status
fi

DIR=$NESTED_DIR
address=$(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.a11y.Bus.GetAddress | sed "s/^('//;s/',)\$//")
xprop -root -f AT_SPI_BUS 8s -set AT_SPI_BUS "$address"

tap() { xdotool keydown Control_L; sleep 0.05; xdotool keyup Control_L; sleep 0.1; }
double_tap() { tap; tap; }
# Starts Glossarity and waits until it can answer.
start_glossarity() {
  stdbuf -oL "$BIN" --debug >"$DIR/out.log" 2>&1 &
  app=$!
  until grep -q '^ready' "$DIR/out.log"; do sleep 0.1; done
}
answers() { grep -c '=>' "$DIR/out.log"; }

#!/usr/bin/env bash
# Acceptance check: 20 labels of Dolphin in Korean, in a nested X server.
# Usage: scripts/dolphin-test.sh [scale]
# Needs Xephyr, xdotool, xprop and Dolphin with its Korean translations. Run
# `cargo build --release` first and keep the mouse out of the nested window. Positions
# match Dolphin 22.12 with its default layout.
SCALE=${1:-1}
BIN=$(cd "$(dirname "$0")/.." && pwd)/target/release/glossarity
DIR=$(mktemp -d); mkdir "$DIR/home" "$DIR/files"; touch "$DIR/files/a.txt"

address=$(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.a11y.Bus.GetAddress | sed "s/^('//;s/',)\$//")
# Without -noreset the server forgets the property set below.
Xephyr :81 -noreset -screen 1700x1000 -title "Glossarity test" >/dev/null 2>&1 &
server=$!
sleep 2
export DISPLAY=:81
xprop -root -f AT_SPI_BUS 8s -set AT_SPI_BUS "$address"
env -u QT_SCREEN_SCALE_FACTORS QT_SCALE_FACTOR="$SCALE" LANGUAGE=ko LC_ALL=ko_KR.UTF-8 \
  XDG_CONFIG_HOME="$DIR/home" XDG_DATA_HOME="$DIR/home" XDG_CACHE_HOME="$DIR/home" \
  dolphin --new-window "$DIR/files" >/dev/null 2>&1 &
dolphin=$!
sleep 6
# Only for Glossarity: Dolphin, already started, would apply it on top of its own.
echo "Xft.dpi: $(python3 -c "print(round(96 * $SCALE))")" | xrdb -merge
stdbuf -oL "$BIN" --debug >"$DIR/out.log" 2>&1 &
app=$!
sleep 4
head -1 "$DIR/out.log"

read_ok=0; translated=0; total=0
at() { python3 -c "print(round($1 * $SCALE), round($2 * $SCALE))"; }
check() { # x y label english
  local before line shown
  xdotool mousemove $(at "$1" "$2"); sleep 0.5
  before=$(wc -l <"$DIR/out.log")
  for _ in 1 2; do
    xdotool keydown Control_L; sleep 0.05; xdotool keyup Control_L; sleep 0.1
  done
  sleep 0.8
  line=$(tail -n +$((before + 1)) "$DIR/out.log" | head -1)
  total=$((total + 1)); shown=MISS
  [ "${line%%  =>*}" = "$3" ] && read_ok=$((read_ok + 1))
  if grep -qiE "(=>  |/ )$4( /|  \[)" <<<"$line"; then
    translated=$((translated + 1)); shown=ok
  fi
  printf '%-4s expected "%s": %s\n' "$shown" "$4" "$line"
}

check 38 87 '홈' 'Home'
check 60 113 '바탕 화면' 'Desktop'
check 58 165 '다운로드' 'Downloads'
check 50 269 '휴지통' 'Trash'
check 60 325 '네트워크' 'Network'
check 60 407 '최근 위치' 'Recent Locations'
check 650 23 '나누기' 'Split'
echo "-- context menu"
xdotool mousemove $(at 600 200) click 3; sleep 1.2
check 680 218 '새로 만들기' 'Create New'
check 680 243 '다음으로 폴더 열기(O)' 'Open Folder with'
check 680 276 '위치에 추가' 'Add to Places'
check 680 309 '정렬 순서' 'Sort By'
import -window root "${SHOT:-$DIR/shot.png}" 2>/dev/null
check 680 394 'K3b로 데이터 프로젝트 만들기' 'Create Data Project with K3b'
check 680 420 '압축' 'Compress'
check 680 505 '속성' 'Properties'
xdotool key Escape; sleep 0.3; xdotool key Escape; sleep 0.6
echo "-- hamburger menu"
xdotool mousemove $(at 737 23) click 1; sleep 1.2
check 830 109 '현재 보기의 동작' 'Actions for Current View'
check 830 161 '필터...' 'Filter'
check 830 194 '새 창(W)' 'New Window'
check 830 246 '터미널 열기' 'Open Terminal'
check 830 383 '설정' 'Configure'
check 830 409 '도움말(H)' 'Help'
echo "read exactly: $read_ok/$total, right translation in the first three: $translated/$total"
grep -o '[0-9]* ms' "$DIR/out.log" | tail -n +2 | sort -n | awk '{t[NR]=$1} END {print "time: median " t[int((NR+1)/2)] " ms, longest " t[NR] " ms"}'
grep glossarity: "$DIR/out.log"

kill $app $dolphin
sleep 0.5
kill $server
rm -r "$DIR"

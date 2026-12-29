#!/usr/bin/env bash
# Opens the packed Linux app on a screen of its own, with one finished model in the gallery, and
# opens that model: smoke-linux.sh <unpacked release> <output folder>
# Fails when the window does not appear or a page stays blank.
set -euo pipefail
app=$(realpath "$1")
mkdir -p "$2"
out=$(realpath "$2")
here=$(dirname "$(realpath "$0")")
size=1360x860
colours_of_a_real_page=200   # an empty window has a handful

home=$out/home
mkdir -p "$home/library"
cp -r "$here/sample/1-1" "$home/library/"
export REAL_GENERATOR_HOME=$home DISPLAY=:77 LIBGL_ALWAYS_SOFTWARE=1
Xvfb $DISPLAY -screen 0 ${size}x24 & screen=$!
trap 'kill ${window_app:-} $screen 2>/dev/null || true' EXIT
sleep 2
dbus-run-session -- "$app/a-real-generator" > "$out/app.log" 2>&1 & window_app=$!

window=$(timeout 60 xdotool search --sync --onlyvisible --name 'A Real Generator' | head -1)
xdotool windowmove "$window" 0 0 windowsize "$window" ${size/x/ }
sleep 8

shot() {
  import -window root "$out/$1.png"
  local colours
  colours=$(identify -format %k "$out/$1.png")
  echo "$1: $colours colours"
  [ "$colours" -ge $colours_of_a_real_page ] || { echo "the page is blank"; cat "$out/app.log"; exit 1; }
}
shot start
click() { xdotool mousemove "$1" "$2" click 1; sleep 4; }
click 165 26    # the Gallery tab
shot gallery
click 120 230   # the only model
shot model
kill -0 $window_app || { cat "$out/app.log"; exit 1; }

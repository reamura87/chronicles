#!/usr/bin/env bash
# Run inside an isolated Xvfb display. Only capture the game window.
set -euo pipefail
# Avoid competing with software rendering for every core during OCR.
export OMP_THREAD_LIMIT=1 MAGICK_THREAD_LIMIT=1
mkdir -p preview-evidence
binary="$PWD/target/debug/chronicles_game"
"$binary" --profile-region | tee preview-evidence/profile.txt
# The HUD may appear before the terrain pipeline on software GPUs.
# Check the right side of the scene, away from both the HUD and avatar.
wait_landscape() {
  for attempt in $(seq 1 24); do
    sleep 1
    capture "$1"
    local spread
    spread=$(convert "preview-evidence/$1.png" -crop 360x460+880+150 +repage -colorspace Gray -format '%[fx:standard_deviation]' info:)
    if awk -v s="$spread" 'BEGIN {exit !(s > 0.025)}'; then
      sleep 2
      capture "$1"
      return
    fi
  done
  return 1
}
# Where the game was when it crashed, and what else was going on.
ulimit -c unlimited
crash() {
  local core="/tmp/core.$pid"
  # The process stays until its memory is written, which takes a while.
  for attempt in $(seq 1 120); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 1
  done
  test -s "$core" || return 0
  timeout 300 gdb -batch -iex 'set debuginfod enabled off' -ex 'bt 40' -ex 'info registers rip rsp' -ex 'x/3i $pc' -ex 'thread apply all bt 6' \
    "$binary" "$core" >preview-evidence/crash.txt 2>&1 || true
  grep -Ev '^\[New LWP' preview-evidence/crash.txt | head -90
}
finish() {
  local code=$?
  kill "$pid" 2>/dev/null || true
  if (( code )); then
    tail -40 preview-evidence/game.log
    crash
  fi
  rm -rf "$scratch"
}
stop_preview() {
  kill "$pid"
  wait "$pid" || true
}
# Every part starts the game anew, so that one which fails hides no other.
failed=()
part() {
  echo "=== $1"
  set +e
  ( set -e; scratch=$(mktemp -d); "$1" )
  local code=$?
  set -e
  if (( code )); then
    echo "=== $1 failed"
    failed+=("$1")
  fi
}
# The information panel starts hidden in play. Keep it open to read it.
start_preview() {
( cd "$scratch" && exec nice -n 5 "$binary" --show-panel "$@" ) >>preview-evidence/game.log 2>&1 &
pid=$!
trap finish EXIT
for attempt in $(seq 1 60); do
  kill -0 "$pid"
  window=$(xdotool search --onlyvisible --pid "$pid" | head -1 || true)
  if [[ -n "$window" ]]; then break; fi
  sleep 1
done
test -n "$window"
xdotool windowfocus "$window"
}
capture() {
  kill -0 "$pid"
  # Without its window, `import` waits for a click on another one.
  timeout 30 import -window "$window" -define png:compression-level=1 "preview-evidence/$1.png"
}
read_hud() {
    capture "$1"
    convert "preview-evidence/$1.png" -crop 480x700+0+0 +repage -resize 200% -colorspace Gray -negate -depth 8 -define png:compression-level=1 png:- |
      tesseract stdin stdout --psm 6 >"preview-evidence/$1.txt"
}
expect_hud() {
  for attempt in $(seq 1 60); do
    sleep 1
    read_hud "$1"
    if grep -Eiq "$2" "preview-evidence/$1.txt"; then
      cat "preview-evidence/$1.txt"
      return
    fi
  done
  cat "preview-evidence/$1.txt"
  return 1
}
# A software renderer can take seconds for a frame, and keys pressed within
# one frame count as pressed together. Wait until the last one has shown.
expect_gone() {
  for attempt in $(seq 1 60); do
    sleep 1
    read_hud "$1"
    if grep -Eiq 'Playing' "preview-evidence/$1.txt" && ! grep -Eiq "$2" "preview-evidence/$1.txt"; then
      return
    fi
  done
  cat "preview-evidence/$1.txt"
  return 1
}
# Walk with key $2 in short steps until the panel shows $3. Held down, one
# would be past it before the picture of it had been read.
walk_until() {
  for attempt in $(seq 1 40); do
    read_hud "$1"
    if grep -Eiq "$3" "preview-evidence/$1.txt"; then return; fi
    xdotool keydown "$2"
    sleep 1
    xdotool keyup "$2"
    sleep 2
  done
  cat "preview-evidence/$1.txt"
  return 1
}
# Without a mode the game makes up a new world. These steps know the classic
# village and its residents, and its view from above.
village() {
start_preview --debug-001 --no-film
expect_hud direct 'Playing Arthur'
xdotool keydown F3
expect_hud terrain 'Terrain overview'
sleep 2
capture terrain
xdotool keyup F3
expect_hud valley 'Isometric'
xdotool keydown t
expect_hud shoulder 'Third person'
# Let the first perspective pipeline finish compiling before checking the scene.
sleep 3
capture shoulder
contrast=$(convert preview-evidence/shoulder.png -gravity Center -crop 36%x70%+0+0 +repage -colorspace Gray -format '%[fx:standard_deviation]' info:)
awk -v c="$contrast" 'BEGIN {exit !(c > 0.025)}'
xdotool keydown Right
sleep 1
xdotool keyup Right
capture orbit
xdotool keyup t
xdotool keydown i
expect_hud portrait 'Arrows to orbit'
xdotool key space
expect_hud still PAUSED
xdotool keydown b
expect_hud blink 'Blink preview'
xdotool keyup b
expect_hud reopened 'Arrows to orbit'
xdotool keyup i
xdotool key F2
sleep 3
expect_hud studio 'CHARACTER STUDIO'
xdotool mousemove --window "$window" 247 210 mousedown 1
sleep 1
xdotool mouseup 1
sleep 2
capture edited
if cmp -s preview-evidence/studio.png preview-evidence/edited.png; then exit 1; fi
xdotool key Home
sleep 1
xdotool key F2
sleep 1
xdotool keydown i
sleep 1
xdotool keydown Shift_L
expect_hud aruBody 'Full body'
# Sample a full IK cycle on a stationary root in the inspection camera.
xdotool keydown Right
sleep 0.62
xdotool keyup Right
for step in $(seq -w 0 23); do
  xdotool key period
  sleep 0.8
  capture "stride-$step"
done
xdotool keyup Shift_L
xdotool keyup i
sleep 1
xdotool keydown i
sleep 1
xdotool key Tab
expect_hud senaFace 'Inspect Selena'
xdotool keydown Shift_L
expect_hud senaBody 'Full body'
# Pose 4 puts the forward knee close to its maximum bend.
for pose in 0 1 2 3 4; do
  xdotool key period
  sleep 0.8
done
capture senaStep
xdotool keyup Shift_L
sleep 1
xdotool key Tab
expect_hud lumaFace 'Inspect Luna'
xdotool key Tab
expect_hud aruFace 'Inspect Arthur'
xdotool keyup i
xdotool key space
expect_hud iso 'Isometric'
xdotool keydown w
expect_hud landmark 'Landmark boundary'
xdotool keyup w
xdotool key Tab
expect_hud selectedSena 'Inspect Selena'
xdotool key p
expect_hud inspect 'Switch disables achievements'
grep -Eiq 'Playing Arthur' preview-evidence/inspect.txt
grep -Eiq 'Achievements ON' preview-evidence/inspect.txt
xdotool key Escape
expect_gone cancelled 'Switch disables'
grep -Eiq 'Playing Arthur' preview-evidence/cancelled.txt
grep -Eiq 'Achievements ON' preview-evidence/cancelled.txt
# A resident can temporarily be inside scenery on a legacy autonomous route.
for attempt in $(seq 1 6); do
  xdotool key p
  expect_hud warning 'Switch disables achievements'
  xdotool key Return
  expect_hud switched 'Playing Selena|Path blocked'
  if grep -Eiq 'Playing Selena' preview-evidence/switched.txt; then break; fi
done
grep -Eiq 'Playing Selena' preview-evidence/switched.txt
grep -Eiq 'Achievements OFF' preview-evidence/switched.txt
xdotool key space
expect_hud frozen PAUSED
xdotool key F5
expect_hud playerSaved 'Saved at tick'
test -s "$scratch/saves/debug-001/player.json"
xdotool key F9
expect_hud playerLoaded 'Loaded at tick'
grep -Eiq 'PAUSED' preview-evidence/playerLoaded.txt
grep -Eiq 'Playing Selena' preview-evidence/playerLoaded.txt
grep -Eiq 'Achievements OFF' preview-evidence/playerLoaded.txt
stop_preview
}
flora() {
for group in upland wet; do
  start_preview --flora-preview "--$group"
  wait_landscape "$group"
  stop_preview
done
}
crossing() {
start_preview --profile-crossing --no-film
expect_hud westbank 'Playing Arthur'
wait_landscape westbank
echo 'crossing-start' >>preview-evidence/game.log
xdotool keydown d
for attempt in $(seq 1 360); do
  sleep 0.5
  if grep -q '^frame 1 0 ' preview-evidence/game.log; then break; fi
done
xdotool keyup d
sleep 3
capture eastbank
grep '^VmRSS:' "/proc/$pid/status" >>preview-evidence/profile.txt
awk '/^crossing-start/ {ready=1} ready && /^frame / {print}' preview-evidence/game.log >preview-evidence/frames.txt
grep -q '^frame 1 0 ' preview-evidence/frames.txt
stop_preview
}
# Walk the west grove, break a rock, then restore in a new process. A tree
# takes an axe, which nobody has at the start.
grove() {
start_preview --harvest-preview
expect_hud grove 'Need an axe'
wait_landscape grove
xdotool keydown t
expect_hud foliage 'Third person'
wait_landscape foliage
xdotool keyup t
sleep 1
# Round the tree, which stands in the way.
walk_until around a 'X +[^0-9]{0,2}1[4-9][0-9]'
walk_until quarry s 'Break rock'
xdotool keydown e
expect_hud stone 'Rock broken'
xdotool keyup e
xdotool key F5
expect_hud gathered 'Saved at tick'
test -s "$scratch/saves/grove/player.json"
stop_preview
start_preview --harvest-preview
expect_hud fresh 'Need an axe'
xdotool key F9
expect_hud supplies 'Loaded at tick'
grep -Eiq 'Stone +2' preview-evidence/supplies.txt
xdotool key 7
expect_hud locked 'Need an axe'
xdotool key 5
expect_hud handle 'Need more wood'
xdotool key F4
expect_hud survey 'Earthworks'
xdotool key e
expect_hud dug 'Dug ground'
xdotool key F5
expect_hud trench 'Saved at tick'
xdotool key r
expect_hud restored 'Raised ground'
xdotool key F9
expect_hud reloaded 'Loaded at tick'
xdotool key F4
expect_hud reclaimed 'Earthworks'
xdotool key Up
sleep 1
xdotool key r
expect_hud berm 'Raised ground'
# Take a closer look at a one-metre cut and bank at the same position.
xdotool keydown z
sleep 2
xdotool keyup z
xdotool key Right
sleep 1
for i in 1 2 3; do xdotool key e; sleep 1; done
capture excavation
xdotool key Up
sleep 1
for i in 1 2 3; do xdotool key r; sleep 1; done
capture embankment
xdotool key F4
sleep 1
capture grading
stop_preview
}
water() {
start_preview --water-preview --capture-water
expect_hud channel 'Earthworks'
# Keep unique rendered frames, not repeats from polling a software display.
last=""
count=0
for attempt in $(seq 1 520); do
  capture sample
  hash=$(convert preview-evidence/sample.png -crop 800x580+460+30 +repage -depth 8 rgb:- | sha256sum)
  if [[ "$hash" != "$last" ]]; then
    last="$hash"
    count=$((count+1))
    mv preview-evidence/sample.png "preview-evidence/flow-$(printf '%03d' "$count").png"
    if (( count == 108 )); then break; fi
  fi
  sleep 0.12
done
echo "Distinct water preview frames: $count"
test "$count" -ge 24
xdotool key F5
expect_hud watersaved 'Saved at tick'
xdotool key F9
expect_hud waterloaded 'Loaded at tick'
stop_preview
}
market() {
start_preview --market-preview
expect_hud running RUNNING
expect_hud clock 'Day clock'
xdotool key m
expect_hud bought 'Bought one portion'
xdotool key space
expect_hud saving PAUSED
xdotool key F5
expect_hud saved 'Saved at tick'
test -s "$scratch/saves/market.json"
xdotool key space
expect_hud playing RUNNING
xdotool key c
expect_hud firstmeal 'Ate one portion'
xdotool key F9
expect_hud restored 'Loaded at tick'
grep -Eiq 'PAUSED' preview-evidence/restored.txt
xdotool key space
expect_hud continued RUNNING
xdotool key c
expect_hud ate 'Ate one portion'
xdotool mousemove --window "$window" 870 420 click 3
expect_hud walking 'Walking to [-0-9]+,|Destination reached'
xdotool key x
expect_hud stopped 'Stopped here'
xdotool key g
expect_hud market 'Market purchase complete'
xdotool key l
expect_hud automatic 'Automatic movement'
xdotool key space
expect_hud paused PAUSED
xdotool key 4
sleep 1
xdotool key Tab
expect_hud selected 'SELECTED.*Selena'
grep -Eiq 'Speed.*4[xX]' preview-evidence/selected.txt
# A software renderer may need multiple seconds to present a frame.
# Keep the input held until the paused scene changes, bounded by eight polls.
convert preview-evidence/selected.png -gravity East -crop 50%x100%+0+0 +repage preview-evidence/selected-scene.png
xdotool keydown d keydown q
for attempt in $(seq 1 8); do
  sleep 1
  capture moved
  convert preview-evidence/moved.png -gravity East -crop 50%x100%+0+0 +repage preview-evidence/moved-scene.png
  delta=$(convert preview-evidence/{selected,moved}-scene.png -compose difference -composite -colorspace Gray -format '%[fx:mean]' info:)
  if awk -v d="$delta" 'BEGIN {exit !(d > 0.001)}'; then break; fi
done
xdotool keyup d keyup q
echo "Mean camera difference: $delta"
awk -v d="$delta" 'BEGIN {exit !(d > 0.001)}'
xdotool key space
expect_hud resumed RUNNING
}

for name in village flora crossing grove water market; do part "$name"; done
if (( ${#failed[@]} )); then
  echo "Failed: ${failed[*]}"
  exit 1
fi

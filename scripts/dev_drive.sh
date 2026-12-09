#!/bin/sh
# Drives a debug build of nox for UI / integration testing (by hand or by an AI agent), isolated
# from any nox the user runs, including the release app an agent may itself be running in:
#
#   scripts/dev_drive.sh start [app args…]   build, launch with a scratch NOX_HOME, print PID
#   scripts/dev_drive.sh type <text>         type text
#   scripts/dev_drive.sh key <key> [mods…]   e.g. `key t cmd`, `key return`, `key p cmd shift`
#   scripts/dev_drive.sh click <x> <y>       click at screen coordinates (points)
#   scripts/dev_drive.sh shot <file.png>     screenshot of the app's front window
#   scripts/dev_drive.sh cli <args…>         run the `nox` CLI against the debug app
#   scripts/dev_drive.sh pid | home          print the PID / NOX_HOME of the debug app
#   scripts/dev_drive.sh stop                quit the debug app (only the PID started here), delete its NOX_HOME
#
# Every input command first brings the debug app's PID to the front and refuses to send anything
# if the frontmost process is not that PID, so keystrokes never land in another app. The inherited
# NOX_SOCKET / NOX_TOKEN / NOX_PANE_ID / NOX_TAB_ID (set when this runs inside a nox pane) are
# dropped, so nothing here talks to the nox that runs this script.
set -eu
cd "$(dirname "$0")/.."
STATE=target/dev-drive
mkdir -p "$STATE"

die() { echo "dev_drive: $*" >&2; exit 1; }

app_pid() {
  [ -f "$STATE/pid" ] || die "no debug app started (run: scripts/dev_drive.sh start)"
  pid=$(cat "$STATE/pid")
  kill -0 "$pid" 2>/dev/null || die "debug app (PID $pid) is not running"
  echo "$pid"
}

# Runs an AppleScript snippet against the debug app after checking it is frontmost. The snippet
# runs inside `tell application "System Events"` with `proc` bound to the app's process; extra
# arguments are available as `item N of argv` (N from 2).
guarded() {
  pid=$(app_pid)
  snippet=$1
  shift
  # System Events' `set frontmost` doesn't activate a bundle without an identifier; AppKit does.
  osascript -l JavaScript -e "ObjC.import('AppKit');
    \$.NSRunningApplication.runningApplicationWithProcessIdentifier($pid).activateWithOptions(3)" >/dev/null
  osascript - "$pid" "$@" <<EOF
on run argv
  set p to (item 1 of argv) as integer
  tell application "System Events"
    set proc to first process whose unix id is p
    delay 0.3
    set f to unix id of first process whose frontmost is true
    if f is not p then error "frontmost process is PID " & f & ", not the debug app (PID " & p & "); nothing sent"
    $snippet
  end tell
end run
EOF
}

mods() {
  out=""
  for m in "$@"; do
    case $m in
      cmd | command) d="command down" ;;
      shift) d="shift down" ;;
      opt | option | alt) d="option down" ;;
      ctrl | control) d="control down" ;;
      *) die "unknown modifier: $m (cmd, shift, opt, ctrl)" ;;
    esac
    out="${out:+$out, }$d"
  done
  [ -n "$out" ] && echo " using {$out}"
  return 0
}

cmd=${1:-}
[ $# -gt 0 ] && shift
case $cmd in
  start)
    if [ -f "$STATE/pid" ] && kill -0 "$(cat "$STATE/pid")" 2>/dev/null; then
      die "debug app already running (PID $(cat "$STATE/pid")); stop it first"
    fi
    home=$(mktemp -d /tmp/nox-dev.XXXXXX)
    cargo build -q -p nox --bin nox-app -p nox_cli
    env -u NOX_SOCKET -u NOX_TOKEN -u NOX_PANE_ID -u NOX_TAB_ID NOX_HOME="$home" \
      scripts/run.sh "$@" >"$STATE/app.log" 2>&1 &
    echo $! >"$STATE/pid"
    echo "$home" >"$STATE/home"
    sleep 2
    app_pid >/dev/null
    echo "debug app PID $(cat "$STATE/pid"), NOX_HOME $home, log $STATE/app.log"
    ;;
  type)
    [ $# -eq 1 ] || die "usage: type <text>"
    guarded 'keystroke (item 2 of argv)' "$1"
    ;;
  key)
    [ $# -ge 1 ] || die "usage: key <key> [cmd|shift|opt|ctrl…]"
    k=$1
    shift
    using=$(mods "$@")
    case $k in
      return | enter) code=36 ;; tab) code=48 ;; space) code=49 ;; delete | backspace) code=51 ;;
      escape | esc) code=53 ;; left) code=123 ;; right) code=124 ;; down) code=125 ;; up) code=126 ;;
      *) code= ;;
    esac
    if [ -n "$code" ]; then
      guarded "key code $code$using"
    else
      [ ${#k} -eq 1 ] || die "unknown key: $k"
      guarded "keystroke (item 2 of argv)$using" "$k"
    fi
    ;;
  click)
    [ $# -eq 2 ] || die "usage: click <x> <y>"
    guarded 'tell proc to click at {(item 2 of argv) as integer, (item 3 of argv) as integer}' "$1" "$2"
    ;;
  shot)
    [ $# -eq 1 ] || die "usage: shot <file.png>"
    pid=$(app_pid)
    # The largest on-screen window of the PID, captured by id (works even when it's covered).
    wid=$(osascript -l JavaScript -e "ObjC.import('CoreGraphics');
      var l = ObjC.deepUnwrap(ObjC.castRefToObject(\$.CGWindowListCopyWindowInfo(1, 0))) || [];
      var w = l.filter(function (i) { return i.kCGWindowOwnerPID === $pid && i.kCGWindowLayer === 0; })
        .sort(function (a, b) { return b.kCGWindowBounds.Width * b.kCGWindowBounds.Height
          - a.kCGWindowBounds.Width * a.kCGWindowBounds.Height; })[0];
      w ? String(w.kCGWindowNumber) : ''")
    [ -n "$wid" ] || die "the debug app (PID $pid) has no window on screen"
    screencapture -x -o -l "$wid" "$1"
    echo "$1"
    ;;
  cli)
    home=$(cat "$STATE/home" 2>/dev/null) || die "no debug app started"
    exec env -u NOX_SOCKET -u NOX_TOKEN -u NOX_PANE_ID -u NOX_TAB_ID NOX_HOME="$home" target/debug/nox "$@"
    ;;
  pid) app_pid ;;
  home) cat "$STATE/home" ;;
  stop)
    pid=$(app_pid)
    kill "$pid"
    rm -f "$STATE/pid"
    # The scratch NOX_HOME made by `start` (only that pattern, never anything else).
    home=$(cat "$STATE/home" 2>/dev/null || true)
    case $home in /tmp/nox-dev.??????) sleep 1 && rm -rf "$home" ;; esac
    echo "stopped PID $pid"
    ;;
  *)
    sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
    ;;
esac

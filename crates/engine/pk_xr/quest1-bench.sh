#!/usr/bin/env bash
# A bench for a pk_xr client on a Quest 1 running SteamOS (Quest1-SteamOS),
# with nobody in the headset: it starts the program there, gives it
# SteamVR's input focus, plays controllers that the system's driver
# simulates, and brings back what the program logged.
#
#   quest1-bench.sh put <folder>
#       Copies a folder that linux.sh made (with --quest1-steamos) to the
#       headset, as /home/steamos/<its name>.
#   quest1-bench.sh run <name> <bin> [--seconds <n>] [--press "<line>"]...
#                   [-- <the program's options>]
#       Starts /home/steamos/<name>/<bin>-quest1-steamos.sh with the
#       options, hides SteamVR's dashboard (a session has the controllers
#       only then), plays the presses, and after <n> seconds (30) stops
#       the program and prints its log and the frame times SteamVR counted
#       for it.
#   quest1-bench.sh apk <package> [--seconds <n>] [--press "<line>"]...
#                   [--tags "<tag>|<tag>"]
#       The same for an APK installed in Encore, that system's engine for
#       a Quest's own apps: what a native client's speed is compared with.
#       It prints the log lines with the app's tags (pk_xr unless said).
#   quest1-bench.sh worn on [<limit s>] | off
#       The panels and the cameras on as if the headset were worn, at the
#       lowest brightness, and the system's hand tracking off, until `off`
#       or the limit (1800 s), whichever is first; each restarts SteamVR.
#       Unworn, SteamVR shows 9 frames a second and a frame rate says
#       nothing (`run` and `apk` say which it was), and no controller has
#       a place. With hand tracking on, controllers that lie still are
#       given up for hands nobody shows, simulated ones too.
#   quest1-bench.sh get <file on the headset> <file here>
#
# A press is a line for the driver's simulated controllers:
#   <left|right> <control> [value] [hold s] [delay s]
#   <left|right> connected <s>        held still in front of the head
#   <left|right> moving <s> [speed]   swung there as a hand does
# with a control of trigger, grip, stick-x, stick-y, stick, a, b, x, y,
# system or thumbrest (and trigger-touch and the like). A controller the
# cameras track keeps its own place; one asleep or out of sight gets the
# simulated one, after `worn on`. `--press "right stick-y 1 2 5"` pushes the right stick
# forward for 2 s, 5 s after the dashboard went.
#
# The headset is reached with $PK_XR_QUEST1_SSH: a command that runs its
# arguments as a shell command there, as root (that system's PC app pairs
# a key for it). Unset, ~/.config/pk_xr/quest1/ssh.sh is that command.
set -euo pipefail
ssh_cmd=${PK_XR_QUEST1_SSH:-$HOME/.config/pk_xr/quest1/ssh.sh}
command -v "${ssh_cmd%% *}" >/dev/null || {
  echo "quest1-bench.sh: no way to the headset: set PK_XR_QUEST1_SSH to a command that runs its arguments there as root" >&2
  exit 1
}
usage() { sed -n '2,44p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
[ $# -ge 1 ] || usage
what=$1; shift

# What runs on the headset: the variables first, then the script below.
remote() {
  { for v in "$@"; do printf '%s=%q\n' "$v" "${!v}"; done; cat "$script"; } | $ssh_cmd bash -s
}
script=$(mktemp)
trap 'rm -f "$script"' EXIT
cat > "$script" <<'HEADSET'
set -u
steamos() { runuser -u steamos -- env HOME=/home/steamos XDG_RUNTIME_DIR=/run/user/1000 DISPLAY=:1 PATH=/usr/local/bin:/usr/bin:/bin "$@"; }
# A line of JavaScript in Steam's own interface (its debugging port).
steam_js() {
  python3 - "$1" <<'PY'
import base64, json, os, socket, struct, sys, urllib.request
port = 8080
tabs = json.load(urllib.request.urlopen("http://127.0.0.1:%d/json" % port, timeout=5))
tab = next(t for t in tabs if t.get("title") == "SharedJSContext")
path = tab["webSocketDebuggerUrl"].split(str(port), 1)[1]
s = socket.create_connection(("127.0.0.1", port), timeout=15)
key = base64.b64encode(os.urandom(16)).decode()
s.sendall(("GET %s HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
           "Sec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n\r\n" % (path, port, key)).encode())
buf = b""
while b"\r\n\r\n" not in buf:
    buf += s.recv(4096)
buf = buf.split(b"\r\n\r\n", 1)[1]
def send(o):
    d = json.dumps(o).encode(); m = os.urandom(4)
    h = bytes([0x81]) + (bytes([0x80 | len(d)]) if len(d) < 126 else bytes([0x80 | 126]) + struct.pack(">H", len(d)))
    s.sendall(h + m + bytes(b ^ m[i % 4] for i, b in enumerate(d)))
def need(n):
    global buf
    while len(buf) < n:
        buf += s.recv(65536)
    r, buf = buf[:n], buf[n:]
    return r
def recv():
    out = b""
    while True:
        b0, b1 = need(2)
        n = b1 & 127
        if n == 126: n = struct.unpack(">H", need(2))[0]
        elif n == 127: n = struct.unpack(">Q", need(8))[0]
        out += need(n)
        if b0 & 0x80: return json.loads(out)
send({"id": 1, "method": "Runtime.evaluate",
      "params": {"expression": sys.argv[1], "returnByValue": True, "awaitPromise": True}})
while True:
    r = recv()
    if r.get("id") == 1:
        print(r["result"].get("result", {}).get("value", r["result"])); break
PY
}
dashboard() { # hide | show: says what it is afterwards
  local call='HideDashboard()'; [ "$1" = show ] && call='ShowDashboard("")'
  local js="(async function(){var v=SteamClient.OpenVR.VROverlay; v.$call; await new Promise(function(r){setTimeout(r,2000)}); return (await v.IsDashboardVisible()) ? 'the dashboard is up: no input focus' : 'the dashboard is hidden'})()"
  local said
  for _ in 1 2 3 4 5 6 7 8 9 10; do # Steam may be starting still
    said=$(steam_js "$js" 2> /dev/null | tail -1)
    case "$said" in the\ dashboard*) echo "$said"; return ;; esac
    sleep 3
  done
  echo "Steam's interface did not answer: the dashboard is as it was"
}
worn() {
  if [ -e /tmp/quest1-unworn ]; then
    echo "== not worn: SteamVR shows 9 frames a second, the frame rates below say nothing (see: worn on)"
  else
    echo "== worn, or the panels held on"
  fi
}
press() {
  [ -n "$PRESSES" ] || return 0
  steamos sh -c 'printf "%s\n" "$1" > /tmp/quest1-ctrl-press' sh "$PRESSES"
  echo "== simulated: $(printf '%s' "$PRESSES" | tr '\n' ';')"
}
counted() { # what SteamVR's compositor counted for the application that just ended
  sleep 1
  grep -E "Total\.\.\.|ApplicationTime" /tmp/steamvr/logs/vrcompositor.txt 2>/dev/null | tail -2 |
    sed -e 's/^.*\] - //' -e 's/\.\.\.*/: /' -e 's/  */ /g' | tr '\n' ';' | cut -c1-260
}
M=/run/systemd/system/monado.service.d
V=/home/steamos/.local/share/Steam/config/steamvr.vrsettings
# The system's hand tracking (driver_quest1/handTracking in SteamVR's
# settings, which SteamVR reads when it starts): `hands off` keeps what it
# was in /run/pk-xr-bench.hands, `hands back` puts that back.
hands() {
  python3 - "$1" "$V" /run/pk-xr-bench.hands <<'PY'
import json, os, sys
what, path, kept = sys.argv[1:]
d = json.load(open(path))
sec = d.setdefault("driver_quest1", {})
if what == "off":
    if not os.path.exists(kept):
        open(kept, "w").write(json.dumps(sec.get("handTracking")))
    sec["handTracking"] = False
elif os.path.exists(kept):
    was = json.load(open(kept))
    if was is None:
        sec.pop("handTracking", None)
    else:
        sec["handTracking"] = was
    os.unlink(kept)
else:
    sys.exit(0)
tmp = path + ".pk-xr-bench"
json.dump(d, open(tmp, "w"), indent=3)
os.replace(tmp, path)
PY
  chown steamos:steamos "$V"
}
undo_worn() {
  [ -e $M/zz-pk-xr-bench.conf ] || return 0
  local b; b=$(cat /run/pk-xr-bench.brightness 2>/dev/null || echo 100)
  rm -f $M/zz-pk-xr-bench.conf; rmdir $M 2>/dev/null
  systemctl daemon-reload
  quest1-frame stop; sleep 4; hands back
  systemctl restart monado; sleep 3; quest1-frame start; sleep 3
  steamos sh -c "echo $b > /tmp/quest1-brightness"
}
case "$WHAT" in
run)
  dir=/home/steamos/$NAME
  [ -x "$dir/$BIN-quest1-steamos.sh" ] || { echo "no $dir/$BIN-quest1-steamos.sh: put the folder first" >&2; exit 1; }
  pkill -TERM -x "$BIN" 2>/dev/null && sleep 2
  worn
  # shellcheck disable=SC2086
  (eval "setsid $dir/$BIN-quest1-steamos.sh $OPTIONS" > /dev/null 2>&1 < /dev/null &)
  sleep 12
  pgrep -x "$BIN" > /dev/null || { echo "== $BIN did not stay up:"; grep -vE "quest1_compat|PILOT" "$dir/$BIN.log" | tail -20; exit 1; }
  echo "== $(dashboard hide)"
  press
  sleep "$SECONDS_"
  pkill -TERM -x "$BIN" 2>/dev/null; sleep 2
  echo "== $BIN said:"
  grep -vE "quest1_compat|PILOT" "$dir/$BIN.log" | cut -c1-400
  echo "== SteamVR counted: $(counted)"
  echo "== $(dashboard show)";;
apk)
  worn
  log=/home/steamos/.local/share/encore/data/logs/$NAME.log
  # Encore's player wants its input open for as long as it plays.
  (cd /home/steamos && sleep $((SECONDS_ + 60)) | steamos timeout -s TERM $((SECONDS_ + 14)) /usr/local/lib/encore/encore-run play "$NAME" > /dev/null 2>&1 &)
  sleep 12
  echo "== $(dashboard hide)"
  press
  sleep "$SECONDS_"; sleep 5
  echo "== $NAME said:"
  # Encore begins the log anew at each run; the app's lines carry its tags.
  grep -E "\[($TAGS)\]" "$log" | cut -c1-400 | head -200
  echo "== SteamVR counted: $(counted)"
  echo "== (SteamVR restarts after an APK: wait a minute before the next run)";;
worn-on)
  [ -e $M/zz-pk-xr-bench.conf ] && { echo "already on"; exit 0; }
  cat /tmp/quest1-brightness > /run/pk-xr-bench.brightness 2>/dev/null
  mkdir -p $M
  printf '[Service]\nEnvironment=QUEST1_IGNORE_PROX=1\n' > $M/zz-pk-xr-bench.conf
  systemctl daemon-reload
  (while [ -e $M/zz-pk-xr-bench.conf ]; do steamos sh -c "echo 2 > /tmp/quest1-brightness"; sleep 2; done) > /dev/null 2>&1 < /dev/null &
  (sleep "$SECONDS_"; undo_worn) > /dev/null 2>&1 < /dev/null &
  echo $! > /run/pk-xr-bench.limit
  quest1-frame stop; sleep 4; hands off
  systemctl restart monado; sleep 3; quest1-frame start; sleep 45
  worn; echo "hand tracking off; until: off, or $SECONDS_ s from now";;
worn-off)
  kill "$(cat /run/pk-xr-bench.limit 2>/dev/null)" 2>/dev/null
  undo_worn; sleep 20; worn;;
esac
HEADSET

seconds=30 presses= options= tags=pk_xr
parse() { # [--seconds n] [--press line]... [--tags a|b] [-- options]
  while [ $# -gt 0 ]; do
    case "$1" in
      --seconds) seconds=$2; shift 2 ;;
      --tags) tags=$2; shift 2 ;;
      --press) presses+=${presses:+$'\n'}$2; shift 2 ;;
      --) shift; options=$(printf '%q ' "$@"); return ;;
      *) usage ;;
    esac
  done
}
case "$what" in
  put)
    [ $# -eq 1 ] && [ -d "$1" ] || usage
    name=$(basename "$(realpath "$1")")
    tar c -C "$(dirname "$(realpath "$1")")" "$name" |
      $ssh_cmd "tar x -C /home/steamos && chown -R steamos:steamos /home/steamos/$name && echo 'on the headset: /home/steamos/$name'" ;;
  run)
    [ $# -ge 2 ] || usage
    WHAT=run NAME=$1 BIN=$2; shift 2; parse "$@"
    SECONDS_=$seconds PRESSES=$presses OPTIONS=$options
    remote WHAT NAME BIN SECONDS_ PRESSES OPTIONS ;;
  apk)
    [ $# -ge 1 ] || usage
    WHAT=apk NAME=$1; shift; parse "$@"
    SECONDS_=$seconds PRESSES=$presses TAGS=$tags
    remote WHAT NAME SECONDS_ PRESSES TAGS ;;
  worn)
    case "${1:-}" in
      on) WHAT=worn-on SECONDS_=${2:-1800}; remote WHAT SECONDS_ ;;
      off) WHAT=worn-off; remote WHAT ;;
      *) usage ;;
    esac ;;
  get)
    [ $# -eq 2 ] || usage
    $ssh_cmd "cat $(printf '%q' "$1")" > "$2" ;;
  *) usage ;;
esac

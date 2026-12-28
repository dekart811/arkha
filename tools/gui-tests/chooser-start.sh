#!/bin/bash
# chooser-start.sh x11|wayland: a program asks for a file dialog while the
# desktop portal isn't running, and no session manager is (xmonad, for one).
# D-Bus starts the portal, which starts Arkha's file chooser and waits for it;
# GTK, starting in there, asks the portal something and waits too: they waited
# for each other for 25 s, and the portal then went without file dialogs.
GT_A11Y=1
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T"; echo b > "$T/b.txt"
D=$XDG_DATA_HOME; mkdir -p "$D/xdg-desktop-portal/portals" "$D/dbus-1/services" "$XDG_CONFIG_HOME/xdg-desktop-portal"
cp "$GT_ROOT/packaging/portal/arkha.portal" "$D/xdg-desktop-portal/portals/"
sed "s|/usr/bin/arkha|$ARKHA|" "$GT_ROOT/packaging/portal/org.freedesktop.impl.portal.desktop.arkha.service" > "$D/dbus-1/services/org.freedesktop.impl.portal.desktop.arkha.service"
# (As the system's, but without systemd and with a log.)
printf '#!/bin/sh\nexec /usr/lib/xdg-desktop-portal -v >> "%s" 2>&1\n' "$OUT/portal.log" > "$OUT/portal"; chmod +x "$OUT/portal"
printf '[D-BUS Service]\nName=org.freedesktop.portal.Desktop\nExec=%s\n' "$OUT/portal" > "$D/dbus-1/services/org.freedesktop.portal.Desktop.service"
printf '[preferred]\norg.freedesktop.impl.portal.FileChooser=arkha;\n' > "$XDG_CONFIG_HOME/xdg-desktop-portal/portals.conf"
bus() { gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method "org.freedesktop.DBus.$1" "${@:2}" 2>/dev/null; }
owner() { bus GetConnectionUnixProcessID "$1" | sed -n 's/.*uint32 \([0-9]*\).*/\1/p'; }
gt_display
bus ReloadConfig >/dev/null
bus UpdateActivationEnvironment "{'DISPLAY': '$DISPLAY', 'WAYLAND_DISPLAY': '$WAYLAND_DISPLAY', 'GDK_BACKEND': '$GDK_BACKEND', 'NO_AT_BRIDGE': '0', 'GTK_A11Y': '', 'XDG_CURRENT_DESKTOP': 'XMONAD'}" >/dev/null
# (Something may have started one already.)
old=$(owner org.freedesktop.portal.Desktop); [ -n "$old" ] && kill "$old"
old=$(owner org.freedesktop.impl.portal.desktop.arkha); [ -n "$old" ] && kill "$old"; sleep 0.5
gt_check "neither is running" "$(owner org.freedesktop.portal.Desktop)$(owner org.freedesktop.impl.portal.desktop.arkha)" ""

for n in 1 2; do
  t0=$(date +%s%N)
  python3 "$GT_DIR/chooser-call.py" --portal "$OUT/start$n.answer" OpenFile "Started $n" "folder=$T" "filters=T:*.txt" 2>> "$OUT/calls.log" &
  pid=
  for _ in $(seq 80); do pid=$(owner org.freedesktop.impl.portal.desktop.arkha); [ -n "$pid" ] && [ "$(GT_A11Y_PID=$pid gt_a11y windows 2>/dev/null)" = "Started $n" ] && break; sleep 0.1; done
  ms=$(( ($(date +%s%N)-t0)/1000000 )); gt_note "there after $ms ms"
  gt_ok "$n: the dialog is there within 6 s" [ -n "$pid" -a $ms -lt 6000 ]
  gt_shot start$n
  ARKHA_PID=$pid gt_focus; gt_key Down Return; gt_check "$n: and hands the file on" "$(gt_answer start$n)" "0 T/b.txt [T]"
  # The second time only the portal is started anew, with Arkha's still there.
  [ $n = 1 ] && { kill "$(owner org.freedesktop.portal.Desktop)"; sleep 0.5; }
done
# Another chooser process: the one there keeps the name, the other ends.
timeout 5 "$ARKHA" --file-chooser >> "$OUT/arkha.log" 2>&1
gt_check "a second chooser process ends at once" "$? $(owner org.freedesktop.impl.portal.desktop.arkha)" "0 $pid"

# Asked directly, as Arkha does for its own dialogs, with neither running: its
# GTK starts the portal, which asks for the name it has by then.
stop() { local p; for n in org.freedesktop.portal.Desktop org.freedesktop.impl.portal.desktop.arkha; do p=$(owner $n); [ -n "$p" ] && kill "$p"; done; sleep 0.5; }
stop; t0=$(date +%s%N)
python3 "$GT_DIR/chooser-call.py" "$OUT/direct.answer" OpenFile "Direct" "folder=$T" "handle=/test/direct" 2>> "$OUT/calls.log" &
for _ in $(seq 80); do pid=$(owner org.freedesktop.impl.portal.desktop.arkha); [ -n "$pid" ] && [ "$(GT_A11Y_PID=$pid gt_a11y windows 2>/dev/null)" = Direct ] && break; sleep 0.1; done
ms=$(( ($(date +%s%N)-t0)/1000000 )); gt_note "there after $ms ms"
gt_ok "asked directly: there within 6 s" [ -n "$pid" -a $ms -lt 6000 ]
ARKHA_PID=$pid gt_focus; gt_key Escape; gt_check "and cancelled" "$(gt_answer direct)" 1

# Taken back at once, while it's still starting: it doesn't open after all.
stop
python3 "$GT_DIR/chooser-call.py" "$OUT/early.answer" OpenFile "Early" "folder=$T" "handle=/test/early" 2>> "$OUT/calls.log" &
closed=
for _ in $(seq 300); do
  [ -n "$(owner org.freedesktop.impl.portal.desktop.arkha)" ] &&
    gdbus call --session --dest org.freedesktop.impl.portal.desktop.arkha --object-path /test/early --method org.freedesktop.impl.portal.Request.Close >/dev/null 2>&1 && { closed=yes; break; }
  sleep 0.01
done
gt_check "taken back at once" "$closed $(gt_answer early)" "yes 1"
sleep 1; gt_check "no dialog is left" "$(GT_A11Y_PID=$(owner org.freedesktop.impl.portal.desktop.arkha) gt_a11y windows)" ""

# Arkha itself starting then: the portal, the chooser and it don't wait for
# each other either.
stop; t0=$(date +%s%N); gt_arkha "$T"; ms=$(( ($(date +%s%N)-t0)/1000000 )); gt_note "Arkha there after $ms ms"
gt_ok "Arkha starts within 6 s" [ $ms -lt 6000 ]
gt_quit; pid=$(owner org.freedesktop.impl.portal.desktop.arkha)
gt_check "nothing timed out" "$(grep -c 'Timeout\|Failed to create file chooser' "$OUT/portal.log")" 0
p=$(owner org.freedesktop.portal.Desktop); [ -n "$p" ] && kill "$p"; [ -n "$pid" ] && kill "$pid"
gt_end

#!/bin/bash
# chooser-portal.sh x11|wayland: the switch in Preferences that makes Arkha's
# file chooser the one of other programs, and the desktop portal itself
# (xdg-desktop-portal) then asking it. Off again, everything is as before.
GT_A11Y=1
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T"; echo b > "$T/b.txt"
# Installed as install.sh does.
D=$XDG_DATA_HOME; mkdir -p "$D/xdg-desktop-portal/portals" "$D/dbus-1/services"
cp "$GT_ROOT/packaging/portal/arkha.portal" "$D/xdg-desktop-portal/portals/"
sed "s|/usr/bin/arkha|$ARKHA|" "$GT_ROOT/packaging/portal/org.freedesktop.impl.portal.desktop.arkha.service" > "$D/dbus-1/services/org.freedesktop.impl.portal.desktop.arkha.service"
export XDG_CURRENT_DESKTOP=X-Test
printf '[preferred]\ndefault=xapp;gtk;\norg.freedesktop.impl.portal.Secret=none;\n' > "$D/xdg-desktop-portal/x-test-portals.conf"
C=$XDG_CONFIG_HOME/xdg-desktop-portal/x-test-portals.conf
owner() { gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
  --method org.freedesktop.DBus.GetConnectionUnixProcessID "$1" 2>/dev/null | sed -n 's/.*uint32 \([0-9]*\).*/\1/p'; }
gt_display
gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.ReloadConfig >/dev/null
gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.UpdateActivationEnvironment \
  "{'DISPLAY': '$DISPLAY', 'WAYLAND_DISPLAY': '$WAYLAND_DISPLAY', 'GDK_BACKEND': '$GDK_BACKEND', 'NO_AT_BRIDGE': '0', 'GTK_A11Y': ''}" >/dev/null
gt_arkha "$T"
gt_prefs 1; gt_prefs_scroll; gt_shot prefs
gt_check "off by itself" "$(ls "$C" 2>/dev/null)" ""
gt_a11y press "File dialogs of other programs are Arkha's"; sleep 0.8; gt_shot prefs-on
gt_check "on: before the one there was" "$(grep FileChooser "$C")" "org.freedesktop.impl.portal.FileChooser=arkha;xapp;gtk;"
gt_check "the rest is kept" "$(grep -c 'default=xapp;gtk;\|Secret=none;' "$C")" 2

# The switch has systemd restart the portal; there's none here. (One with the
# settings from before is running already: GTK starts it.)
/usr/lib/xdg-desktop-portal -v --replace > "$OUT/portal.log" 2>&1 & portal=$!
for _ in $(seq 100); do [ "$(owner org.freedesktop.portal.Desktop)" = $portal ] && break; sleep 0.1; done
gt_check "the portal restarted" "$(owner org.freedesktop.portal.Desktop)" $portal
python3 "$GT_DIR/chooser-call.py" --portal "$OUT/portal.answer" OpenFile "Through the portal" "folder=$T" "filters=T:*.txt" &
sleep 2; gt_shot portal
pid=$(owner org.freedesktop.impl.portal.desktop.arkha)
gt_check "the portal opens Arkha's" "$(GT_A11Y_PID=$pid gt_a11y windows)" "Through the portal"
gt_key Down Return; gt_check "and hands the file on" "$(gt_answer portal)" "0 T/b.txt [T]"
kill $portal "$pid"

GT_A11Y_PID=$ARKHA_PID gt_a11y press "File dialogs of other programs are Arkha's"; sleep 0.8; gt_shot prefs-off
gt_check "off again: as before" "$(ls "$C" 2>/dev/null)" ""
gt_end

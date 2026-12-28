#!/bin/bash
# chooser-own.sh x11|wayland: Arkha's own dialogs (Copy To, the search's
# folder) use its file chooser, in a process of its own beside Arkha: it
# starts without being installed, belongs to Arkha's window, closes with it,
# and takes over nothing of Arkha's.
GT_A11Y=1
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T/from" "$T/to"; echo a > "$T/from/a.txt"
gt_display
gt_arkha "$T/from"
owner() { gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
  --method org.freedesktop.DBus.GetConnectionUnixProcessID "$1" 2>/dev/null | sed -n 's/.*uint32 \([0-9]*\).*/\1/p'; }
fm1=$(owner org.freedesktop.FileManager1)
act() { gdbus call --session --dest $APP_ID --object-path "$APP_PATH/window/1" --method org.gtk.Actions.Activate "$1" [] {} >/dev/null; sleep 2; }

gt_act select-all; act copy-to; gt_shot copy-to
pid=$(owner org.freedesktop.impl.portal.desktop.arkha)
gt_ok "the chooser is a process of its own" [ -n "$pid" -a "$pid" != "$ARKHA_PID" ]
gt_check "it's called Copy To" "$(GT_A11Y_PID=$pid gt_a11y windows)" "Copy To"
gt_check "it can check the copies" "$(GT_A11Y_PID=$pid gt_a11y press-in '*' 'Check the copies' && echo yes)" yes
gt_check "FileManager1 is still Arkha's" "$(owner org.freedesktop.FileManager1)" "$fm1"
if [ "$BACKEND" = x11 ]; then
  w=$(xdotool search --onlyvisible --name '^Copy To$' | tail -1); main=$(xdotool search --onlyvisible --name '^from$' | tail -1)
  gt_check "in front of Arkha's window" "$(xprop -id "$w" WM_TRANSIENT_FOR | sed 's/.*# //')" "$(printf '0x%x' "$main")"
  gt_check "centred over it (1200x800)" "$(xdotool getwindowgeometry --shell "$w" | sed -n 's/^[XY]=//p' | tr '\n' ' ')" "150 100 "
  gt_check "not in the taskbar" "$(xprop -id "$w" _NET_WM_STATE | grep -c SKIP_TASKBAR)" 1
fi
act copy-to; gt_check "one at a time" "$(GT_A11Y_PID=$pid gt_a11y windows | wc -l)" 1
gt_key ctrl+l; gt_key ctrl+a; gt_type "$T/to"; gt_key Return; sleep 0.8
GT_A11Y_PID=$pid gt_a11y press-in '*' Copy >/dev/null; sleep 1.5; gt_shot copied
gt_check "copied there" "$(cat "$T/to/a.txt" 2>/dev/null)" a
gt_check "the chooser is closed" "$(GT_A11Y_PID=$pid gt_a11y windows)" ""

gt_act select-all; act copy-to; gt_check "opened again" "$(GT_A11Y_PID=$pid gt_a11y windows)" "Copy To"
gt_quit; sleep 1; gt_check "closes with Arkha" "$(GT_A11Y_PID=$pid gt_a11y windows)" ""
gt_ok "without crashing" kill -0 "$pid"
kill "$pid"
gt_end

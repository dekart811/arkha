#!/bin/bash
# chooser-back.sh x11|wayland: a program takes its file chooser back (or
# ends) while a menu or a dialog of the chooser is open: GTK ignores a
# window being closed then, but it has to go, without a warning, and what
# was open in it too.
GT_A11Y=1
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T/dir"; echo a > "$T/a.txt"; echo b > "$T/b.txt"
back() {
  gdbus call --session --dest org.freedesktop.impl.portal.desktop.arkha --object-path "/test/$1" --method org.freedesktop.impl.portal.Request.Close >/dev/null
  gt_check "$2" "$(gt_answer "$1") windows: $(gt_a11y windows) $(gt_a11y dialogs)" "1 windows:  "
}
more() { read -r x y <<< "$(gt_a11y where More)"; gt_click "$x" "$y"; sleep 0.6; }
gt_display
gt_chooser

gt_ask menu OpenFile "" "folder=$T"; gt_click 500 400 3; sleep 0.6; gt_shot menu; back menu "its context menu open"
gt_ask more OpenFile "" "folder=$T"; more; gt_shot more; back more "its other menu open"
gt_ask columns OpenFile "" "folder=$T"; more; gt_key c; sleep 1; gt_shot columns
gt_check "a dialog opens" "$(gt_a11y dialogs)" "Visible Columns"; back columns "a dialog open"
gt_ask server OpenFile "" "folder=$T"; more; gt_key s; sleep 1; gt_shot server
gt_ok "another one" test -n "$(gt_a11y dialogs)"; back server "another one open"
gt_ask replace SaveFile "" "folder=$T" "name=a.txt"; gt_key Return; sleep 0.5; gt_shot replace; back replace "the question about replacing open"
gt_ask left SaveFile "" "folder=$T"; more; pkill -f "$OUT/left.answer"; sleep 1
gt_check "the program gone, a menu open" "$(gt_a11y windows)" ""
# A tooltip showing (GDK warned on Wayland).
hover() { read -r x y <<< "$(gt_a11y where More)"; xdotool mousemove $((x - 3)) "$y"; sleep 0.3; xdotool mousemove "$x" "$y"; sleep 1.2; }
gt_ask tip OpenFile "" "folder=$T"; hover; gt_shot tooltip; back tip "a tooltip showing"
gt_ask tip2 OpenFile "" "folder=$T"; hover; gt_a11y press-in '*' Cancel; gt_check "cancelled with a tooltip showing" "$(gt_answer tip2)" 1
# Two of them: only the one goes.
gt_ask one OpenFile "One" "folder=$T"; gt_ask two OpenFile "Two" "folder=$T"; more
gdbus call --session --dest org.freedesktop.impl.portal.desktop.arkha --object-path /test/two --method org.freedesktop.impl.portal.Request.Close >/dev/null; sleep 0.8
gt_check "only the one taken back" "$(gt_a11y windows) $(gt_answer one)" "One open"
gt_ok "it still runs" kill -0 "$ARKHA_PID"
gt_end

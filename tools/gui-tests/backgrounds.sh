#!/bin/bash
# backgrounds.sh x11|wayland: Backgrounds and Emblems opens (a screenshot of
# each tab) and closes with Escape; a pattern and an emblem added from
# pictures picked in Arkha's file dialog.
GT_A11Y=1
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/bg; mkdir -p "$T/docs"; for n in alpha beta; do echo $n > "$T/$n.txt"; done
magick -size 48x48 xc:orange "$T/tile é.png"
# The file dialog's process, once it's there.
picker() { sleep 2; chooser=$(pgrep -f -- "^$ARKHA --file-chooser" | while read -r p; do grep -qz "^HOME=$HOME$" "/proc/$p/environ" && echo "$p"; done); }
pick() { gt_key ctrl+l; gt_key ctrl+a; gt_type "$T/"; gt_key Return; sleep 0.8; gt_key End; gt_shot "$1"; GT_A11Y_PID=$chooser gt_a11y press-in '*' "$2"; sleep 1; }
gt_display
gt_arkha "$T"
gt_act backgrounds
gt_check "it opens" "$(gt_a11y dialogs)" "Backgrounds and Emblems"
gt_shot patterns
gt_ok "Add a pattern" gt_a11y press "Add a New Pattern…"; picker
gt_check "only pictures are offered" "$(GT_A11Y_PID=$chooser gt_a11y windows)" "Add a New Pattern"
pick pattern-pick Add
gt_check "the pattern is added" "$(find "$HOME" -path '*atterns*' -name 'tile*' | wc -l)" 1
gt_key ctrl+Page_Down; gt_shot colours
gt_key ctrl+Page_Down; gt_shot emblems
gt_a11y press "Add a New Emblem…" & sleep 1; gt_type "my mark"; gt_key Return; sleep 0.5; gt_shot emblem-none
gt_check "no emblem without a picture: a message in front" "$(gt_a11y dialogs | wc -l)" 3
gt_key Escape; sleep 0.3; gt_a11y press "(None)"; picker; pick emblem-pick Choose; gt_shot emblem-new
gt_a11y press Add; sleep 0.8
gt_check "the emblem is added" "$(find "$HOME" -name 'emblem-my-mark.png' | wc -l)" 1
gt_key Escape
gt_check "Escape closes it" "$(gt_a11y dialogs)" ""
gt_end

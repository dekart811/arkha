#!/bin/bash
# ops-popover-end.sh x11|wayland: the operations button clicked just as a copy
# ends. The button goes while its popover is still opening: the window must
# still take clicks afterwards (the popover was hidden but kept the input, and
# nothing could be clicked any more).
GT_A11Y=1
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; N=250; mkdir -p "$T/src" "$T/very-big"; echo b > "$T/zz.txt"
for i in $(seq 1 $N); do head -c 6000 /dev/zero > "$T/src/f$i"; done
for i in $(seq 1 3000); do head -c 6000 /dev/zero > "$T/very-big/f$i"; done
gt_display
gt_arkha "$T"
now() { echo $(( $(date +%s%N)/1000000 )); }
status() { gt_a11y window-labels | grep "selected\|items" | head -1; }
# Checked copies (they take a while), each beside the others. Clicked when
# only so many files are left, to be at different moments before the end.
gt_click 276 140; gt_key ctrl+c
near=0 stuck=0 n=0
for left in 6 10 14 18 22 26 30 36; do
  dest="$T/src (copy$([ $n -gt 0 ] && echo " $((n+1))"))"; n=$((n+1))
  gt_act paste-check & act=$!
  while [ "$(find "$dest" -type f 2>/dev/null | wc -l)" -lt $((N-left)) ]; do sleep 0.005; done
  clicked=$(now); xdotool mousemove 815 88 click 1
  while [ "$(find "$dest" -type f | wc -l)" -lt $N ]; do sleep 0.005; done
  before=$(( $(now)-clicked )); wait $act; sleep 0.8; gt_quiet
  [ $before -ge 20 ] && [ $before -le 200 ] && near=$((near+1))
  gt_click 700 700; gt_click 276 140
  case "$(status)" in "“src” selected"*) s=ok ;; *) s=stuck; stuck=1; gt_shot stuck ;; esac
  gt_note "clicked $before ms before the end: $s"
  [ $stuck = 1 ] && break
done
gt_check "never stuck" "$stuck" 0
gt_ok "clicked close to the end at least three times" [ "$near" -ge 3 ]
gt_check "no dialogs" "$(gt_a11y dialogs)" ""

# The button still opens its popover at the first click.
gt_key End; gt_key Left; gt_key ctrl+c
# (Not waited for: it could be over by then.)
gt_act paste-check & act=$!; sleep 1
xdotool mousemove 815 88 click 1; sleep 0.5; gt_shot again
gt_check "it opens again" "$(gt_a11y window-labels | grep -c '^Copying “very-big”')" 1
gt_a11y press-in "*" Cancel >/dev/null; wait $act; sleep 1; gt_click 700 700; gt_click 276 140
gt_check "clicks work after cancelling there" "$(status | cut -c1-14)" "“src” selected"
gt_end

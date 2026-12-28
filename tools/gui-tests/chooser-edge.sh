#!/bin/bash
# chooser-edge.sh x11|wayland: more of the file chooser: Recent, searching,
# two open at once, names that try to lead elsewhere, a folder deleted while
# it's open, what it keeps for the next time, and that its process ends by
# itself.
GT_A11Y=1
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T/deep/er" "$T/gone" "$T/x1" "$T/x2"; echo a > "$T/a.txt"; echo n > "$T/deep/er/needle.txt"; magick -size 60x40 xc:green "$T/pic.png"
mkdir -p "$XDG_DATA_HOME"
cat > "$XDG_DATA_HOME/recently-used.xbel" <<X
<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks" xmlns:mime="http://www.freedesktop.org/standards/shared-mime-info">
$(for f in a.txt deep/er/needle.txt pic.png not-there.txt; do echo "<bookmark href=\"file://$T/$f\" added=\"2026-12-01T10:00:00Z\" modified=\"2026-12-01T10:00:00Z\" visited=\"2026-12-01T10:00:00Z\"><info><metadata owner=\"http://freedesktop.org\"><mime:mime-type type=\"text/plain\"/><bookmark:applications><bookmark:application name=\"x\" exec=\"x\" modified=\"2026-12-01T10:00:00Z\" count=\"1\"/></bookmark:applications></metadata></info></bookmark>"; done)
</xbel>
X
gt_display
gt_chooser

gt_ask recent OpenFile "" "folder=$T" "filters=Text:*.txt;All:*"; gt_click 65 87; sleep 0.8; gt_shot recent
gt_check "Recent: the filter's files that are still there" "$(gt_a11y cells | grep -cx 'a.txt\|needle.txt')/$(gt_a11y cells | grep -c 'pic\|not-there')" "2/0"
read -r x y <<< "$(gt_a11y where-cell needle.txt)"; gt_click "$x" "$y"; gt_a11y press-in '*' Choose >/dev/null
gt_check "one chosen there" "$(gt_answer recent)" "0 T/deep/er/needle.txt [Text]"
gt_ask rdir OpenFile "" directory=1 "folder=$T"; gt_click 65 87; sleep 0.8
gt_check "Recent is no folder" "$(gt_a11y window-buttons | grep '^Choose')" "Choose|off"; gt_key Escape
gt_check "Escape there cancels" "$(gt_answer rdir)" 1

gt_ask search OpenFile "" "folder=$T"; gt_key ctrl+f; gt_type needle; gt_key Return; sleep 1.2; gt_shot search
read -r x y <<< "$(gt_a11y where-cell needle.txt)"; gt_click "$x" "$y"; gt_a11y press-in '*' Choose >/dev/null
gt_check "found by searching" "$(gt_answer search)" "0 T/deep/er/needle.txt"

gt_ask one OpenFile "One" "file=$T/a.txt"; gt_ask two OpenFile "Two" "file=$T/pic.png"
gt_check "two at once" "$(gt_a11y windows | sort | tr '\n' ' ')" "One Two "
gt_a11y press-in Two Choose >/dev/null; gt_check "the second answers" "$(gt_answer two)" "0 T/pic.png"
gt_check "the first stays" "$(gt_answer one)" open
gt_a11y press-in One Choose >/dev/null; gt_check "and answers its own" "$(gt_answer one)" "0 T/a.txt"

gt_ask folders OpenFile "" directory=1 multiple=1 "folder=$T"; gt_key End shift+Home; gt_shot folders; gt_a11y press-in '*' Choose >/dev/null
gt_check "several folders, no files" "$(gt_answer folders)" "0 T/deep T/gone T/x1 T/x2"
gt_ask lead SaveFile "$(printf 'A very long title %.0s' 1 2 3 4 5 6 7 8 9)" "folder=$T" "name=../../etc/passwd" "accept=_Save a very long label for a button here" "filters=$(printf 'A filter with quite a long name indeed *.a *.b *.c:*.a;%.0s' 1 2)All:*"; gt_shot long
gt_key Return; gt_check "a name can't lead elsewhere" "$(gt_answer lead | cut -d' ' -f1,2)" "0 T/passwd"
gt_ask relative OpenFile "" "folder=not/absolute"; gt_check "a relative folder: home" "$(gt_a11y window-labels | grep -c '^File System$')/$(gt_a11y cells | grep -cx T)" "1/1"; gt_key Escape

# Up, Back or a typed path to the folder above: that one is chosen, not the
# one come from (it was selected, and Copy To copied into it).
gt_ask up OpenFile "" directory=1 "folder=$T/deep/er"; gt_key alt+Up
gt_check "up: the open folder" "$(gt_a11y window-labels | grep '^Folder:')" "Folder: deep"
gt_key alt+Up; gt_a11y press-in '*' Choose >/dev/null; gt_check "up twice, chosen" "$(gt_answer up)" "0 T"
gt_ask back OpenFile "" directory=1 "folder=$T"; gt_go "$T/deep"; gt_key alt+Left
gt_check "back: the open folder" "$(gt_a11y window-labels | grep '^Folder:')" "Folder: T"; gt_key Escape; gt_answer back >/dev/null
gt_ask typed OpenFile "" directory=1 "folder=$T/deep"; gt_go "$T"; gt_a11y press-in '*' Choose >/dev/null
gt_check "typed: the open folder" "$(gt_answer typed)" "0 T"
gt_ask upfile OpenFile "" "folder=$T/deep"; gt_key alt+Up Return; sleep 0.8
gt_check "where files are chosen, it's still selected: Enter opens it" "$(gt_a11y cells | head -1)" "er"; gt_key Escape; gt_answer upfile >/dev/null

gt_ask gone OpenFile "" directory=1 "folder=$T/gone"; rmdir "$T/gone"; sleep 1.5; gt_quiet; gt_shot gone
gt_ok "a folder deleted meanwhile" kill -0 "$ARKHA_PID"
gt_key Escape Escape; gt_check "cancelled" "$(gt_answer gone)" 1

gt_ask icons OpenFile "" "folder=$T"; gt_a11y press-in '*' 'Icon' >/dev/null; sleep 0.5; gt_key Escape; gt_answer icons >/dev/null
gt_check "the view is kept, apart from Arkha's" "$(grep -c '^default_view=icon' "$XDG_CONFIG_HOME/arkha/chooser.conf")/$(grep -c default_view "$XDG_CONFIG_HOME/arkha/arkha.conf")" "1/0"
gt_ask greyed OpenFile "" directory=1 "folder=$T"; gt_shot greyed; gt_key ctrl+a; gt_key End
gt_check "files not selectable among icons" "$(gt_a11y window-labels | grep '^Folder:')" "Folder: T"
gt_key Home; gt_check "folders are" "$(gt_a11y window-labels | grep '^Folder:')" "Folder: deep"; gt_key Escape
gt_check "done" "$(gt_answer greyed)" 1

for _ in $(seq 40); do kill -0 "$ARKHA_PID" 2>/dev/null || break; sleep 1; done
gt_check "with nothing to do, it ends by itself" "$(kill -0 "$ARKHA_PID" 2>/dev/null && echo running)" ""
gt_end

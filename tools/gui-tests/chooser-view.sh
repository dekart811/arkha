#!/bin/bash
# chooser-view.sh x11|wayland: how the file chooser shows a folder: each
# folder's own sorting, kept apart from Arkha's, with its arrow in the next
# window too; and its info panel, by the button and by the key set for it in
# Arkha.
GT_A11Y=1 GT_CONF=$'default_view=list\ninfo_panel=true'
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T/one" "$T/two"
for d in one two; do
  for f in a b c; do echo $f > "$T/$d/$f.txt"; done
  touch -d 2020-01-01 "$T/$d/a.txt"; touch -d 2025-01-01 "$T/$d/b.txt"; touch -d 2022-01-01 "$T/$d/c.txt"
done
magick -size 400x300 xc:'#00c000' "$T/two/green.png"; touch -d 2019-01-01 "$T/two/green.png"
C=$XDG_CONFIG_HOME/arkha
printf '[file://%s/two]\nsort_by=size\nsort_desc=true\n' "$T" > "$C/folders.conf"
cp "$C/folders.conf" "$OUT/folders.before"
mkdir -p "$XDG_DATA_HOME"
echo '<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks" xmlns:mime="http://www.freedesktop.org/standards/shared-mime-info"><bookmark href="file://'"$T"'/one/a.txt" added="2026-12-01T10:00:00Z" modified="2026-12-01T10:00:00Z" visited="2026-12-01T10:00:00Z"><info><metadata owner="http://freedesktop.org"><mime:mime-type type="text/plain"/><bookmark:applications><bookmark:application name="x" exec="x" modified="2026-12-01T10:00:00Z" count="1"/></bookmark:applications></metadata></info></bookmark></xbel>' > "$XDG_DATA_HOME/recently-used.xbel"
gt_display
gt_chooser
names() { gt_a11y cells | grep '^.\.txt$' | tr '\n' ' '; }
# Which of the columns Name, Size, Type, Modified have an arrow (they're at
# the same places in the 1200 pixels the window fills).
arrows() {
  local i=0 out="" x
  gt_shot "arrow-$1"
  for x in 806 896 1026 1174; do
    i=$((i+1))
    [ "$(magick "$OUT/arrow-$1.png" -crop "20x16+$x+46" -format %k info:)" -gt 4 ] && out="$out$i"
  done
  echo "$out"
}
# (Its Name column is narrower, beside Location.)
recent_arrow() { gt_shot "$1"; [ "$(magick "$OUT/$1.png" -crop 20x16+646+46 -format %k info:)" -gt 4 ] && echo arrow; }
green() { gt_shot "$1"; magick "$OUT/$1.png" -crop 235x600+960+70 -fill black +opaque '#00c000' -fill white -opaque '#00c000' -format '%[fx:mean>0.1]' info:; }

gt_ask first OpenFile "" "folder=$T/one"
gt_check "at first by name, with its arrow" "$(names)$(arrows first)" "a.txt b.txt c.txt 1"
gt_click 1090 54
gt_check "the header clicked: newest first" "$(names)$(arrows clicked)" "b.txt c.txt a.txt 4"
gt_go "$T/two"
gt_check "another folder stays by name, whatever Arkha has for it" "$(names)$(arrows other)" "a.txt b.txt c.txt 1"
gt_go "$T/one"
gt_check "back in the first" "$(names)$(arrows back)" "b.txt c.txt a.txt 4"
gt_key Escape; gt_answer first >/dev/null
gt_ask second OpenFile "" "folder=$T/one"
gt_check "in the next window too, with the arrow" "$(names)$(arrows second)" "b.txt c.txt a.txt 4"
gt_a11y press-in '*' Icon >/dev/null; sleep 0.5; gt_a11y press-in '*' List >/dev/null; sleep 0.5; gt_quiet
gt_check "the arrow is there after the icons" "$(arrows icons)" 4
gt_click 1090 54; gt_check "clicked again: oldest first" "$(names)$(arrows turned)" "a.txt c.txt b.txt 4"
gt_click 65 87; sleep 0.8; gt_check "Recent: no arrow" "$(gt_a11y cells | head -1)$(recent_arrow recent)" "a.txt"
gt_go "$T/two"; gt_check "from there, by name" "$(names)$(arrows from-recent)" "a.txt b.txt c.txt 1"
gt_key alt+Left; gt_click 500 54; gt_check "until its header is clicked" "$(recent_arrow recent-sorted)" arrow
gt_key alt+Left; gt_key alt+Right
gt_check "Recent keeps no order" "$(recent_arrow recent-again)$(grep -c recent "$C/chooser-folders.conf")" 0
gt_key Escape; gt_answer second >/dev/null
gt_check "Arkha's folders are as they were" "$(cmp "$C/folders.conf" "$OUT/folders.before" 2>&1)" ""
gt_check "nor is the order everyone's" "$(cat "$C"/arkha.conf "$C/chooser.conf" 2>/dev/null | grep -c sort_by)" 0

gt_ask panel OpenFile "" "folder=$T/two"
gt_check "no info panel at first, whatever Arkha has" "$(gt_a11y window-labels | grep -c '^Contents$')" 0
gt_key F11; gt_check "F11: the open folder's" "$(gt_a11y window-labels | grep -c '^Contents$')" 1
read -r x y <<< "$(gt_a11y where-cell green.png)"; gt_click "$x" "$y"; sleep 0.5
gt_check "a picture selected: shown" "$(green picture)" 1
gt_check "with its size" "$(gt_a11y window-labels | grep '400')" "400 × 300"
gt_go "$T/one"; gt_check "another folder stays without" "$(gt_a11y window-labels | grep -c '^Contents$')" 0
gt_key alt+Left; gt_check "back in that one: there" "$(gt_a11y window-labels | grep -c '^Contents$\|^Dimensions$')" 1
gt_key Escape; gt_answer panel >/dev/null
gt_check "kept for the chooser only" "$(grep -c '^info_panel=true' "$C/chooser-folders.conf")/$(cmp "$C/folders.conf" "$OUT/folders.before" 2>&1)" "1/"
gt_ask save SaveFile "" "file=$T/two/green.png"; sleep 0.8
gt_check "there from the start when saving, with the picture" "$(green save)" 1
gt_check "the name keeps the keys" "$(gt_a11y focused-text)" "green.png"
gt_key F11; gt_check "F11 from the name field: gone" "$(green gone)$(gt_a11y window-labels | grep -c '^Dimensions$')" 00
gt_key Escape; gt_answer save >/dev/null
gt_check "and forgotten; the sorting stays" "$(grep -c info_panel "$C/chooser-folders.conf")/$(grep -c '^sort_by=mtime' "$C/chooser-folders.conf")" 0/1

# The key as set in Arkha, and the button.
gt_quit; printf '[Keybindings]\nwin.info-panel=<Primary>F9;\n' >> "$C/arkha.conf"; gt_chooser
gt_ask key OpenFile "" "folder=$T/one"
gt_key F11; gt_check "another key set: not F11" "$(gt_a11y window-labels | grep -c '^Contents$')" 0
gt_key ctrl+F9; gt_check "but that one" "$(gt_a11y window-labels | grep -c '^Contents$')" 1
gt_click 1138 21; gt_check "the button" "$(gt_a11y window-labels | grep -c '^Contents$')" 0
gt_key Escape; gt_answer key >/dev/null
gt_ok "still running" kill -0 "$ARKHA_PID"
gt_end

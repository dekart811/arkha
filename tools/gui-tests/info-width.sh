#!/bin/bash
# info-width.sh x11|wayland: the info panel's width and its picture's: right
# from the start and in tabs opened in the background, the same after
# another start, and as its divider is dragged, wider and narrower.
GT_CONF=$'default_view=list\ninfo_panel_width=300'
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T/in"
magick -size 800x600 xc:'#00c000' "$T/cover.jpg"; cp "$T/cover.jpg" "$T/in/"
C=$XDG_CONFIG_HOME/arkha
printf '[file://%s]\ninfo_panel=true\n[file://%s/in]\ninfo_panel=true\n' "$T" "$T" > "$C/folders.conf"
gt_display
# How wide the green picture is.
green() { sleep "${2:-1}"; gt_shot "$1"; magick "$OUT/$1.png" -fuzz 8% -fill black +opaque '#00c000' -trim -format %w info:; }
near() { if [ "$1" -ge $(($2 - 8)) ] && [ "$1" -le "$2" ]; then echo "about $2"; else echo "$1"; fi; }
width() { grep -o '^info_panel_width=.*' "$C/arkha.conf"; }

gt_arkha "$T"; gt_check "the picture as wide as the panel, from the start" "$(near "$(green start)" 276)" "about 276"
gt_act new-tab; gt_go "$T/in"; gt_check "in a new tab" "$(near "$(green tab)" 276)" "about 276"
gt_quit; gt_check "the width as it was" "$(width)" "info_panel_width=300"
gt_arkha "$T" "$T/in"; gt_act next-tab; gt_check "in a tab that was in the background" "$(near "$(green background)" 276)" "about 276"
drag() { xdotool mousemove "$1" 500 mousedown 1; sleep 0.2; xdotool mousemove "$((($1 + $2) / 2))" 500; sleep 0.2; xdotool mousemove "$2" 500; sleep 0.2; xdotool mouseup 1; gt_quiet; }
D=899; [ "$BACKEND" = wayland ] && D=900
drag $D 799; gt_check "dragged wider" "$(near "$(green wider)" 376)" "about 376"
drag $((D - 100)) 999; gt_check "dragged narrower" "$(near "$(green narrower)" 176)" "about 176"
gt_quit; width >> "$OUT/widths"; gt_arkha "$T"; green again >/dev/null; gt_quit
gt_check "and kept so" "$(width)" "$(tail -1 "$OUT/widths")"
gt_end

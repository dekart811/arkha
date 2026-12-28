#!/bin/bash
# chooser-open.sh x11|wayland: Arkha as other programs' file chooser, to open
# files: one, several, with filters; cancelled with Escape, the button and by
# the program; starting at a file, or where nothing is any more. Files are
# only chosen, never opened or run, and nothing goes into Arkha's settings.
GT_A11Y=1
GT_CONF='single_click=true
show_hidden=true
width=777'
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T/sub dir" "$T/zz"
printf '#!/bin/sh\ntouch "%s/ran"\n' "$OUT" > "$T/run.sh"; chmod +x "$T/run.sh"
echo a > "$T/a Möwe \"x\" 'y' 100%.TXT"; echo b > "$T/b.txt"; magick -size 9x9 xc:red "$T/c.PNG"; echo s > "$T/sub dir/s.txt"
gt_display; before=$(cat "$XDG_CONFIG_HOME/arkha/arkha.conf")
gt_chooser
F='filters=Text:*.txt;Pictures:image/*;All:*'

gt_ask filter OpenFile "Pick a file" "folder=$T" "$F"; gt_shot filter
gt_check "the window's title is the program's" "$(gt_a11y windows)" "Pick a file"
gt_check "only the filter's files, any case, and folders" "$(gt_a11y cells | grep -c 'run.sh\|c.PNG')/$(gt_a11y cells | grep -c 'Möwe\|b.txt\|sub dir\|zz')" "0/4"
gt_check "nothing selected: can't choose" "$(gt_a11y window-buttons | grep '^Choose')" "Choose|off"
gt_key Down; gt_check "nor a folder" "$(gt_a11y window-buttons | grep '^Choose')" "Choose|off"
gt_key Down Down; gt_check "a file can be" "$(gt_a11y window-buttons | grep '^Choose')" "Choose|on"
gt_key Return
gt_check "Enter chooses it (umlaut, quotes, percent)" "$(gt_answer filter)" "0 T/a%20M%C3%B6we%20%22x%22%20'y'%20100%25.TXT [Text]"

gt_ask picture OpenFile "" "folder=$T" "$F" filter=Pictures; gt_key End Return
gt_check "a filter by type, the one asked for" "$(gt_answer picture)" "0 T/c.PNG [Pictures]"

gt_ask run OpenFile "" "folder=$T" "$F" filter=All
gt_type run; sleep 0.5; gt_key Escape; gt_key End Return
gt_check "a program is chosen" "$(gt_answer run)" "0 T/run.sh [All]"; sleep 0.5
gt_check "and not run" "$(ls "$OUT/ran" 2>/dev/null)" ""

gt_ask click OpenFile "" "folder=$T"
read -r x y <<< "$(gt_a11y where-cell b.txt)"; gt_click "$x" "$y"
gt_check "a click only selects (single click set or not)" "$(gt_answer click)" "open"
xdotool click --repeat 2 --delay 80 1
gt_check "a double-click chooses" "$(gt_answer click)" "0 T/b.txt"

gt_ask into OpenFile "" "folder=$T"; gt_key Down Return; sleep 0.8; gt_shot into; gt_key Down Return
gt_check "into a folder, a file there" "$(gt_answer into)" "0 T/sub%20dir/s.txt"

gt_ask several OpenFile "" "folder=$T" multiple=1; gt_key End shift+Up; gt_shot several; gt_a11y press-in '*' Choose >/dev/null; sleep 0.5
gt_check "several" "$(gt_answer several | wc -w)" 3

gt_ask esc OpenFile "" "folder=$T"; gt_key ctrl+l; gt_key Escape
gt_check "Escape closes the location field first" "$(gt_answer esc)" "open"
gt_key Escape; gt_check "then cancels" "$(gt_answer esc)" "1"
gt_ask cancel OpenFile "" "folder=$T"; gt_a11y press-in '*' Cancel >/dev/null
gt_check "Cancel" "$(gt_answer cancel)" "1"
gt_ask back OpenFile "" "folder=$T"
gdbus call --session --dest org.freedesktop.impl.portal.desktop.arkha --object-path /test/back --method org.freedesktop.impl.portal.Request.Close >/dev/null
gt_check "taken back by the program" "$(gt_answer back)" "1"
gt_ask died OpenFile "Left alone" "folder=$T"; pkill -f "$OUT/died.answer"; sleep 1
gt_check "closes when the program is gone" "$(gt_a11y windows)" ""

gt_ask file OpenFile "" "file=$T/b.txt"; gt_key Return
gt_check "starts at a file: it's selected" "$(gt_answer file)" "0 T/b.txt"
gt_ask gone OpenFile "" "folder=$T/sub dir/no/such"; gt_key Down Return
gt_check "a folder that's gone: the nearest above" "$(gt_answer gone)" "0 T/sub%20dir/s.txt"
gt_ask typed OpenFile "" "folder=$T"; gt_type "/"; gt_key ctrl+a; gt_type "$T/b.txt"; gt_key Return
gt_check "a path typed" "$(gt_answer typed)" "0 T/b.txt"

gt_check "Arkha's settings untouched" "$(cat "$XDG_CONFIG_HOME/arkha/arkha.conf")" "$before"
gt_ok "still running" kill -0 "$ARKHA_PID"
gt_end

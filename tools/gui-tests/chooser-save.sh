#!/bin/bash
# chooser-save.sh x11|wayland: Arkha as other programs' file chooser, to
# choose folders and where to save: a name taken asks first, one that can't
# be is refused, several files get free names.
GT_A11Y=1
. "$(dirname "$0")/lib.sh"
gt_session "$@"

T=$HOME/T; mkdir -p "$T/sub" "$T/ro"; echo old > "$T/there.txt"; echo x > "$T/a.txt"; chmod 555 "$T/ro"
gt_display
gt_chooser
save() { gt_a11y window-buttons | grep '^Save'; }

gt_ask dir OpenFile "" directory=1 "folder=$T"; gt_shot folder
gt_key End; gt_check "files can't be chosen: still the open folder" "$(gt_a11y window-labels | grep '^Folder:')" "Folder: T"
gt_a11y press-in '*' Choose >/dev/null; gt_check "the open folder" "$(gt_answer dir)" "0 T"
gt_ask sub OpenFile "" directory=1 "folder=$T"; gt_key Down Down; gt_a11y press-in '*' Choose >/dev/null
gt_check "the selected one" "$(gt_answer sub)" "0 T/sub"
gt_ask new OpenFile "" directory=1 "folder=$T/sub"; gt_key ctrl+shift+n; sleep 0.5; gt_type "neu er"; gt_key Return; sleep 0.8; gt_shot new
gt_a11y press-in '*' Choose >/dev/null; gt_check "a new folder" "$(gt_answer new)" "0 T/sub/neu%20er"

gt_ask save SaveFile "" "folder=$T" name=new.txt; gt_type "my file"; gt_key Return
gt_check "typing replaces the name before its ending" "$(gt_answer save)" "0 T/my%20file.txt"
gt_check "and nothing is written" "$(ls "$T/my file.txt" 2>/dev/null)" ""
gt_ask taken SaveFile "" "folder=$T" name=there.txt "choices=e:Encoding:u/UTF-8,l/Latin:l|b:Back_up::true"
gt_key Return; gt_shot taken; gt_check "a name taken: asked first" "$(gt_answer taken)" "open"
gt_key Return; gt_check "Enter keeps it" "$(gt_answer taken)" "open"
gt_key Return; gt_a11y press-in '*' Replace >/dev/null
gt_check "replaced when asked to, with the program's options" "$(gt_answer taken)" "0 T/there.txt e=l,b=true"
gt_check "the file itself is the program's to write" "$(cat "$T/there.txt")" "old"
gt_ask folder SaveFile "" "folder=$T" name=sub; gt_key Return; gt_shot name-of-folder
gt_check "a folder's name is refused" "$(gt_answer folder) $(gt_a11y window-labels | grep -c 'is a folder')" "open 1"
gt_key ctrl+a; gt_type "a/b"; gt_check "a slash" "$(save)" "Save|off"
gt_key ctrl+a BackSpace; gt_check "no name" "$(save)" "Save|off"
gt_type ".."; gt_check "dots" "$(save)" "Save|off"
gt_key ctrl+a; gt_type "ok"; gt_check "a good one" "$(save)" "Save|on"
gt_key Escape; gt_check "Escape" "$(gt_answer folder)" "1"
gt_ask ro SaveFile "" "folder=$T/ro" name=x; gt_key Return
gt_check "a folder that can't be written to" "$(gt_answer ro) $(gt_a11y window-labels | grep -c 'can’t save in this folder')" "open 1"; gt_key Escape Escape
gt_ask path SaveFile "" "folder=$T" name=x; gt_key ctrl+l; gt_key ctrl+a; gt_type "$T/sub/typed.txt"; gt_key Return; sleep 0.8; gt_shot path; gt_key Return
gt_check "a path typed: its folder and name" "$(gt_answer path)" "0 T/sub/typed.txt"
gt_ask over SaveFile "" "folder=$T" name=x.txt; read -r x y <<< "$(gt_a11y where-cell a.txt)"; gt_click "$x" "$y"
gt_a11y press-in '*' Save >/dev/null; sleep 0.5
gt_check "a file clicked: its name, asked first" "$(gt_answer over) $(gt_a11y window-labels | grep -c 'a.txt.* already exists')" "open 1"; gt_key Escape Escape
gt_ask files SaveFiles "" "folder=$T" "files=a.txt|new.txt|a.txt"; gt_shot files; gt_a11y press-in '*' Save >/dev/null
gt_check "several files: free names" "$(gt_answer files)" "0 T/a%20(2).txt T/new.txt T/a%20(3).txt"
chmod 755 "$T/ro"
gt_ok "still running" kill -0 "$ARKHA_PID"
gt_end

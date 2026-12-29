# File dialogs

When Arkha asks for a folder or a picture (in Copy To, for a bookmark, for an icon …), it does so with a small Arkha window. Other programs can use the same one for opening and saving.

## For other programs

Tick **Preferences → Behavior → Other Programs → File dialogs of other programs are Arkha's**. It's off to begin with, and unticking it brings back the dialog you had.

It works for programs that ask the desktop for their file dialogs, through `xdg-desktop-portal`: Firefox (from version 149; before that, set `widget.use-xdg-desktop-portal.file-picker` to `1` in `about:config`), Flatpak programs and many newer ones. Programs that bring a dialog of their own keep it: nothing outside them can change that.

Ticking or unticking it restarts the desktop's portal. File dialogs that are open in other programs are closed, and screen sharing ends.

## Choosing

- **Double-click** a file, or select it and press <kbd>Enter</kbd>, to choose it. It's never opened or run. A double-click on a folder goes into it.
- When several files can be chosen, <kbd>Ctrl</kbd> and <kbd>Shift</kbd> select them.
- When a folder is wanted, **Choose** takes the selected one, or the one you're in if none is selected. Files are shown grey.
- The list at the bottom left, if there is one, picks which kinds of files are shown.
- <kbd>Escape</kbd> cancels.

**Recent**, at the top of the side pane, lists the files used last.

Type `/` or `~`, or press <kbd>Ctrl</kbd>+<kbd>L</kbd>, to type a path. The magnifying glass (<kbd>Ctrl</kbd>+<kbd>F</kbd>) searches here and in the subfolders. The button beside the views (<kbd>F11</kbd>) shows the info panel: the selected file's picture and details, in the folders where you turn it on. The menu at the right has hidden files, the list's columns, bookmarks, servers and **Open in Arkha**.

Only files that other programs can reach can be chosen. On network places that needs GVfs's folder for them (on Debian and Ubuntu, the package `gvfs-fuse`).

## Saving

Type the name at the bottom, or click a file to take over its name. If there's a file of that name already, you're asked whether to replace it; **Keep It** lets you type another one.

When a program saves several files at once, you only choose the folder. A file whose name is taken there gets a number: nothing is replaced.

> The window's size, view and columns are kept for the next time, and for each folder its sorting and whether it shows the info panel, apart from Arkha's own: a folder can be sorted by date here and by name in Arkha.

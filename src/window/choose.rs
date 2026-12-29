//! The window as the file chooser (see chooser.rs): what it leaves out,
//! what counts as chosen, and its place over the program's window.

use super::*;
use crate::chooser::{self, Chooser, Kind};
use std::path::PathBuf;

/// The window's actions there: finding a file, and tidying up on the way as
/// GTK's own chooser lets one. Nothing that opens or runs files, and
/// nothing about tabs, panes or Arkha's settings.
const ACTIONS: &[&str] = &[
    "open", "new-folder", "cut", "copy", "paste", "paste-into", "undo", "redo", "select-all", "invert-selection", "select-pattern", "rename",
    "duplicate", "trash", "delete", "properties", "back", "forward", "up", "home", "go-root", "go-desktop", "go-uri", "reload", "location",
    "filter", "escape", "open-parent", "zoom-in", "zoom-out", "zoom-normal", "add-bookmark", "connect-server", "stop", "show-hidden",
    "visible-columns", "sort-by", "sort-desc", "folders-first", "view-mode", "info-panel", "clear-history",
];

/// The context menus' entries there, by key.
const MENU: &[&str] = &[
    "open", "open-parent", "cut", "copy", "paste-into", "duplicate", "rename", "trash", "delete", "properties", "bg:new-folder", "bg:paste",
    "bg:arrange", "bg:add-bookmark", "bg:select-all", "bg:reload", "bg:properties",
];

pub(super) fn in_menu(key: &str) -> bool {
    MENU.contains(&key)
}

impl AppWindow {
    /// Opens a file chooser; `done` gets the answer (None: cancelled).
    pub fn choose(app: &gtk::Application, request: chooser::Request, done: impl FnOnce(Option<chooser::Answer>) + 'static) -> Rc<AppWindow> {
        chooser::read_settings();
        let (folder, file, name) = chooser::starting_point(&request.kind, request.start.as_deref(), &request.name);
        let c = Chooser::new(request, &name, done);
        let s = Self::create(app, &[gio::File::for_path(folder)], true, Some(c.clone()));
        if let (Some(f), Some(p)) = (file, s.current_pane()) {
            // Not a file where folders are chosen.
            if f.is_dir() || !c.request.kind.folders() {
                p.select_uris_later(vec![gio::File::for_path(f).uri().to_string()]);
            }
        }
        if let Some(e) = &c.name {
            e.grab_focus();
            select_stem(e);
        }
        s
    }

    /// The one bar the chooser has, in place of the toolbar and the
    /// location bar: getting around, the path, and the views.
    pub(super) fn chooser_bar(&self, bar: &gtk::Box) {
        let button = |icon: &str, tip: &str, action: &str| {
            let b = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Button);
            b.set_relief(gtk::ReliefStyle::None);
            b.set_tooltip_text(Some(tip));
            b.set_action_name(Some(action));
            b.set_focus_on_click(false);
            b
        };
        for c in self.toolbar.children() {
            self.toolbar.remove(&c);
        }
        for c in bar.children() {
            bar.remove(&c);
        }
        bar.pack_start(&self.back_btn, false, false, 0);
        bar.pack_start(&button("go-next-symbolic", &tr("Go to the next visited location"), "win.forward"), false, false, 0);
        bar.pack_start(&button("go-up-symbolic", &tr("Open the parent folder"), "win.up"), false, false, 0);
        bar.pack_start(&self.path_area, true, true, 0);
        bar.pack_start(&self.spinner, false, false, 2);
        bar.pack_start(&button("folder-new-symbolic", &tr("Create a folder here"), "win.new-folder"), false, false, 0);
        bar.pack_start(&self.search_btn, false, false, 0);
        // Icons and list only.
        for b in self.view_box.children().iter().skip(2) {
            self.view_box.remove(b);
        }
        bar.pack_start(&self.view_box, false, false, 0);
        bar.pack_start(&self.info_btn, false, false, 0);
        bar.pack_start(&self.ops_btn, false, false, 0);
        let menu = gio::Menu::new();
        let section = |items: &[(&str, &str)]| {
            let m = gio::Menu::new();
            for (label, action) in items {
                m.append(Some(&tr(label)), Some(action));
            }
            menu.append_section(None, &m);
        };
        section(&[(n_("Show _Hidden Files"), "win.show-hidden"), (n_("_Folders Before Files"), "win.folders-first"), (n_("Visible _Columns…"), "win.visible-columns")]);
        section(&[(n_("Add _Bookmark"), "win.add-bookmark"), (n_("Connect to _Server…"), "win.connect-server")]);
        section(&[(n_("Copy _Location"), "win.copy-location"), (n_("_Open in Arkha"), "win.open-in-arkha")]);
        let more = gtk::MenuButton::new();
        more.set_image(Some(&gtk::Image::from_icon_name(Some("view-more-symbolic"), gtk::IconSize::Button)));
        more.set_relief(gtk::ReliefStyle::None);
        more.set_tooltip_text(Some(&tr("More")));
        more.set_focus_on_click(false);
        more.set_use_popover(false);
        more.set_menu_model(Some(&menu));
        bar.pack_start(&more, false, false, 0);
    }

    /// Takes away the actions the chooser doesn't have, and adds its own.
    pub(super) fn setup_chooser(self: &Rc<Self>) {
        let Some(c) = self.chooser.clone() else { return };
        for a in self.window.list_actions() {
            if !ACTIONS.contains(&a.as_str()) {
                self.window.remove_action(&a);
            }
        }
        if !c.request.kind.several() {
            for a in ["select-all", "invert-selection", "select-pattern"] {
                self.window.remove_action(a);
            }
        }
        // Ctrl+W, as in other windows.
        self.add("close-tab", |w| w.window.close());
        self.add("close-window", |w| w.window.close());
        self.add("copy-location", |w| {
            if let Some(p) = w.current_pane() {
                gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text(&location_text(&p.current()));
            }
        });
        self.add("open-in-arkha", |w| {
            let Some(p) = w.current_pane() else { return };
            let folder = p.current().uri().to_string();
            let started = crate::portal::own_program().map_err(|e| e.to_string()).and_then(|exe| util::spawn_in_dir(&[exe.into_os_string(), folder.into()], None));
            if let Err(e) = started {
                util::error_dialog(Some(w.window.upcast_ref()), &tr("Could not open the folder"), &e);
            }
        });

        let w = Rc::downgrade(self);
        c.cancel.connect_clicked(move |_| {
            if let Some(s) = w.upgrade() {
                s.window.close();
            }
        });
        let w = Rc::downgrade(self);
        c.accept.connect_clicked(move |_| {
            if let Some(s) = w.upgrade() {
                s.accept();
            }
        });
        let w = Rc::downgrade(self);
        c.filters.connect_changed(move |_| {
            if let Some(s) = w.upgrade() {
                s.show_chosen_kind();
            }
        });
        let w = Rc::downgrade(self);
        c.question.connect_response(move |_, r| {
            let Some(s) = w.upgrade() else { return };
            let Some(c) = &s.chooser else { return };
            let asked = c.asked.borrow().clone();
            c.unask();
            match (r, asked) {
                (gtk::ResponseType::Accept, Some(file)) => s.chosen(vec![file]),
                _ => match &c.name {
                    Some(e) => {
                        e.grab_focus();
                        select_stem(e);
                    }
                    None => {
                        if let Some(p) = s.current_pane() {
                            p.grab_focus();
                        }
                    }
                },
            }
        });
        if let Some(e) = &c.name {
            let w = Rc::downgrade(self);
            e.connect_changed(move |_| {
                let Some(s) = w.upgrade() else { return };
                if let Some(c) = &s.chooser {
                    c.unask();
                }
                s.update_chooser();
            });
            let w = Rc::downgrade(self);
            e.connect_activate(move |_| {
                if let Some(s) = w.upgrade() {
                    s.accept();
                }
            });
        }
        // "/" and "~" start typing a path, as in GTK's chooser.
        let w = Rc::downgrade(self);
        self.window.connect_key_press_event(move |win, ev| {
            use gdk::keys::constants as k;
            let mods = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::MOD1_MASK | gdk::ModifierType::SUPER_MASK;
            let text = match ev.keyval() {
                k::slash | k::KP_Divide => "/",
                k::asciitilde | k::dead_tilde => "~/",
                _ => return glib::Propagation::Proceed,
            };
            if ev.state().intersects(mods) || util::is_editable_focused(win.upcast_ref()) {
                return glib::Propagation::Proceed;
            }
            if let Some(s) = w.upgrade() {
                s.show_location_entry(Some(text));
            }
            glib::Propagation::Stop
        });
        c.accept.grab_default();
    }

    /// Before the window shows: a dialog of the program's window, if it said
    /// which one it is.
    pub(super) fn place_chooser(&self) {
        let Some(c) = &self.chooser else { return };
        let window = &self.window;
        window.set_type_hint(gdk::WindowTypeHint::Dialog);
        // What GTK's is called: tiling window managers are often set to float
        // windows of this role.
        window.set_role("GtkFileChooserDialog");
        // Its dialogs block it only, not the other choosers open.
        gtk::WindowGroup::new().add_window(window);
        window.set_position(gtk::WindowPosition::Center);
        // Not larger than the screen (kept from a larger one, say).
        let monitor = gdk::Display::default().and_then(|d| d.primary_monitor().or_else(|| d.monitor(0)));
        if let Some(area) = monitor.map(|m| m.workarea()) {
            let (w, h) = window.default_size();
            window.set_default_size(w.min(area.width()), h.min(area.height()));
        }
        window.realize();
        let Some(gdk_window) = window.window() else { return };
        if crate::portal::set_parent(window.upcast_ref(), &c.request.parent) {
            window.set_skip_taskbar_hint(true);
            window.set_skip_pager_hint(true);
            if c.request.modal {
                gdk_window.set_modal_hint(true);
            }
        }
    }

    /// Shows the kind of files picked in the list.
    pub(super) fn show_chosen_kind(&self) {
        let Some(c) = &self.chooser else { return };
        if c.request.kind.folders() {
            return;
        }
        for p in self.panes.borrow().iter() {
            p.set_file_filter(c.filter());
        }
    }

    /// What would be chosen now: the files or folders, or None if nothing
    /// that's there will do. For saving, the file by the name typed.
    fn choice(&self, p: &Pane) -> Option<Vec<PathBuf>> {
        let c = self.chooser.as_ref()?;
        // The open folder: search results and Recent are none.
        let here = || if p.is_searching() || p.is_recent() { None } else { p.current().path() };
        let sel = p.selected();
        let paths = |rows: Vec<crate::pane::RowInfo>| rows.iter().map(|r| gio::File::for_uri(&r.uri).path()).collect::<Option<Vec<PathBuf>>>().filter(|v| !v.is_empty());
        match &c.request.kind {
            Kind::Open { .. } => paths(sel).filter(|_| p.selected().iter().all(|r| !r.is_dir)),
            Kind::Folder { .. } | Kind::SaveSeveral(_) => {
                let dirs: Vec<_> = sel.into_iter().filter(|r| r.is_dir).collect();
                if dirs.is_empty() { here().map(|h| vec![h]) } else { paths(dirs) }
            }
            Kind::Save => {
                let name = c.typed_name();
                here().filter(|_| chooser::name_ok(&name)).map(|h| vec![h.join(name)])
            }
        }
    }

    /// The accept button on or off, and the line beside it.
    pub(super) fn update_chooser(&self) {
        let (Some(c), Some(p)) = (&self.chooser, self.current_pane()) else { return };
        c.accept.set_sensitive(self.choice(&p).is_some());
        self.status.set_text(&self.status_line(&p));
    }

    /// The line at the bottom: the chooser says what would be chosen.
    pub(super) fn status_line(&self, p: &Pane) -> String {
        let Some(c) = &self.chooser else { return p.status_text() };
        let choice = self.choice(p);
        let shown = |f: &std::path::Path| {
            if f == glib::home_dir() {
                return tr("Home");
            }
            f.file_name().map_or_else(|| tr("File System"), |n| n.to_string_lossy().to_string())
        };
        let nowhere = || {
            if p.is_searching() || p.is_recent() {
                tr("Choose a folder")
            } else {
                tr("Programs can’t reach files here")
            }
        };
        match &c.request.kind {
            _ if p.is_loading() => p.status_text(),
            Kind::Open { several } => match &choice {
                Some(f) if f.len() > 1 => fill(&trn("{n} file selected", "{n} files selected", f.len() as u64), &[("n", &f.len())]),
                Some(_) => p.status_text(),
                None if p.selected().iter().any(|r| !r.is_dir && gio::File::for_uri(&r.uri).path().is_none()) => tr("Programs can’t reach files here"),
                None if *several => tr("Ctrl or Shift selects several"),
                None => String::new(),
            },
            Kind::Folder { .. } => match &choice {
                Some(f) if f.len() > 1 => fill(&trn("{n} folder selected", "{n} folders selected", f.len() as u64), &[("n", &f.len())]),
                Some(f) => fill(&tr("Folder: {name}"), &[("name", &shown(&f[0]))]),
                None => nowhere(),
            },
            Kind::SaveSeveral(_) => match &choice {
                Some(f) => fill(&tr("In: {folder}"), &[("folder", &shown(&f[0]))]),
                None => nowhere(),
            },
            Kind::Save => match choice.as_ref().and_then(|f| f[0].parent()) {
                Some(folder) => fill(&tr("In: {folder}"), &[("folder", &shown(folder))]),
                None if c.typed_name().is_empty() => tr("Enter a name"),
                None if !chooser::name_ok(&c.typed_name()) => tr("This name can’t be used"),
                None => nowhere(),
            },
        }
    }

    /// A file selected where one is saved: its name is taken over. Once: this
    /// also comes when the folder changes, and a name typed since stays.
    pub(super) fn take_name(&self, p: &Pane) {
        let Some(c) = &self.chooser else { return };
        let Some(e) = &c.name else { return };
        if p.is_loading() {
            return;
        }
        let sel = p.selected();
        let uri = if let [r] = sel.as_slice() { r.uri.clone() } else { String::new() };
        if c.taken.replace(uri.clone()) == uri {
            return;
        }
        if let [r] = sel.as_slice() {
            let name = gio::File::for_uri(&r.uri).basename().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if !r.is_dir && e.text() != name {
                e.set_text(&name);
            }
        }
    }

    /// Double-click or Enter on the selection: into a folder; files are
    /// chosen, never opened.
    pub(super) fn activate_choice(self: &Rc<Self>, p: &Rc<Pane>) {
        let Some(c) = &self.chooser else { return };
        let sel = p.selected();
        match sel.as_slice() {
            [r] if r.is_dir => p.navigate(&gio::File::for_uri(&r.uri)),
            _ if c.request.kind.folders() => {}
            _ => {
                // (With the name field in use it isn't taken over by itself.)
                if let (Some(e), [r]) = (&c.name, sel.as_slice()) {
                    e.set_text(&gio::File::for_uri(&r.uri).basename().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                }
                self.accept();
            }
        }
    }

    /// The accept button, Enter in the name field, or a double-click.
    pub(super) fn accept(self: &Rc<Self>) {
        let (Some(c), Some(p)) = (self.chooser.clone(), self.current_pane()) else { return };
        let Some(paths) = self.choice(&p) else { return };
        let writable = |folder: &std::path::Path| {
            gio::File::for_path(folder)
                .query_info("access::can-write", gio::FileQueryInfoFlags::NONE, gio::Cancellable::NONE)
                .is_ok_and(|i| !i.has_attribute("access::can-write") || i.boolean("access::can-write"))
        };
        match &c.request.kind {
            Kind::Save => {
                let file = &paths[0];
                let name = util::visible_controls(&c.typed_name());
                if file.is_dir() {
                    c.ask(&fill(&tr("“{name}” is a folder. Choose another name."), &[("name", &name)]), None);
                } else if file.symlink_metadata().is_ok() {
                    c.ask(&fill(&tr("“{name}” already exists. Replace it?"), &[("name", &name)]), Some(file.clone()));
                } else if !file.parent().is_some_and(writable) {
                    c.ask(&tr("You can’t save in this folder. Choose another one."), None);
                } else {
                    self.chosen(paths);
                }
            }
            Kind::SaveSeveral(names) => {
                if writable(&paths[0]) {
                    self.chosen(chooser::free_names(&paths[0], names));
                } else {
                    c.ask(&tr("You can’t save in this folder. Choose another one."), None);
                }
            }
            _ => self.chosen(paths),
        }
    }

    /// Answers with these files, and closes.
    fn chosen(&self, paths: Vec<PathBuf>) {
        let Some(c) = &self.chooser else { return };
        if matches!(c.request.kind, Kind::Open { .. }) {
            if let Some(recent) = gtk::RecentManager::default() {
                for p in &paths {
                    recent.add_item(&gio::File::for_path(p).uri());
                }
            }
        }
        c.finish(Some(paths));
        self.window.close();
    }

    /// Closes the window, whatever is open in it: the program that asked
    /// doesn't need it any more. (GTK ignores close() while a menu or a
    /// dialog of the window has the input.)
    pub fn take_back(&self) {
        let group = self.window.group();
        // (A submenu, then the menu it's in.)
        for _ in 0..10 {
            let Some(menu) = group.as_ref().and_then(|g| g.current_grab()).and_then(|g| g.downcast::<gtk::MenuShell>().ok()) else { break };
            menu.cancel();
        }
        let windows = group.map(|g| g.list_windows()).unwrap_or_default();
        for d in windows.iter().rev().filter_map(|w| w.downcast_ref::<gtk::Dialog>()) {
            d.response(gtk::ResponseType::DeleteEvent);
            // SAFETY: a dialog that's gone already ignores it, and those who
            // wait for one take its end for an answer (gtk_dialog_run).
            unsafe { d.destroy() };
        }
        self.save_size();
        self.hide_tooltip();
        // SAFETY: as GTK does for a window that's closed.
        unsafe { self.window.destroy() };
    }

    /// Before a chooser closes: its tooltip goes with what it's for. (Left
    /// to GTK, it goes after the window, and GDK warns on Wayland.)
    pub(super) fn hide_tooltip(&self) {
        if let Some(c) = self.window.child().filter(|_| self.chooser.is_some()) {
            c.hide();
        }
    }

    /// Escape: closes what's open in the window first, then the window.
    pub(super) fn escape_chooser(&self) {
        let Some(c) = &self.chooser else { return };
        let Some(p) = self.current_pane() else { return };
        if c.unask() || self.loc_toggle.is_active() {
            self.loc_toggle.set_active(false);
            p.grab_focus();
        } else if p.is_searching() {
            p.navigate(&p.current());
            p.grab_focus();
        } else if self.search_open() {
            self.hide_search();
            p.grab_focus();
        } else {
            self.window.close();
        }
    }

    /// A path typed to a file: chosen where files are, its name taken over
    /// for saving (whether it's there or not). False if it's not for this.
    pub(super) fn typed_file(self: &Rc<Self>, f: &gio::File, there: bool) -> bool {
        let Some(c) = &self.chooser else { return false };
        let (Some(path), Some(parent), Some(p)) = (f.path(), f.parent(), self.current_pane()) else { return false };
        match &c.request.kind {
            Kind::Save => {
                let folder = parent.path().is_some_and(|d| d.is_dir());
                if let (Some(e), Some(name), true) = (&c.name, path.file_name(), folder) {
                    self.loc_toggle.set_active(false);
                    p.navigate(&parent);
                    e.set_text(&name.to_string_lossy());
                    e.grab_focus();
                    return true;
                }
                false
            }
            Kind::Open { .. } if there => {
                self.chosen(vec![path]);
                true
            }
            _ => false,
        }
    }

    /// Files dropped on the window: shown there and selected, not copied.
    pub(super) fn drop_choice(self: &Rc<Self>, uris: &[String]) {
        let (Some(first), Some(p)) = (uris.first().map(|u| gio::File::for_uri(u)), self.current_pane()) else { return };
        if first.query_file_type(gio::FileQueryInfoFlags::NONE, gio::Cancellable::NONE) == gio::FileType::Directory && uris.len() == 1 {
            p.navigate(&first);
        } else if let Some(parent) = first.parent() {
            if !p.current().equal(&parent) || p.is_searching() {
                p.navigate(&parent);
            }
            let several = self.chooser.as_ref().is_some_and(|c| c.request.kind.several());
            p.select_uris_later(uris.iter().take(if several { usize::MAX } else { 1 }).cloned().collect());
        }
        p.grab_focus();
    }
}

/// Selects a file name without its extension, to type another.
fn select_stem(e: &gtk::Entry) {
    let text = e.text();
    let (stem, _) = util::split_ext(&text);
    e.select_region(0, stem.chars().count() as i32);
}

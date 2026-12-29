//! The file chooser: Arkha's window for picking a file, several, a folder,
//! or where to save, as other programs ask for through the desktop portal
//! (portal.rs) and Arkha for itself.
//!
//! It runs in a process of its own (`active`), apart from any Arkha that's
//! open: its windows never hand folders over to that one, and what's changed
//! in them never goes into Arkha's settings (see config::update). The few
//! things worth keeping (its size, view, columns) have their own file,
//! chooser.conf, and each folder's sorting and info panel another (see
//! folders.rs).
//!
//! Here is what's asked for and answered, and the bar at the window's
//! bottom; window/choose.rs has what the window does with them.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk::prelude::*;

use crate::config;
use crate::i18n::tr;

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Whether this process is the file chooser's.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Makes this process the file chooser's (once, before any window).
pub fn set_active() {
    ACTIVE.store(true, Ordering::Relaxed);
}

/// The place that lists the files used last (see Pane::load_recent).
pub const RECENT: &str = "recent:///";

pub fn is_recent(f: &gio::File) -> bool {
    f.uri().starts_with("recent:")
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Open { several: bool },
    Folder { several: bool },
    Save,
    /// A folder for files of these names.
    SaveSeveral(Vec<PathBuf>),
}

impl Kind {
    /// Folders are chosen: files are shown greyed out.
    pub fn folders(&self) -> bool {
        matches!(self, Kind::Folder { .. } | Kind::SaveSeveral(_))
    }

    pub fn several(&self) -> bool {
        matches!(self, Kind::Open { several: true } | Kind::Folder { several: true })
    }
}

/// A kind of files the program offers: a name and what belongs to it, as
/// the portal has them, (0, "*.png") or (1, "image/png").
#[derive(Clone, Debug)]
pub struct Filter {
    pub name: String,
    pub rules: Vec<(u32, String)>,
    globs: Vec<regex::Regex>,
}

impl PartialEq for Filter {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.rules == other.rules
    }
}

impl Filter {
    pub fn new(name: String, rules: Vec<(u32, String)>) -> Filter {
        let globs = rules.iter().filter(|(kind, _)| *kind == 0).filter_map(|(_, g)| glob(g)).collect();
        Filter { name, rules, globs }
    }

    /// Whether a file of this name and type belongs to it.
    pub fn matches(&self, name: &str, ctype: &str) -> bool {
        self.globs.iter().any(|g| g.is_match(name))
            || self.rules.iter().filter(|(kind, _)| *kind == 1).any(|(_, mime)| match mime.strip_suffix("/*") {
                Some("*") => true,
                Some(group) => ctype.split('/').next().is_some_and(|c| c.eq_ignore_ascii_case(group)),
                None => mime == "*" || gio::content_type_is_a(ctype, mime),
            })
    }
}

/// A shell pattern ("*.jp?g", "*.[pP][nN][gG]") as a regular expression;
/// capitals don't matter.
fn glob(pattern: &str) -> Option<regex::Regex> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut re = String::from("^");
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' => re.push_str(".*"),
            '?' => re.push('.'),
            '\\' if i + 1 < chars.len() => {
                i += 1;
                re.push_str(&regex::escape(&chars[i].to_string()));
            }
            '[' => {
                let not = matches!(chars.get(i + 1), Some('!' | '^'));
                let from = i + 1 + usize::from(not);
                // A "]" right at the start is one of the characters.
                match chars.iter().enumerate().skip(from + 1).find(|(_, c)| **c == ']') {
                    Some((end, _)) => {
                        re.push_str(if not { "[^" } else { "[" });
                        for c in &chars[from..end] {
                            // ("a-z" stays a range.)
                            match c {
                                '-' => re.push('-'),
                                c => re.push_str(&regex::escape(&c.to_string())),
                            }
                        }
                        re.push(']');
                        i = end;
                    }
                    None => re.push_str("\\["),
                }
            }
            c => re.push_str(&regex::escape(&c.to_string())),
        }
        i += 1;
    }
    re.push('$');
    regex::RegexBuilder::new(&re).case_insensitive(true).dot_matches_new_line(true).build().ok()
}

/// Something else the program asks along with the file (an encoding, say):
/// one of `options` (id, label), or without any a check box, "true" or
/// "false".
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub options: Vec<(String, String)>,
    pub selected: String,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub kind: Kind,
    pub title: String,
    /// The accept button's label, with a mnemonic; empty for the usual one.
    pub accept_label: String,
    pub filters: Vec<Filter>,
    pub filter: Option<Filter>,
    pub choices: Vec<Choice>,
    /// What the choices do, as a tooltip (Arkha's own dialogs' only).
    pub hint: String,
    /// Where to start: a folder, or a file to have selected.
    pub start: Option<PathBuf>,
    /// The name suggested for saving.
    pub name: String,
    /// The program's window, as the portal names them ("x11:3e00007",
    /// "wayland:…"), or empty.
    pub parent: String,
    pub modal: bool,
}

impl Request {
    pub fn new(kind: Kind, title: &str) -> Request {
        Request {
            kind,
            title: title.to_string(),
            accept_label: String::new(),
            filters: vec![],
            filter: None,
            choices: vec![],
            hint: String::new(),
            start: None,
            name: String::new(),
            parent: String::new(),
            modal: true,
        }
    }

    /// The window's title: the program's, or the usual one.
    pub fn window_title(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.clone();
        }
        match self.kind {
            Kind::Open { several: false } => tr("Choose a File"),
            Kind::Open { several: true } => tr("Choose Files"),
            Kind::Folder { several: false } => tr("Choose a Folder"),
            Kind::Folder { several: true } => tr("Choose Folders"),
            Kind::Save | Kind::SaveSeveral(_) => tr("Save As"),
        }
    }

    fn accept_text(&self) -> String {
        if !self.accept_label.trim().is_empty() {
            return self.accept_label.clone();
        }
        match self.kind {
            Kind::Open { .. } | Kind::Folder { .. } => tr("C_hoose"),
            Kind::Save | Kind::SaveSeveral(_) => tr("_Save"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub paths: Vec<PathBuf>,
    /// (id, option) for each of the request's choices.
    pub choices: Vec<(String, String)>,
    pub filter: Option<Filter>,
}

/// Where a chooser starts: the folder to open, the file to select in it if
/// it's there, and the name to suggest. `start` may be a folder or a file; if
/// it's gone, the nearest folder above that's there, else home.
pub fn starting_point(kind: &Kind, start: Option<&Path>, name: &str) -> (PathBuf, Option<PathBuf>, String) {
    // Only a name: nothing in it may lead to another folder.
    let mut name = Path::new(name).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let Some(start) = start.filter(|p| p.is_absolute()) else {
        return (glib::home_dir(), None, name);
    };
    if start.is_dir() {
        // (The file of the name suggested, if there is one, is selected.)
        let there = Some(start.join(&name)).filter(|f| *kind == Kind::Save && !name.is_empty() && f.is_file());
        return (start.to_path_buf(), there, name);
    }
    if *kind == Kind::Save && name.is_empty() {
        name = start.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    }
    let folder = start.ancestors().skip(1).find(|p| p.is_dir()).map_or_else(glib::home_dir, Path::to_path_buf);
    (folder, start.exists().then(|| start.to_path_buf()), name)
}

/// Whether a file can have this name.
pub fn name_ok(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0']) && name.len() <= 255
}

/// Where files of these names go in `folder`: each its own name, or, if
/// that's taken (there, or by one before it), with a number.
pub fn free_names(folder: &Path, names: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    for n in names {
        let name = n.file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| name_ok(n)).unwrap_or_else(|| tr("Untitled Document"));
        let taken = |p: &Path| p.symlink_metadata().is_ok() || out.iter().any(|o| o == p);
        let mut path = folder.join(&name);
        let (stem, ext) = crate::util::split_ext(&name);
        let mut number = 2;
        while taken(&path) {
            path = folder.join(crate::util::numbered_name(stem, number, ext));
            number += 1;
        }
        out.push(path);
    }
    out
}

/// Reads Arkha's settings, as the chooser uses them: without what its window
/// doesn't have, and with what was changed in the chooser before.
pub fn read_settings() {
    let kept = crate::util::load_settings(&config::arkha_file("chooser.conf"));
    config::read_again(|s| {
        s.per_folder = false;
        s.show_toolbar = false;
        s.toolbar_text = false;
        s.show_locbar = true;
        s.show_sidebar = true;
        s.show_statusbar = false;
        s.show_zoom_buttons = false;
        s.show_view_buttons = true;
        s.show_split_button = false;
        s.show_info_button = true;
        s.always_show_tabs = false;
        s.focus_follows_mouse = false;
        s.ops_window = false;
        // A click only selects: it mustn't choose a file at once.
        s.single_click = false;
        s.maximized = false;
        s.default_view = "list".into();
        // (With room for the usual columns beside the info panel.)
        s.width = 1010;
        s.height = 600;
        if let Some(kf) = &kept {
            config::read_chooser(kf, s);
        }
        if s.default_view != "icon" {
            s.default_view = "list".into();
        }
    });
    config::with(|s| {
        crate::util::set_iec_units(s.iec_units);
        crate::util::set_date_format(&s.date_format);
    });
}

/// What was changed in a chooser's window, kept for the next one.
pub fn keep_changes(before: &config::Settings, now: &config::Settings) {
    let path = config::arkha_file("chooser.conf");
    let kf = crate::util::load_settings(&path).unwrap_or_default();
    if config::write_chooser(&kf, before, now) {
        crate::util::save_settings(&kf, &path);
    }
}

type Done = Box<dyn FnOnce(Option<Answer>)>;

/// The window's bottom: the name (saving), the program's own choices, the
/// kinds of files, a line of text and the buttons.
pub struct Chooser {
    pub request: Request,
    pub area: gtk::Box,
    pub status: gtk::Label,
    pub name: Option<gtk::Entry>,
    pub filters: gtk::ComboBoxText,
    pub accept: gtk::Button,
    pub cancel: gtk::Button,
    /// "“X” already exists. Replace it?"
    pub question: gtk::InfoBar,
    question_text: gtk::Label,
    replace: gtk::Button,
    keep: gtk::Button,
    choices: Vec<(String, gtk::Widget)>,
    /// The file last selected (its name is taken over once).
    pub taken: RefCell<String>,
    /// The file asked about: replaced only if it's still the one meant.
    pub asked: RefCell<Option<PathBuf>>,
    done: RefCell<Option<Done>>,
}

impl Chooser {
    pub fn new(request: Request, name: &str, done: impl FnOnce(Option<Answer>) + 'static) -> Rc<Chooser> {
        let area = gtk::Box::new(gtk::Orientation::Vertical, 0);

        let question = gtk::InfoBar::new();
        question.set_message_type(gtk::MessageType::Warning);
        let question_text = gtk::Label::new(None);
        question_text.set_xalign(0.0);
        question_text.set_line_wrap(true);
        question_text.set_line_wrap_mode(pango::WrapMode::WordChar);
        question.content_area().add(&question_text);
        let keep = gtk::Button::with_mnemonic(&tr("_Keep It"));
        let replace = gtk::Button::with_mnemonic(&tr("_Replace"));
        question.add_action_widget(&keep, gtk::ResponseType::Cancel);
        question.add_action_widget(&replace, gtk::ResponseType::Accept);
        question.show_all();
        question.set_no_show_all(true);
        question.hide();
        area.add(&question);

        let rows = gtk::Box::new(gtk::Orientation::Vertical, 6);
        rows.set_border_width(6);
        area.add(&rows);
        let line = |label: &str, widget: &gtk::Widget, expand: bool| {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let l = gtk::Label::with_mnemonic(label);
            l.set_mnemonic_widget(Some(widget));
            row.pack_start(&l, false, false, 0);
            row.pack_start(widget, expand, expand, 0);
            row
        };
        let entry = (request.kind == Kind::Save).then(|| {
            let e = gtk::Entry::new();
            e.set_text(name);
            rows.add(&line(&tr("_Name:"), e.upcast_ref(), true));
            e
        });
        let mut choices = vec![];
        if !request.choices.is_empty() {
            let flow = gtk::FlowBox::new();
            flow.set_selection_mode(gtk::SelectionMode::None);
            flow.set_column_spacing(12);
            flow.set_row_spacing(6);
            flow.set_max_children_per_line(4);
            for c in &request.choices {
                let widget: gtk::Widget = if c.options.is_empty() {
                    // (Only Arkha's own have an underscore for a key.)
                    let check = if request.hint.is_empty() { gtk::CheckButton::with_label(&c.label) } else { gtk::CheckButton::with_mnemonic(&c.label) };
                    check.set_tooltip_text(Some(&request.hint).filter(|h| !h.is_empty()).map(|h| h.as_str()));
                    check.set_active(c.selected == "true");
                    flow.add(&check);
                    check.upcast()
                } else {
                    let combo = gtk::ComboBoxText::new();
                    for (id, label) in &c.options {
                        combo.append(Some(id), label);
                    }
                    if !combo.set_active_id(Some(&c.selected)) {
                        combo.set_active(Some(0));
                    }
                    flow.add(&line(&c.label.replace('_', "__"), combo.upcast_ref(), false));
                    combo.upcast()
                };
                choices.push((c.id.clone(), widget));
            }
            // The places the choices are in take no focus of their own.
            for child in flow.children() {
                child.set_can_focus(false);
            }
            rows.add(&flow);
        }

        let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        rows.add(&bottom);
        let filters = gtk::ComboBoxText::new();
        // A long name (every extension listed) doesn't widen the window.
        for cell in filters.cells() {
            cell.set_property("ellipsize", pango::EllipsizeMode::End);
            cell.set_property("max-width-chars", 32i32);
        }
        for f in &request.filters {
            filters.append_text(&f.name);
        }
        filters.set_tooltip_text(Some(&tr("Which files are shown")));
        if let Some(a) = filters.accessible() {
            gtk::atk::prelude::AtkObjectExt::set_name(&a, &tr("Which files are shown"));
        }
        if !request.filters.is_empty() {
            let at = request.filter.as_ref().and_then(|f| request.filters.iter().position(|x| x == f)).unwrap_or(0);
            filters.set_active(Some(at as u32));
        }
        filters.set_no_show_all(true);
        filters.set_visible(!request.filters.is_empty() && !request.kind.folders());
        bottom.pack_start(&filters, false, false, 0);
        let status = gtk::Label::new(None);
        status.set_xalign(0.0);
        status.set_ellipsize(pango::EllipsizeMode::End);
        bottom.pack_start(&status, true, true, 6);
        let cancel = gtk::Button::with_mnemonic(&tr("_Cancel"));
        let accept = gtk::Button::with_mnemonic(&request.accept_text());
        accept.style_context().add_class("suggested-action");
        accept.set_can_default(true);
        // Beside each other as wide as the wider one, as in dialogs.
        let buttons = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        buttons.add_widget(&cancel);
        buttons.add_widget(&accept);
        bottom.pack_end(&accept, false, false, 0);
        bottom.pack_end(&cancel, false, false, 0);

        Rc::new(Chooser {
            request,
            area,
            status,
            name: entry,
            filters,
            accept,
            cancel,
            question,
            question_text,
            replace,
            keep,
            choices,
            taken: RefCell::default(),
            asked: RefCell::new(None),
            done: RefCell::new(Some(Box::new(done))),
        })
    }

    /// The kind of files shown now, if the program has any.
    pub fn filter(&self) -> Option<Filter> {
        match self.filters.active() {
            Some(i) => self.request.filters.get(i as usize).cloned(),
            // One without a list to choose from.
            None => self.request.filter.clone().filter(|_| self.request.filters.is_empty()),
        }
    }

    /// The name typed (as it is: spaces around it may be meant).
    pub fn typed_name(&self) -> String {
        self.name.as_ref().map(|e| e.text().to_string()).unwrap_or_default()
    }

    /// Something to know before going on, above the name: with `replacing`,
    /// whether to replace that file; else only that it can't be done.
    pub fn ask(&self, text: &str, replacing: Option<PathBuf>) {
        self.question_text.set_text(text);
        self.replace.set_visible(replacing.is_some());
        self.keep.set_label(&if replacing.is_some() { tr("_Keep It") } else { tr("_OK") });
        *self.asked.borrow_mut() = replacing;
        self.question.show();
        // A question is answered first; after a notice, the name can be
        // typed again at once.
        match &self.name {
            Some(e) if self.asked.borrow().is_none() => e.grab_focus(),
            _ => self.keep.grab_focus(),
        }
    }

    /// Takes the question away; whether there was one.
    pub fn unask(&self) -> bool {
        self.asked.borrow_mut().take();
        let shown = self.question.is_visible();
        self.question.hide();
        shown
    }

    /// Hands over the answer, None for cancelled (only the first one counts).
    pub fn finish(&self, paths: Option<Vec<PathBuf>>) {
        let done = self.done.borrow_mut().take();
        let Some(done) = done else { return };
        done(paths.map(|paths| Answer { paths, choices: self.chosen(), filter: self.filter() }));
    }

    fn chosen(&self) -> Vec<(String, String)> {
        self.choices
            .iter()
            .map(|(id, w)| {
                let value = match w.downcast_ref::<gtk::ComboBoxText>() {
                    Some(c) => c.active_id().map(|i| i.to_string()).unwrap_or_default(),
                    None => w.downcast_ref::<gtk::CheckButton>().is_some_and(|c| c.is_active()).to_string(),
                };
                (id.clone(), value)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(rules: &[(u32, &str)]) -> Filter {
        Filter::new("x".into(), rules.iter().map(|(k, r)| (*k, r.to_string())).collect())
    }

    #[test]
    fn filters_by_name() {
        let f = filter(&[(0, "*.exe"), (0, "*.[bB][aA][tT]")]);
        for n in ["a.exe", "SETUP.EXE", "Möwe ß.Exe", "x.bat", "X.BAT", ".exe"] {
            assert!(f.matches(n, "text/plain"), "{n}");
        }
        for n in ["a.exe.txt", "exe", "a.ex", "abat", ""] {
            assert!(!f.matches(n, "text/plain"), "{n}");
        }
        assert!(filter(&[(0, "*")]).matches("anything", ""));
        assert!(filter(&[(0, "a?c.[0-9]")]).matches("abc.7", "") && !filter(&[(0, "a?c.[!0-9]")]).matches("abc.7", ""));
        // Nothing in a pattern is taken for a regular expression.
        assert!(filter(&[(0, "a+(b).{1}")]).matches("a+(b).{1}", "") && !filter(&[(0, "a.c")]).matches("abc", ""));
        assert!(filter(&[(0, "[x")]).matches("[x", "") && filter(&[(0, "[]x]")]).matches("]", ""));
        assert!(filter(&[(0, "[a&&b]")]).matches("&", ""));
        assert!(filter(&[(0, "*.x")]).matches("two\nlines.x", ""));
        // Without any rule, nothing belongs to it.
        assert!(!filter(&[]).matches("a", "text/plain"));
    }

    #[test]
    fn filters_by_type() {
        assert!(filter(&[(1, "image/*")]).matches("a", "image/png") && !filter(&[(1, "image/*")]).matches("a", "text/plain"));
        assert!(filter(&[(1, "text/plain")]).matches("a", "text/plain"));
        assert!(filter(&[(1, "*/*")]).matches("a", "x/y"));
    }

    #[test]
    fn names() {
        for bad in ["", ".", "..", "a/b", "/", &"x".repeat(256)] {
            assert!(!name_ok(bad), "{bad}");
        }
        for ok in ["a", "...", " a ", "Möwe \"x\".odt", "a\nb"] {
            assert!(name_ok(ok), "{ok}");
        }
    }

    #[test]
    fn starts_and_free_names() {
        let d = std::env::temp_dir().join(format!("arkha-chooser-{}", std::process::id()));
        let sub = d.join("ein \"Ordner\" ß");
        std::fs::create_dir_all(&sub).unwrap();
        let file = sub.join("a b.txt");
        std::fs::write(&file, "x").unwrap();
        let open = Kind::Open { several: false };
        assert_eq!(starting_point(&open, Some(&sub), ""), (sub.clone(), None, String::new()));
        assert_eq!(starting_point(&open, Some(&file), ""), (sub.clone(), Some(file.clone()), String::new()));
        assert_eq!(starting_point(&open, Some(&sub.join("gone/deeper")), ""), (sub.clone(), None, String::new()));
        assert_eq!(starting_point(&open, None, "").0, glib::home_dir());
        assert_eq!(starting_point(&open, Some(Path::new("relative")), "").0, glib::home_dir());
        assert_eq!(starting_point(&Kind::Save, Some(&sub), "a b.txt"), (sub.clone(), Some(file.clone()), "a b.txt".into()));
        assert_eq!(starting_point(&Kind::Save, Some(&sub.join("new.txt")), ""), (sub.clone(), None, "new.txt".into()));
        // A name can't lead elsewhere.
        assert_eq!(starting_point(&Kind::Save, Some(&sub), "../../x").2, "x");
        assert_eq!(starting_point(&Kind::Save, Some(&sub), "..").2, "");
        let names: Vec<PathBuf> = ["a b.txt", "new", "new", "../a b.txt", ".."].iter().map(PathBuf::from).collect();
        let free = free_names(&sub, &names);
        assert!(free.iter().all(|p| p.parent() == Some(&sub) && !p.exists()), "{free:?}");
        let mut unique = free.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len(), "{free:?}");
        assert_eq!(free[1], sub.join("new"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}

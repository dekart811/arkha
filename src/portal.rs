//! The desktop portal's file chooser: programs that ask the portal for one
//! (org.freedesktop.portal.FileChooser: Firefox, GTK 4 and Flatpak programs,
//! …) get Arkha's, if it's set for that in portals.conf. The portal hands
//! their call on to the interface here.
//!
//! It's a process of its own, `arkha --file-chooser`, which D-Bus starts when
//! it's asked for and which ends a while after its last window. Arkha asks
//! it directly for its own dialogs (`ask`), whatever the portal is set to;
//! run without being installed, it starts it itself.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_ulong, c_void, CString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::rc::Rc;

use gio::prelude::*;
use glib::translate::{from_glib_full, ToGlibPtr};
use gtk::prelude::*;

use crate::chooser::{self, Answer, Choice, Filter, Kind, Request};
use crate::i18n::tr;
use crate::util;

/// The option that makes the process the file chooser's.
pub const OPTION: &str = "--file-chooser";
const NAME: &str = "org.freedesktop.impl.portal.desktop.arkha";
const PATH: &str = "/org/freedesktop/portal/desktop";
const CHOOSER: &str = "org.freedesktop.impl.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.impl.portal.Request";
const INTERFACES: &str = r#"<node>
  <interface name="org.freedesktop.impl.portal.FileChooser">
    <method name="OpenFile">
      <arg type="o" name="handle" direction="in"/><arg type="s" name="app_id" direction="in"/>
      <arg type="s" name="parent_window" direction="in"/><arg type="s" name="title" direction="in"/>
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="u" name="response" direction="out"/><arg type="a{sv}" name="results" direction="out"/>
    </method>
    <method name="SaveFile">
      <arg type="o" name="handle" direction="in"/><arg type="s" name="app_id" direction="in"/>
      <arg type="s" name="parent_window" direction="in"/><arg type="s" name="title" direction="in"/>
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="u" name="response" direction="out"/><arg type="a{sv}" name="results" direction="out"/>
    </method>
    <method name="SaveFiles">
      <arg type="o" name="handle" direction="in"/><arg type="s" name="app_id" direction="in"/>
      <arg type="s" name="parent_window" direction="in"/><arg type="s" name="title" direction="in"/>
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="u" name="response" direction="out"/><arg type="a{sv}" name="results" direction="out"/>
    </method>
  </interface>
  <interface name="org.freedesktop.impl.portal.Request">
    <method name="Close"/>
  </interface>
</node>"#;

/// An option only Arkha gives (see Request::hint).
const HINT: &str = "arkha_hint";

/// How long the process stays with nothing to do.
const IDLE_MS: u32 = 30_000;

type RawFilter = (String, Vec<(u32, String)>);
type RawChoice = (String, String, Vec<(String, String)>, String);

// ------------------------------------------------------------- the service

/// `arkha --file-chooser`: the process programs' requests come to.
pub fn serve() -> glib::ExitCode {
    chooser::set_active();
    std::thread::spawn(answer_bus);
    // Apart from Arkha itself: never handed anything of its, and not taking
    // its names (or the file managers' one, see fm1.rs) on the bus.
    let app = gtk::Application::new(Some("io.github.dekart811.Arkha.FileChooser"), gio::ApplicationFlags::NON_UNIQUE);
    app.connect_startup(|app| {
        gtk::Window::set_default_icon_name(util::app_icon());
        crate::scroll::init();
        crate::a11y::fix_defunct_states();
        app.set_inactivity_timeout(IDLE_MS);
    });
    // Nothing to show until asked; waits for that (see IDLE_MS).
    app.connect_activate(|app| drop(app.hold()));
    app.run_with_args(&["arkha"])
}

/// Takes the name on the bus and hands the calls on to the main thread: in a
/// thread of its own, from before GTK starts. Where no session manager runs
/// (xmonad, for one), GTK asks the portal something as it starts and waits for
/// the answer. The portal, if it's what started this, is waiting too: for the
/// name, and then for an answer to its first question (the properties). They
/// waited for each other, until the portal went without file choosers.
fn answer_bus() {
    let context = glib::MainContext::new();
    let _ = context.with_thread_default(|| {
        gio::bus_own_name(
            gio::BusType::Session,
            NAME,
            gio::BusNameOwnerFlags::DO_NOT_QUEUE,
            |conn, _| {
                if let Err(e) = register(&conn) {
                    glib::g_warning!("arkha", "no file chooser: {e}");
                }
            },
            |_, _| {},
            // Another one has it, or the session is over.
            |_, _| {
                glib::MainContext::default().spawn(async {
                    if let Some(app) = own_app().filter(|a| a.windows().is_empty()) {
                        app.quit();
                    }
                });
            },
        );
        glib::MainLoop::new(Some(&context), false).run();
    });
}

/// A call on its way to the main thread.
struct Handed(gio::DBusMethodInvocation);

// SAFETY: GDBus answers calls from any thread (its skeletons can even handle
// each in one of its own), and it's moved, not shared.
unsafe impl Send for Handed {}

impl Handed {
    fn take(self) -> gio::DBusMethodInvocation {
        self.0
    }
}

fn own_app() -> Option<gtk::Application> {
    gio::Application::default().and_downcast::<gtk::Application>()
}

fn register(conn: &gio::DBusConnection) -> Result<(), glib::Error> {
    let node = gio::DBusNodeInfo::for_xml(INTERFACES)?;
    let Some(iface) = node.lookup_interface(CHOOSER) else { return Ok(()) };
    // GLib calls it on this thread (answer_bus); GTK is the main one's. Those
    // that come before it has started wait there.
    conn.register_object(
        PATH,
        &iface,
        |conn, sender, _, _, method, params, invocation| {
            // (o handle, s app_id, s parent_window, s title, a{sv} options)
            let (method, sender, call) = (method.to_string(), sender.to_string(), Handed(invocation));
            // Before it's handed on: it could be taken back at once.
            let taken_back = register_request(&conn, params.child_value(0).str().unwrap_or_default());
            glib::MainContext::default().spawn(async move {
                let text = |i| params.child_value(i).str().unwrap_or_default().to_string();
                let request = read_request(&method, &text(2), &text(3), &params.child_value(4));
                if let Some(app) = own_app() {
                    open(&app, &conn, &sender, &text(0), request, taken_back, call.take());
                }
            });
        },
        |_, _, _, _, _| glib::Variant::from(()),
        |_, _, _, _, _, _| false,
    )?;
    Ok(())
}

/// The call's Request object: with it, the program can take its question back
/// (it was closed, say).
fn register_request(conn: &gio::DBusConnection, handle: &str) -> Option<gio::RegistrationId> {
    let iface = gio::DBusNodeInfo::for_xml(INTERFACES).ok()?.lookup_interface(REQUEST)?;
    conn.register_object(
        handle,
        &iface,
        |_, _, handle, _, _, _, invocation| {
            invocation.return_value(None);
            let handle = handle.to_string();
            // (After the chooser's opening, handed on earlier.)
            glib::MainContext::default().spawn(async move { close(&handle) });
        },
        |_, _, _, _, _| glib::Variant::from(()),
        |_, _, _, _, _, _| false,
    )
    .ok()
}

thread_local! {
    /// The choosers open, by their calls' handles.
    static OPEN: RefCell<HashMap<String, std::rc::Weak<crate::window::AppWindow>>> = RefCell::default();
}

/// Closes a call's chooser: the program doesn't need it any more.
fn close(handle: &str) {
    let window = OPEN.with(|o| o.borrow().get(handle).and_then(|w| w.upgrade()));
    if let Some(w) = window {
        w.take_back();
    }
}

/// Opens a chooser for a call, and answers it once something is chosen.
fn open(app: &gtk::Application, conn: &gio::DBusConnection, sender: &str, handle: &str, request: Request, taken_back: Option<gio::RegistrationId>, invocation: gio::DBusMethodInvocation) {
    // What to undo once it's answered: the Request object, and watching
    // for the caller to go.
    type Cleanup = Rc<RefCell<Vec<Box<dyn FnOnce()>>>>;
    let cleanup: Cleanup = Rc::default();
    let done = {
        let cleanup = cleanup.clone();
        move |answer: Option<Answer>| {
            let steps = std::mem::take(&mut *cleanup.borrow_mut());
            for f in steps {
                f();
            }
            invocation.return_value(Some(&results(answer.as_ref())));
        }
    };
    let window = crate::window::AppWindow::choose(app, request, done);
    OPEN.with(|o| o.borrow_mut().insert(handle.to_string(), Rc::downgrade(&window)));
    {
        let handle = handle.to_string();
        cleanup.borrow_mut().push(Box::new(move || {
            OPEN.with(|o| o.borrow_mut().remove(&handle));
        }));
    }
    if let Some(id) = taken_back {
        let conn = conn.clone();
        cleanup.borrow_mut().push(Box::new(move || {
            let _ = conn.unregister_object(id);
        }));
    }
    let watch = gio::bus_watch_name_on_connection(conn, sender, gio::BusNameWatcherFlags::NONE, |_, _, _| {}, {
        let handle = handle.to_string();
        move |_, _| close(&handle)
    });
    cleanup.borrow_mut().push(Box::new(move || gio::bus_unwatch_name(watch)));
}

/// A path as the portal sends it: bytes, up to a NUL.
fn read_path(v: &glib::Variant) -> Option<PathBuf> {
    let mut bytes = v.get::<Vec<u8>>()?;
    if let Some(end) = bytes.iter().position(|b| *b == 0) {
        bytes.truncate(end);
    }
    (!bytes.is_empty()).then(|| PathBuf::from(std::ffi::OsString::from_vec(bytes)))
}

fn read_request(method: &str, parent: &str, title: &str, options: &glib::Variant) -> Request {
    let options = glib::VariantDict::new(Some(options));
    let value = |key: &str| options.lookup_value(key, None);
    let flag = |key: &str| value(key).and_then(|v| v.get::<bool>());
    let text = |key: &str| value(key).and_then(|v| v.get::<String>()).unwrap_or_default();
    let path = |key: &str| value(key).and_then(|v| read_path(&v));
    let several = flag("multiple").unwrap_or(false);
    let kind = match method {
        "SaveFile" => Kind::Save,
        "SaveFiles" => Kind::SaveSeveral(value("files").map(|v| v.iter().filter_map(|f| read_path(&f)).collect()).unwrap_or_default()),
        _ if flag("directory").unwrap_or(false) => Kind::Folder { several },
        _ => Kind::Open { several },
    };
    let filter = |(name, rules): RawFilter| Filter::new(name, rules);
    let mut r = Request::new(kind, title);
    r.parent = parent.to_string();
    r.accept_label = text("accept_label");
    r.modal = flag("modal").unwrap_or(true);
    r.filters = value("filters").and_then(|v| v.get::<Vec<RawFilter>>()).unwrap_or_default().into_iter().map(filter).collect();
    r.filter = value("current_filter").and_then(|v| v.get::<RawFilter>()).map(filter);
    r.choices = value("choices")
        .and_then(|v| v.get::<Vec<RawChoice>>())
        .unwrap_or_default()
        .into_iter()
        .map(|(id, label, options, selected)| Choice { id, label, options, selected })
        .collect();
    r.start = path("current_file").or_else(|| path("current_folder"));
    r.name = text("current_name");
    r.hint = text(HINT);
    r
}

/// (response, results): 0 with what was chosen, or 1 for cancelled.
fn results(answer: Option<&Answer>) -> glib::Variant {
    let out = glib::VariantDict::new(None);
    if let Some(a) = answer {
        // By their paths: the portal takes file:// only, and GIO would make
        // smb:// and the like of files in GVfs's folder.
        let uris: Vec<String> = a.paths.iter().filter_map(|p| glib::filename_to_uri(p, None).ok()).map(|u| u.to_string()).collect();
        out.insert_value("uris", &uris.to_variant());
        out.insert_value("choices", &a.choices.to_variant());
        out.insert_value("writable", &true.to_variant());
        if let Some(f) = &a.filter {
            out.insert_value("current_filter", &(f.name.clone(), f.rules.clone()).to_variant());
        }
    }
    glib::Variant::tuple_from_iter([u32::from(answer.is_none()).to_variant(), out.end()])
}

// ------------------------------------------------- windows of other programs

/// A function of GDK's for X11 or Wayland only: looked up when it's needed,
/// as GDK may be built without either.
fn gdk_function(name: &str) -> Option<*mut c_void> {
    let name = CString::new(name).ok()?;
    // SAFETY: only looks the name up among the libraries loaded.
    let f = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    (!f.is_null()).then_some(f)
}

fn on_wayland(window: &gdk::Window) -> bool {
    window.type_().name() == "GdkWaylandWindow"
}

/// Whether the compositor links windows of different programs, as `what`
/// ("exporter": others over ours, "importer": ours over theirs). GDK warns
/// on standard error if asked to where it can't.
fn links_windows(window: &gdk::Window, what: &str) -> bool {
    let Some(f) = gdk_function("gdk_wayland_display_query_registry") else { return false };
    let known = |version: &str| {
        let Ok(name) = CString::new(format!("zxdg_{what}_{version}")) else { return false };
        // SAFETY: gdkwaylanddisplay.h: gboolean (GdkDisplay *, const gchar *).
        unsafe {
            let f: extern "C" fn(*mut gdk::ffi::GdkDisplay, *const c_char) -> c_int = std::mem::transmute(f);
            f(window.display().to_glib_none().0, name.as_ptr()) != 0
        }
    };
    known("v2") || known("v1")
}

fn on_x11(window: &gdk::Window) -> bool {
    window.type_().name() == "GdkX11Window"
}

/// Puts `window` over the program's window `parent`, named as the portal
/// does ("x11:" and its number in hexadecimal, or "wayland:" and a handle).
/// On X11 it's also centred there: GTK does that only for windows of its
/// own, and not every window manager does.
pub fn set_parent(dialog: &gtk::Window, parent: &str) -> bool {
    let Some(window) = &dialog.window() else { return false };
    if let Some(id) = parent.strip_prefix("x11:").filter(|_| on_x11(window)) {
        let Some(id) = c_ulong::from_str_radix(id.trim_start_matches("0x"), 16).ok().filter(|i| *i != 0) else { return false };
        let Some(f) = gdk_function("gdk_x11_window_foreign_new_for_display") else { return false };
        // SAFETY: gdkx11window.h: GdkWindow *(GdkDisplay *, Window); a new
        // reference, or NULL if there's no such window.
        let foreign: Option<gdk::Window> = unsafe {
            let f: extern "C" fn(*mut gdk::ffi::GdkDisplay, c_ulong) -> *mut gdk::ffi::GdkWindow = std::mem::transmute(f);
            from_glib_full(f(window.display().to_glib_none().0, id))
        };
        let Some(foreign) = foreign else { return false };
        window.set_transient_for(&foreign);
        let (_, x, y) = foreign.origin();
        let (width, height) = dialog.size();
        if let Some(area) = window.display().monitor_at_window(&foreign).map(|m| m.workarea()) {
            let place = |over: i32, over_size: i32, size: i32, start: i32, length: i32| (over + (over_size - size) / 2).min(start + length - size).max(start);
            dialog.set_position(gtk::WindowPosition::None);
            dialog.move_(place(x, foreign.width(), width, area.x(), area.width()), place(y, foreign.height(), height, area.y(), area.height()));
        }
        return true;
    }
    if let Some(handle) = parent.strip_prefix("wayland:").filter(|h| !h.is_empty() && on_wayland(window) && links_windows(window, "importer")) {
        let (Some(f), Ok(handle)) = (gdk_function("gdk_wayland_window_set_transient_for_exported"), CString::new(handle)) else { return false };
        // SAFETY: gdkwaylandwindow.h: gboolean (GdkWindow *, char *).
        return unsafe {
            let f: extern "C" fn(*mut gdk::ffi::GdkWindow, *const c_char) -> c_int = std::mem::transmute(f);
            f(window.to_glib_none().0, handle.as_ptr()) != 0
        };
    }
    false
}

/// `window` as the portal names it, for `then`; "" if it can't be named.
fn name_of(window: &gdk::Window, then: impl FnOnce(String) + 'static) {
    if on_x11(window) {
        if let Some(f) = gdk_function("gdk_x11_window_get_xid") {
            // SAFETY: gdkx11window.h: Window (GdkWindow *).
            let id = unsafe {
                let f: extern "C" fn(*mut gdk::ffi::GdkWindow) -> c_ulong = std::mem::transmute(f);
                f(window.to_glib_none().0)
            };
            return then(format!("x11:{id:x}"));
        }
    }
    if on_wayland(window) && links_windows(window, "exporter") {
        if let Some(f) = gdk_function("gdk_wayland_window_export_handle") {
            type Then = RefCell<Option<Box<dyn FnOnce(String)>>>;
            extern "C" fn exported(_: *mut gdk::ffi::GdkWindow, handle: *const c_char, data: *mut c_void) {
                // SAFETY: `data` is the box below, there until `gone`.
                let (then, handle) = unsafe { (&*(data as *const Then), std::ffi::CStr::from_ptr(handle)) };
                let then = then.borrow_mut().take();
                if let Some(then) = then {
                    then(format!("wayland:{}", handle.to_string_lossy()));
                }
            }
            extern "C" fn gone(data: *mut c_void) {
                // SAFETY: made by Box::into_raw below; GDK calls this once.
                drop(unsafe { Box::from_raw(data as *mut Then) });
            }
            let data: *mut Then = Box::into_raw(Box::new(RefCell::new(Some(Box::new(then)))));
            type Exported = extern "C" fn(*mut gdk::ffi::GdkWindow, *const c_char, *mut c_void);
            // SAFETY: gdkwaylandwindow.h: gboolean (GdkWindow *,
            // GdkWaylandWindowExported, gpointer, GDestroyNotify).
            let ok = unsafe {
                let f: extern "C" fn(*mut gdk::ffi::GdkWindow, Exported, *mut c_void, extern "C" fn(*mut c_void)) -> c_int = std::mem::transmute(f);
                f(window.to_glib_none().0, exported, data as *mut c_void, gone) != 0
            };
            if !ok {
                // Not taken on (the compositor can't, or it's exported
                // already): GDK leaves the box to us.
                // SAFETY: as in `gone`.
                let then = unsafe { Box::from_raw(data) }.take();
                if let Some(then) = then {
                    then(String::new());
                }
            }
            return;
        }
    }
    then(String::new());
}

/// Ends what name_of() began on Wayland.
fn unname(window: &gdk::Window) {
    if on_wayland(window) && links_windows(window, "exporter") {
        if let Some(f) = gdk_function("gdk_wayland_window_unexport_handle") {
            // SAFETY: gdkwaylandwindow.h: void (GdkWindow *).
            unsafe {
                let f: extern "C" fn(*mut gdk::ffi::GdkWindow) = std::mem::transmute(f);
                f(window.to_glib_none().0);
            }
        }
    }
}

// --------------------------------------------------------- Arkha's own asks

/// This program, to start it again. After an update of Arkha the one
/// running is gone from the disk: the new one in its place then.
pub fn own_program() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    if exe.exists() {
        return Ok(exe);
    }
    let name = exe.as_os_str().as_bytes();
    let replaced = PathBuf::from(std::ffi::OsStr::from_bytes(name.strip_suffix(b" (deleted)").unwrap_or(name)));
    if replaced.exists() { Ok(replaced) } else { Err(std::io::ErrorKind::NotFound.into()) }
}

thread_local! {
    /// The windows with a chooser open: each has one at a time.
    static ASKING: RefCell<Vec<gtk::Window>> = const { RefCell::new(vec![]) };
}

/// Opens a file chooser over `parent`; `done` gets the answer, unless it's
/// cancelled.
pub fn ask(parent: &gtk::Window, mut request: Request, done: impl FnOnce(Answer) + 'static) {
    if ASKING.with(|a| a.borrow().contains(parent)) {
        return;
    }
    ASKING.with(|a| a.borrow_mut().push(parent.clone()));
    let parent = parent.clone();
    let go = move |name: String| {
        request.parent = name;
        glib::MainContext::default().spawn_local(async move {
            let answer = call(&parent, &request).await;
            if let Some(w) = parent.window() {
                unname(&w);
            }
            ASKING.with(|a| a.borrow_mut().retain(|w| *w != parent));
            match answer {
                Ok(Some(a)) => done(a),
                Ok(None) => {}
                Err(e) => util::error_dialog(Some(&parent), &tr("Could not open the file chooser"), &e),
            }
        });
    };
    let named = ASKING.with(|a| a.borrow().last().and_then(|w| w.window()));
    match named {
        Some(w) => name_of(&w, go),
        None => go(String::new()),
    }
}

async fn call(parent: &gtk::Window, r: &Request) -> Result<Option<Answer>, String> {
    let said = |e: glib::Error| e.message().to_string();
    let conn = gio::bus_get_future(gio::BusType::Session).await.map_err(said)?;
    start_service(&conn).await?;

    thread_local! { static COUNT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) } }
    let n = COUNT.with(|c| c.replace(c.get() + 1));
    let handle = format!("{PATH}/request/arkha/{}_{n}", std::process::id());
    let path = |p: &std::path::Path| {
        let mut bytes = p.as_os_str().as_bytes().to_vec();
        bytes.push(0);
        bytes.to_variant()
    };
    let raw = |f: &Filter| (f.name.clone(), f.rules.clone());
    let mut options: HashMap<String, glib::Variant> = HashMap::new();
    let mut set = |key: &str, v: glib::Variant| {
        options.insert(key.to_string(), v);
    };
    let method = match &r.kind {
        Kind::Save => "SaveFile",
        Kind::SaveSeveral(names) => {
            set("files", glib::Variant::array_from_iter::<Vec<u8>>(names.iter().map(|n| path(n))));
            "SaveFiles"
        }
        Kind::Folder { .. } => {
            set("directory", true.to_variant());
            "OpenFile"
        }
        Kind::Open { .. } => "OpenFile",
    };
    set("multiple", r.kind.several().to_variant());
    set("modal", r.modal.to_variant());
    if !r.accept_label.is_empty() {
        set("accept_label", r.accept_label.to_variant());
    }
    if !r.filters.is_empty() {
        set("filters", r.filters.iter().map(raw).collect::<Vec<RawFilter>>().to_variant());
    }
    if let Some(f) = &r.filter {
        set("current_filter", raw(f).to_variant());
    }
    if !r.choices.is_empty() {
        let choices: Vec<RawChoice> = r.choices.iter().map(|c| (c.id.clone(), c.label.clone(), c.options.clone(), c.selected.clone())).collect();
        set("choices", choices.to_variant());
    }
    if !r.hint.is_empty() {
        set(HINT, r.hint.to_variant());
    }
    if let Some(p) = &r.start {
        // (Whether it's a folder or a file is found out there.)
        set("current_file", path(p));
    }
    if !r.name.is_empty() {
        set("current_name", r.name.to_variant());
    }
    let object = glib::variant::ObjectPath::try_from(handle.clone()).map_err(|e| e.to_string())?;
    let params = (object, "", r.parent.as_str(), r.title.as_str(), options).to_variant();

    // The window it's for closes: so does the chooser.
    let gone = {
        let (conn, handle) = (conn.clone(), handle.clone());
        parent.connect_destroy(move |_| {
            conn.call(Some(NAME), &handle, REQUEST, "Close", None, None, gio::DBusCallFlags::NO_AUTO_START, -1, gio::Cancellable::NONE, |_| {});
        })
    };
    // As long as it takes: i32::MAX is no limit.
    let reply = conn.call_future(Some(NAME), PATH, CHOOSER, method, Some(&params), None, gio::DBusCallFlags::NONE, i32::MAX).await;
    parent.disconnect(gone);
    let reply = reply.map_err(said)?;
    if reply.child_value(0).get::<u32>() != Some(0) {
        return Ok(None);
    }
    let results = glib::VariantDict::new(Some(&reply.child_value(1)));
    let value = |key: &str| results.lookup_value(key, None);
    let paths = value("uris").and_then(|v| v.get::<Vec<String>>()).unwrap_or_default();
    Ok(Some(Answer {
        paths: paths.iter().filter_map(|u| glib::filename_from_uri(u).ok()).map(|(p, _)| p).collect(),
        choices: value("choices").and_then(|v| v.get::<Vec<(String, String)>>()).unwrap_or_default(),
        filter: value("current_filter").and_then(|v| v.get::<RawFilter>()).map(|(n, r)| Filter::new(n, r)),
    }))
}

/// Has the chooser's process running: started by D-Bus, or if it doesn't
/// know it (Arkha isn't installed), by us.
async fn start_service(conn: &gio::DBusConnection) -> Result<(), String> {
    let bus = |method: &'static str, params: glib::Variant| {
        conn.call_future(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", "org.freedesktop.DBus", method, Some(&params), None, gio::DBusCallFlags::NONE, -1)
    };
    let running = || async { bus("NameHasOwner", (NAME,).to_variant()).await.ok().and_then(|v| v.child_value(0).get::<bool>()).unwrap_or(false) };
    if running().await || bus("StartServiceByName", (NAME, 0u32).to_variant()).await.is_ok() {
        return Ok(());
    }
    let program = own_program().map_err(|e| e.to_string())?;
    util::spawn_in_dir(&[program.into_os_string(), OPTION.into()], None)?;
    for _ in 0..200 {
        glib::timeout_future(std::time::Duration::from_millis(50)).await;
        if running().await {
            return Ok(());
        }
    }
    Err(tr("It didn’t start."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interfaces_parse() {
        let node = gio::DBusNodeInfo::for_xml(INTERFACES).unwrap();
        let iface = node.lookup_interface(CHOOSER).unwrap();
        for m in ["OpenFile", "SaveFile", "SaveFiles"] {
            assert!(iface.lookup_method(m).is_some());
        }
        assert!(node.lookup_interface(REQUEST).unwrap().lookup_method("Close").is_some());
    }

    #[test]
    fn requests_read() {
        let mut o: HashMap<String, glib::Variant> = HashMap::new();
        o.insert("multiple".into(), true.to_variant());
        o.insert("current_folder".into(), b"/tmp/\xff x\0".to_vec().to_variant());
        o.insert("filters".into(), vec![("A".to_string(), vec![(0u32, "*.a".to_string())]), ("B".to_string(), vec![(1, "image/png".to_string())])].to_variant());
        o.insert("current_filter".into(), ("B".to_string(), vec![(1u32, "image/png".to_string())]).to_variant());
        o.insert("choices".into(), vec![("enc".to_string(), "Encoding".to_string(), vec![("u".to_string(), "UTF-8".to_string())], "u".to_string())].to_variant());
        // Wrong types are left out, not a crash.
        o.insert("current_name".into(), 5u32.to_variant());
        let r = read_request("OpenFile", "x11:5", "T", &o.to_variant());
        assert_eq!(r.kind, Kind::Open { several: true });
        assert_eq!(r.start.unwrap().as_os_str().as_bytes(), b"/tmp/\xff x");
        assert_eq!((r.filters.len(), r.filter.as_ref() == Some(&r.filters[1])), (2, true));
        assert_eq!((r.choices[0].id.as_str(), r.name.as_str(), r.modal), ("enc", "", true));
        let files = HashMap::from([("files".to_string(), vec![b"a\0".to_vec(), b"b c\0".to_vec()].to_variant())]);
        assert_eq!(read_request("SaveFiles", "", "", &files.to_variant()).kind, Kind::SaveSeveral(vec!["a".into(), "b c".into()]));
        let dir = HashMap::from([("directory".to_string(), true.to_variant())]);
        assert_eq!(read_request("OpenFile", "", "", &dir.to_variant()).kind, Kind::Folder { several: false });
    }

    #[test]
    fn answers_written() {
        assert_eq!(results(None).type_().as_str(), "(ua{sv})");
        assert_eq!(results(None).child_value(0).get::<u32>(), Some(1));
        let v = results(Some(&Answer { paths: vec!["/a/ö \"x\".txt".into()], choices: vec![], filter: None }));
        let d = glib::VariantDict::new(Some(&v.child_value(1)));
        assert_eq!(d.lookup_value("uris", None).unwrap().get::<Vec<String>>().unwrap(), ["file:///a/%C3%B6%20%22x%22.txt"]);
        assert_eq!(d.lookup_value("choices", None).unwrap().type_().as_str(), "a(ss)");
    }
}

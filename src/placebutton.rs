//! A button showing a folder or a picture that opens Arkha's file chooser to
//! pick another one (GTK's own would open GTK's).

use std::cell::{Cell, RefCell};

use gtk::prelude::*;
use gtk::subclass::prelude::*;

use crate::chooser::{Filter, Kind, Request};
use crate::i18n::tr;
use crate::util;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct PlaceButton {
        pub uri: RefCell<String>,
        pub title: RefCell<String>,
        pub pictures: Cell<bool>,
        pub icon: gtk::Image,
        pub label: gtk::Label,
        #[allow(clippy::type_complexity)]
        pub picked: RefCell<Option<std::rc::Rc<dyn Fn(&str)>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PlaceButton {
        const NAME: &'static str = "ArkhaPlaceButton";
        type Type = super::PlaceButton;
        type ParentType = gtk::Button;
    }

    impl ObjectImpl for PlaceButton {}
    impl WidgetImpl for PlaceButton {}
    impl ContainerImpl for PlaceButton {}
    impl BinImpl for PlaceButton {}
    impl ButtonImpl for PlaceButton {
        fn clicked(&self) {
            self.obj().choose();
        }
    }
}

glib::wrapper! {
    pub struct PlaceButton(ObjectSubclass<imp::PlaceButton>)
        @extends gtk::Button, gtk::Bin, gtk::Container, gtk::Widget;
}

impl PlaceButton {
    /// `title` is the chooser's; `uri` may be empty (nothing picked yet).
    pub fn new(title: &str, pictures: bool, uri: &str) -> PlaceButton {
        let b: PlaceButton = glib::Object::new();
        let i = b.imp();
        i.title.replace(title.to_string());
        i.pictures.set(pictures);
        i.label.set_xalign(0.0);
        i.label.set_ellipsize(pango::EllipsizeMode::Middle);
        // (As wide as GTK's, whatever the name: Preferences gets no wider.)
        i.label.set_width_chars(9);
        i.label.set_max_width_chars(9);
        let bx = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        bx.pack_start(&i.icon, false, false, 0);
        bx.pack_start(&i.label, true, true, 0);
        bx.pack_start(&gtk::Image::from_icon_name(Some("document-open-symbolic"), gtk::IconSize::Menu), false, false, 0);
        bx.show_all();
        b.add(&bx);
        b.set_uri(uri);
        b
    }

    pub fn uri(&self) -> String {
        self.imp().uri.borrow().clone()
    }

    pub fn set_uri(&self, uri: &str) {
        let i = self.imp();
        i.uri.replace(uri.to_string());
        let icon = if i.pictures.get() { "image-x-generic-symbolic" } else { "folder-symbolic" };
        i.icon.set_from_icon_name(Some(icon), gtk::IconSize::Menu);
        if uri.is_empty() {
            i.label.set_text(&tr("(None)"));
            self.set_tooltip_text(None);
            return;
        }
        let f = gio::File::for_uri(uri);
        // (By its path only: asking for it could wait for a server.)
        let name = match f.basename() {
            _ if f.equal(&util::home_file()) => tr("Home"),
            _ if uri == "file:///" => tr("File System"),
            Some(n) if n.as_os_str() != "/" => n.to_string_lossy().to_string(),
            _ => uri.to_string(),
        };
        i.label.set_text(&util::visible_controls(&name));
        self.set_tooltip_text(Some(&f.parse_name()));
    }

    /// `f` gets the location once one is picked.
    pub fn connect_picked(&self, f: impl Fn(&str) + 'static) {
        self.imp().picked.replace(Some(std::rc::Rc::new(f)));
    }

    fn choose(&self) {
        let Some(win) = self.toplevel().and_downcast::<gtk::Window>() else { return };
        let i = self.imp();
        let kind = if i.pictures.get() { Kind::Open { several: false } } else { Kind::Folder { several: false } };
        let mut r = Request::new(kind, &i.title.borrow());
        if i.pictures.get() {
            r.filters = vec![images()];
        }
        r.start = Some(self.uri()).filter(|u| !u.is_empty()).and_then(|u| gio::File::for_uri(&u).path());
        let b = self.downgrade();
        crate::portal::ask(&win, r, move |answer| {
            let (Some(b), Some(p)) = (b.upgrade(), answer.paths.first()) else { return };
            let uri = gio::File::for_path(p).uri().to_string();
            b.set_uri(&uri);
            let picked = b.imp().picked.borrow().clone();
            if let Some(f) = picked {
                f(&uri);
            }
        });
    }
}

/// The pictures that can be shown.
pub fn images() -> Filter {
    let types = gdk_pixbuf::Pixbuf::formats().into_iter().flat_map(|f| f.mime_types());
    Filter::new(tr("Images"), types.map(|t| (1, t.to_string())).collect())
}

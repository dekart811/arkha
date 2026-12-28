//! The switch in Preferences: whether programs that ask the desktop portal
//! for a file chooser get Arkha's (portal.rs). The portal's settings say so,
//! portals.conf(5): in the user's own folder, a file of the same name as the
//! one now in force, as versions up to 1.20 read only the first they find.

use std::path::{Path, PathBuf};

use gio::prelude::*;
use glib::KeyFile;

const DIR: &str = "xdg-desktop-portal";
const GROUP: &str = "preferred";
const KEY: &str = "org.freedesktop.impl.portal.FileChooser";
const US: &str = "arkha";
/// What the portal takes if nothing is set.
const FALLBACK: &str = "gtk";

fn parse(text: &str) -> KeyFile {
    let kf = KeyFile::new();
    // (One that can't be read counts as empty, as for the portal.)
    let _ = kf.load_from_data(text, glib::KeyFileFlags::KEEP_COMMENTS | glib::KeyFileFlags::KEEP_TRANSLATIONS);
    kf
}

fn list(kf: &KeyFile, key: &str) -> Option<Vec<String>> {
    let l = kf.string_list(GROUP, key).ok()?;
    Some(l.iter().map(|s| s.to_string()).filter(|s| !s.is_empty()).collect())
}

/// The programs asked for file choosers with this file in force, if it says.
fn choosers(kf: &KeyFile) -> Option<Vec<String>> {
    list(kf, KEY).or_else(|| list(kf, "default"))
}

fn set_list(kf: &KeyFile, l: &[String]) {
    kf.set_string(GROUP, KEY, &l.iter().map(|s| format!("{s};")).collect::<String>());
}

/// The user's file with Arkha as the file chooser or not, from what's in it
/// (None: there's none) and in the system's of that name. None: no file.
fn switched(on: bool, user: Option<&str>, system: Option<&str>) -> Option<String> {
    let kf = parse(user.or(system).unwrap_or_default());
    let unset = || vec![FALLBACK.to_string()];
    if on {
        // The one before stays as the second choice, should Arkha go.
        let mut l = choosers(&kf).unwrap_or_else(unset);
        l.retain(|p| p != US && p != "none");
        l.insert(0, US.into());
        set_list(&kf, &l);
        return Some(kf.to_data().to_string());
    }
    let user = user?;
    let system = system.map(parse);
    if let Some(mut l) = list(&kf, KEY).filter(|l| l.iter().any(|p| p == US)) {
        l.retain(|p| p != US);
        let default = list(&kf, "default");
        let mut plain = default.clone().unwrap_or_else(unset);
        plain.retain(|p| p != "none");
        let by_system = system.as_ref().is_some_and(|s| list(s, KEY).is_some());
        if l == plain && !by_system {
            let _ = kf.remove_key(GROUP, KEY);
        } else if l.is_empty() {
            set_list(&kf, &["none".into()]);
        } else {
            set_list(&kf, &l);
        }
    } else {
        return Some(user.to_string());
    }
    let same = system.is_some_and(|s| s.to_data() == kf.to_data());
    let empty = kf.groups().iter().all(|g| kf.keys(g.as_str()).map_or(true, |k| k.is_empty()));
    (!same && !empty).then(|| kf.to_data().to_string())
}

/// The file in force in `dir` for these desktops, by name.
fn name_in(dir: &Path, desktops: &[String]) -> Option<String> {
    let names = desktops.iter().map(|d| format!("{d}-portals.conf")).chain(["portals.conf".to_string()]);
    names.into_iter().find(|n| std::fs::read_to_string(dir.join(n)).is_ok_and(|t| parse(&t).keys(GROUP).is_ok_and(|k| !k.is_empty())))
}

fn desktops() -> Vec<String> {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().split(':').filter(|d| !d.is_empty()).map(|d| d.to_lowercase()).collect()
}

fn user_dir() -> PathBuf {
    glib::user_config_dir().join(DIR)
}

/// The other places it's looked for, in the portal's order.
fn system_dirs() -> Vec<PathBuf> {
    let mut dirs = glib::system_config_dirs();
    dirs.push("/etc".into());
    dirs.push(glib::user_data_dir());
    dirs.extend(glib::system_data_dirs());
    dirs.push("/usr/share".into());
    dirs.into_iter().map(|d| d.join(DIR)).collect()
}

/// Whether the portal knows Arkha: its packages and install.sh say so in a
/// file there.
pub fn installed() -> bool {
    let mut dirs = vec![glib::user_data_dir()];
    dirs.extend(glib::system_data_dirs());
    dirs.push("/usr/share".into());
    dirs.iter().any(|d| d.join(DIR).join("portals/arkha.portal").exists())
}

pub fn is_on() -> bool {
    let desktops = desktops();
    let first = [user_dir()].into_iter().chain(system_dirs()).find_map(|d| {
        let kf = parse(&std::fs::read_to_string(d.join(name_in(&d, &desktops)?)).ok()?);
        choosers(&kf)
    });
    first.is_some_and(|l| l.first().is_some_and(|p| p == US))
}

pub fn set(on: bool) -> std::io::Result<()> {
    if on != is_on() {
        let desktops = desktops();
        let dir = user_dir();
        let system = system_dirs().into_iter().find_map(|d| name_in(&d, &desktops).map(|n| (d, n)));
        let name = name_in(&dir, &desktops).or_else(|| system.as_ref().map(|s| s.1.clone())).unwrap_or_else(|| "portals.conf".into());
        let system = system.filter(|s| s.1 == name).and_then(|(d, n)| std::fs::read_to_string(d.join(n)).ok());
        // (Where a link leads, if it's kept somewhere else.)
        let link = dir.join(&name);
        let file = link.canonicalize().unwrap_or_else(|_| link.clone());
        let user = match std::fs::read_to_string(&file) {
            Ok(t) => Some(t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        match switched(on, user.as_deref(), system.as_deref()) {
            Some(text) => {
                std::fs::create_dir_all(&dir)?;
                std::fs::write(&file, text)?;
            }
            None if user.is_some() && file == link => std::fs::remove_file(&file)?,
            None if user.is_some() => std::fs::write(&file, "")?,
            None => {}
        }
    }
    // The portal reads them as it starts. (Without systemd: at the next login.)
    if let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        bus.call(
            Some("org.freedesktop.systemd1"),
            "/org/freedesktop/systemd1",
            "org.freedesktop.systemd1.Manager",
            "TryRestartUnit",
            Some(&("xdg-desktop-portal.service", "replace").to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            -1,
            gio::Cancellable::NONE,
            |_| {},
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CINNAMON: &str = "[preferred]\ndefault=xapp;gtk;\norg.freedesktop.impl.portal.Secret=gnome-keyring;\n";

    fn on(user: Option<&str>, system: Option<&str>) -> (Vec<String>, String) {
        let t = switched(true, user, system).unwrap();
        (choosers(&parse(&t)).unwrap(), t)
    }

    #[test]
    fn on_and_off_again() {
        // Nothing set anywhere.
        let (l, t) = on(None, None);
        assert_eq!(l, ["arkha", "gtk"]);
        assert_eq!(switched(false, Some(&t), None), None);
        // Only the system's: the rest of it is kept.
        let (l, t) = on(None, Some(CINNAMON));
        assert_eq!(l, ["arkha", "xapp", "gtk"]);
        assert!(t.contains("default=xapp;gtk;") && t.contains("Secret=gnome-keyring;"));
        assert_eq!(switched(false, Some(&t), Some(CINNAMON)), None);
        // The user's own, with a comment and a chooser set.
        let own = "# mine\n[preferred]\ndefault=kde\norg.freedesktop.impl.portal.FileChooser=lxqt;\n";
        let (l, t) = on(Some(own), Some(CINNAMON));
        assert_eq!(l, ["arkha", "lxqt"]);
        let back = switched(false, Some(&t), Some(CINNAMON)).unwrap();
        assert!(back.contains("# mine") && back.contains("default=kde"));
        assert_eq!(choosers(&parse(&back)).unwrap(), ["lxqt"]);
        // Turned on twice: once in the list.
        assert_eq!(on(Some(&t), None).0, ["arkha", "lxqt"]);
    }

    #[test]
    fn none_and_the_systems_own() {
        // Switched off altogether before, for choosers or for everything.
        let none = "[preferred]\norg.freedesktop.impl.portal.FileChooser=none\n";
        let (l, t) = on(Some(none), None);
        assert_eq!(l, ["arkha"]);
        assert_eq!(choosers(&parse(&switched(false, Some(&t), None).unwrap())).unwrap(), ["none"]);
        let (_, t) = on(Some("[preferred]\ndefault=none\n"), None);
        assert_eq!(switched(false, Some(&t), None).unwrap().trim(), "[preferred]\ndefault=none");
        // The system's file sets a chooser that's its default too.
        let sys = "[preferred]\ndefault=kde;\norg.freedesktop.impl.portal.FileChooser=kde;\n";
        let (_, t) = on(None, Some(sys));
        assert_eq!(switched(false, Some(&t), Some(sys)), None);
        // Not ours: left as it is.
        assert_eq!(switched(false, Some("[preferred]\ndefault=gtk\n"), None).as_deref(), Some("[preferred]\ndefault=gtk\n"));
        assert_eq!(switched(false, None, Some(CINNAMON)), None);
    }
}

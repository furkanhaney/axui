//! The running host's installed application catalogue and open requests.
//! Descriptors come from the host's registrations, never a second app list.
use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    pub id: String,
    pub name: String,
    pub settings_app: String,
    pub version: String,
    /// What it keeps, for a page that shows a person their storage.
    #[cfg(feature = "app")]
    pub holdings: Option<super::store::Holdings>,
}

#[derive(Default)]
struct Catalogue {
    apps: Vec<Application>,
    request: Option<String>,
    args: Vec<std::ffi::OsString>,
}
thread_local! { static CATALOGUE: RefCell<Catalogue> = RefCell::default(); }

pub fn install(apps: Vec<Application>) {
    CATALOGUE.with(|c| {
        *c.borrow_mut() = Catalogue {
            apps,
            request: None,
            args: Vec::new(),
        }
    });
}

/// The applications on offer: installed and not switched off
/// ([`enabled`](super::enabled)).
pub fn applications() -> Vec<Application> {
    CATALOGUE
        .with(|c| c.borrow().apps.clone())
        .into_iter()
        .filter(|a| offered(&a.id))
        .collect()
}

/// Whether app `id` is switched on. Off the desktop there is no shared list.
fn offered(id: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    return super::enabled::is_enabled(id);
    #[cfg(target_arch = "wasm32")]
    {
        let _ = id;
        true
    }
}

pub fn open(id: &str) -> bool {
    open_with(id, Vec::new())
}

/// Ask the host to bring app `id` forward and hand it `args` (a path to open,
/// say) through [`KitApp::open_args`](crate::app::runtime::KitApp::open_args).
/// `false` when no host carries that app: running alone, there is none.
pub fn open_with(id: &str, args: Vec<std::ffi::OsString>) -> bool {
    CATALOGUE.with(|c| {
        let mut c = c.borrow_mut();
        if c.apps.iter().any(|a| a.id == id) && offered(id) {
            c.request = Some(id.to_owned());
            c.args = args;
            true
        } else {
            false
        }
    })
}

/// Whether a host carries app `id`, switched on, so an "Open in…" command can work.
pub fn can_open(id: &str) -> bool {
    CATALOGUE.with(|c| c.borrow().apps.iter().any(|a| a.id == id)) && offered(id)
}

pub fn take_request() -> Option<String> {
    take_open().map(|(id, _)| id)
}

/// The pending request and its arguments.
pub fn take_open() -> Option<(String, Vec<std::ffi::OsString>)> {
    CATALOGUE.with(|c| {
        let mut c = c.borrow_mut();
        let id = c.request.take()?;
        Some((id, std::mem::take(&mut c.args)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_request_carries_its_arguments_once() {
        install(vec![Application {
            id: "edit".into(),
            name: "Edit".into(),
            settings_app: String::new(),
            version: "1".into(),
            #[cfg(feature = "app")]
            holdings: None,
        }]);
        assert!(can_open("edit"));
        assert!(!can_open("files"));
        assert!(!open_with("files", vec!["/x".into()]));
        assert!(open_with("edit", vec!["/x/a.md".into()]));
        assert_eq!(take_open(), Some(("edit".into(), vec!["/x/a.md".into()])));
        assert_eq!(take_open(), None);
    }
}

//! The running host's installed application catalogue and open requests.
//! Descriptors come from the host's registrations, never a second app list.
use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    pub id: String,
    pub name: String,
    pub settings_app: String,
    pub version: String,
}

#[derive(Default)]
struct Catalogue {
    apps: Vec<Application>,
    request: Option<String>,
}
thread_local! { static CATALOGUE: RefCell<Catalogue> = RefCell::default(); }

pub fn install(apps: Vec<Application>) {
    CATALOGUE.with(|c| {
        *c.borrow_mut() = Catalogue {
            apps,
            request: None,
        }
    });
}

pub fn applications() -> Vec<Application> {
    CATALOGUE.with(|c| c.borrow().apps.clone())
}

pub fn open(id: &str) -> bool {
    CATALOGUE.with(|c| {
        let mut c = c.borrow_mut();
        if c.apps.iter().any(|a| a.id == id) {
            c.request = Some(id.to_owned());
            true
        } else {
            false
        }
    })
}

pub fn take_request() -> Option<String> {
    CATALOGUE.with(|c| c.borrow_mut().request.take())
}

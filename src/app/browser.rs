//! What a browser's page gives an app: values that outlast the page, and a lock so
//! that of two tabs only one writes.
use super::store::{Barred, Keys};
use std::cell::{Cell, RefCell};
use std::io;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::js_sys::{Function, Object, Promise, Reflect};
use wasm_bindgen_futures::JsFuture;

/// The page's `localStorage`.
pub struct Local;

fn local() -> io::Result<web_sys::Storage> {
    let window = web_sys::window().ok_or(io::ErrorKind::Unsupported)?;
    match window.local_storage() {
        Ok(Some(storage)) => Ok(storage),
        Ok(None) => Err(io::ErrorKind::Unsupported.into()),
        Err(why) => Err(said(&why)),
    }
}

/// What the browser said, which for a full one is `QuotaExceededError`.
fn said(why: &JsValue) -> io::Error {
    let word = |key: &str| Reflect::get(why, &key.into()).ok()?.as_string();
    if word("name").is_some_and(|name| name.contains("Quota") || name.contains("QUOTA")) {
        return io::ErrorKind::QuotaExceeded.into();
    }
    io::Error::other(word("message").unwrap_or_else(|| format!("{why:?}")))
}

impl Keys for Local {
    fn get(&self, key: &str) -> io::Result<Option<String>> {
        local()?.get_item(key).map_err(|why| said(&why))
    }
    fn set(&self, key: &str, value: &str) -> io::Result<()> {
        local()?.set_item(key, value).map_err(|why| said(&why))
    }
    fn remove(&self, key: &str) -> io::Result<()> {
        local()?.remove_item(key).map_err(|why| said(&why))
    }
}

thread_local! {
    /// Why this page only reads, if it does. Until it has the lock, it does.
    static BARRED: RefCell<Option<Barred>> = const { RefCell::new(Some(Barred::InUse)) };
    /// Something could not be saved, so leaving the page would lose it.
    static UNSAVED: Cell<bool> = const { Cell::new(false) };
}

pub fn barred() -> Option<Barred> {
    BARRED.with(|barred| barred.borrow().clone())
}

/// Has the browser ask before the page goes away, while `on`.
pub fn ask_before_leaving(on: bool) {
    UNSAVED.with(|unsaved| unsaved.set(on));
}

/// Takes the right to write what `name` keeps, for as long as this page is open. The
/// browser gives it back however the page ends.
pub async fn take(name: &str) {
    let lock = format!("axui/{name}");
    let mut barred = Some(Barred::InUse);
    // A page that is being reloaded may take a moment to let go.
    for _ in 0..10 {
        match attempt(&lock).await {
            Ok(true) => barred = None,
            Ok(false) => {
                pause(50).await;
                continue;
            }
            Err(why) => barred = Some(Barred::Trouble(said(&why).to_string())),
        }
        break;
    }
    BARRED.with(|now| *now.borrow_mut() = barred);
    let leaving = Closure::<dyn Fn(web_sys::Event)>::new(|event: web_sys::Event| {
        if UNSAVED.with(Cell::get) {
            event.prevent_default();
        }
    });
    if let Some(window) = web_sys::window() {
        window.set_onbeforeunload(Some(leaving.as_ref().unchecked_ref()));
    }
    // It is for as long as the page is.
    leaving.forget();
}

async fn pause(ms: i32) {
    let wait = Promise::new(&mut |done, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
        }
    });
    let _ = JsFuture::from(wait).await;
}

/// Whether the lock is ours now. An error is a browser that gives none, as to a page
/// that came neither over https nor from this computer.
async fn attempt(lock: &str) -> Result<bool, JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let locks = Reflect::get(&window.navigator(), &"locks".into())?;
    if locks.is_undefined() {
        return Err(
            Object::from(JsValue::from(wasm_bindgen_futures::js_sys::Error::new(
                "the page needs https to keep anything",
            )))
            .into(),
        );
    }
    let request: Function = Reflect::get(&locks, &"request".into())?.dyn_into()?;
    let options = Object::new();
    Reflect::set(&options, &"ifAvailable".into(), &true.into())?;
    let answer = Promise::new(&mut |tell, refuse| {
        // The lock is held until the promise this answers with is kept: never.
        let given = Closure::once_into_js(move |lock: JsValue| -> JsValue {
            let ours = !lock.is_null();
            let _ = tell.call1(&JsValue::NULL, &ours.into());
            match ours {
                true => Promise::new(&mut |_, _| {}).into(),
                false => JsValue::UNDEFINED,
            }
        });
        let asked = request.call3(&locks, &lock.into(), &options, &given);
        let failed = asked.and_then(|asked| {
            let catch: Function = Reflect::get(&asked, &"catch".into())?.dyn_into()?;
            catch.call1(&asked, &refuse)
        });
        if let Err(why) = failed {
            let _ = refuse.call1(&JsValue::NULL, &why);
        }
    });
    Ok(JsFuture::from(answer).await?.is_truthy())
}

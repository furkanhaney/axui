//! A store in a browser's page.
//!
//! It is in the page's `localStorage`: small, about five megabytes for a whole
//! site, but it answers at once, so what it says is saved is saved. Each document
//! is one value, which the browser replaces whole. Large files have no place here.
use super::{Backing, Readable};
use std::io;

/// Values by their keys, as a browser keeps them.
pub trait Keys: Send + Sync {
    fn get(&self, key: &str) -> io::Result<Option<String>>;
    fn set(&self, key: &str, value: &str) -> io::Result<()>;
    fn remove(&self, key: &str) -> io::Result<()>;
}

pub struct Paged<K> {
    keys: K,
    /// The store's name, which sets its keys apart from other apps' on this site.
    name: String,
}

impl<K: Keys> Paged<K> {
    pub fn new(keys: K, name: &str) -> Self {
        let name = name.to_owned();
        Self { keys, name }
    }
    fn now(&self, name: &str) -> String {
        format!("axui/{}/{name}", self.name)
    }
    fn before(&self, name: &str) -> String {
        format!("axui-backup/{}/{name}", self.name)
    }
    fn bytes(&self, key: &str) -> io::Result<Option<Vec<u8>>> {
        self.keys.get(key)?.map(|value| plain(&value)).transpose()
    }
}

impl<K: Keys> Backing for Paged<K> {
    fn read(&self, name: &str, _: Readable) -> io::Result<Option<Vec<u8>>> {
        self.bytes(&self.now(name))
    }
    fn backup(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.bytes(&self.before(name))
    }
    fn write(&self, name: &str, bytes: &[u8], readable: Readable) -> io::Result<()> {
        let key = self.now(name);
        if let Some(old) = self.keys.get(&key)? {
            if plain(&old).is_ok_and(|bytes| readable(&bytes)) {
                self.keys.set(&self.before(name), &old)?;
            }
        }
        self.keys.set(&key, &worded(bytes))
    }
    fn append(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let key = self.now(name);
        let mut all = self.bytes(&key)?.unwrap_or_default();
        all.extend_from_slice(bytes);
        self.keys.set(&key, &worded(&all))
    }
    fn forget_backup(&self, name: &str) -> io::Result<()> {
        self.keys.remove(&self.before(name))
    }
}

/// Bytes as a value: text as it is after a `t`, and others after a `b` with a
/// character for each.
fn worded(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => format!("t{text}"),
        Err(_) => std::iter::once('b')
            .chain(bytes.iter().map(|&byte| char::from(byte)))
            .collect(),
    }
}

fn plain(value: &str) -> io::Result<Vec<u8>> {
    let odd = || io::Error::new(io::ErrorKind::InvalidData, "not a value of this store");
    if let Some(text) = value.strip_prefix('t') {
        return Ok(text.as_bytes().to_vec());
    }
    let bytes = value.strip_prefix('b').ok_or_else(odd)?;
    bytes
        .chars()
        .map(|c| u8::try_from(u32::from(c)).map_err(|_| odd()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{Barred, Document, Kept, Origin, Store, Unread, Written};
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    /// A browser with so much room, in characters.
    #[derive(Clone)]
    struct Browser(Arc<Mutex<BTreeMap<String, String>>>, usize);
    impl Browser {
        fn new(room: usize) -> Self {
            Self(Arc::default(), room)
        }
        fn store(&self, name: &str) -> Store {
            Store::with(Box::new(Paged::new(self.clone(), name)), None, None)
        }
    }
    impl Keys for Browser {
        fn get(&self, key: &str) -> io::Result<Option<String>> {
            Ok(self.0.lock().unwrap().get(key).cloned())
        }
        fn set(&self, key: &str, value: &str) -> io::Result<()> {
            let mut held = self.0.lock().unwrap();
            let others = held.iter().filter(|(k, _)| *k != key);
            let used: usize = others.map(|(k, v)| k.len() + v.len()).sum();
            if used + key.len() + value.len() > self.1 {
                return Err(io::ErrorKind::QuotaExceeded.into());
            }
            held.insert(key.to_owned(), value.to_owned());
            Ok(())
        }
        fn remove(&self, key: &str) -> io::Result<()> {
            self.0.lock().unwrap().remove(key);
            Ok(())
        }
    }

    #[derive(Default, Debug, PartialEq)]
    struct Plan(String);
    impl Written for Plan {
        fn written(&self) -> Vec<u8> {
            format!("plan:{}", self.0).into_bytes()
        }
        fn read(bytes: &[u8]) -> Result<Self, Unread> {
            let text = String::from_utf8_lossy(bytes);
            let plan = text.strip_prefix("plan:");
            let plan = plan.ok_or_else(|| Unread::Damaged("odd".into()))?;
            Ok(Self(plan.into()))
        }
    }

    #[test]
    fn a_reload_finds_the_work_and_apps_do_not_see_each_others() {
        let browser = Browser::new(1_000);
        let mut plan: Document<Plan> = browser.store("plans").document("plan");
        plan.set(Plan("çay".into()));
        assert_eq!(plan.save_now(), Kept::Saved);
        let again: Document<Plan> = browser.store("plans").document("plan");
        assert_eq!(again.get().0, "çay");
        let other: Document<Plan> = browser.store("notes").document("plan");
        assert_eq!(other.origin(), &Origin::Fresh);
    }

    #[test]
    fn a_full_browser_fails_the_save_and_keeps_what_it_had() {
        let browser = Browser::new(120);
        let mut plan: Document<Plan> = browser.store("p").document("plan");
        plan.set(Plan("small".into()));
        assert_eq!(plan.save_now(), Kept::Saved);
        plan.set(Plan("x".repeat(200)));
        assert!(matches!(plan.save_now(), Kept::Failed(_)));
        let again: Document<Plan> = browser.store("p").document("plan");
        assert_eq!(again.get().0, "small");
    }

    #[test]
    fn a_damaged_value_comes_from_the_backup() {
        let browser = Browser::new(1_000);
        let mut plan: Document<Plan> = browser.store("p").document("plan");
        for text in ["one", "two"] {
            plan.set(Plan(text.into()));
            plan.save_now();
        }
        for damage in ["tnothing", "no value of ours"] {
            browser.set("axui/p/plan", damage).unwrap();
            let again: Document<Plan> = browser.store("p").document("plan");
            assert_eq!(again.get().0, "one", "{damage}");
            assert!(matches!(again.origin(), Origin::Backup(_)));
        }
        browser.remove("axui-backup/p/plan").unwrap();
        let lost: Document<Plan> = browser.store("p").document("plan");
        assert!(matches!(lost.state(), Kept::ReadOnly(Barred::Damaged(_))));
    }

    #[test]
    fn bytes_that_are_no_text_come_back_as_they_were() {
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(plain(&worded(&all)).unwrap(), all);
        assert_eq!(plain(&worded(b"")).unwrap(), b"");
        assert!(plain("bć").is_err());
        let store = Paged::new(Browser::new(1_000), "p");
        store.append("log", b"one\n").unwrap();
        store.append("log", b"two\n").unwrap();
        let log = store.read("log", |_| true).unwrap().unwrap();
        assert_eq!(log, b"one\ntwo\n");
    }
}

//! A store that ends with the app, and does as a test says.
use super::{Backing, Readable};
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Default)]
pub struct Memory(Arc<Mutex<Held>>);

#[derive(Default)]
struct Held {
    now: BTreeMap<String, Vec<u8>>,
    before: BTreeMap<String, Vec<u8>>,
    refusal: Option<String>,
}

impl Memory {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn put(&self, name: &str, bytes: Vec<u8>) {
        self.held().now.insert(name.to_owned(), bytes);
    }
    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        self.held().now.get(name).cloned()
    }
    pub fn refuse(&self, why: Option<&str>) {
        self.held().refusal = why.map(str::to_owned);
    }
}

impl Backing for Memory {
    fn read(&self, name: &str, _: Readable) -> io::Result<Option<Vec<u8>>> {
        Ok(self.get(name))
    }
    fn backup(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.held().before.get(name).cloned())
    }
    fn forget_backup(&self, name: &str) -> io::Result<()> {
        self.held().before.remove(name);
        Ok(())
    }
    fn append(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let mut held = self.held();
        if let Some(why) = &held.refusal {
            return Err(io::Error::other(why.clone()));
        }
        let now = held.now.entry(name.to_owned()).or_default();
        now.extend_from_slice(bytes);
        Ok(())
    }
    fn write(&self, name: &str, bytes: &[u8], readable: Readable) -> io::Result<()> {
        let mut held = self.held();
        if let Some(why) = &held.refusal {
            return Err(io::Error::other(why.clone()));
        }
        if let Some(old) = held.now.insert(name.to_owned(), bytes.to_vec()) {
            if readable(&old) {
                held.before.insert(name.to_owned(), old);
            }
        }
        Ok(())
    }
}

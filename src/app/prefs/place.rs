//! Where settings are: ordinary files, or in a browser's page its `localStorage`
//! under the same paths.
use std::io;
use std::path::Path;

#[cfg(not(all(target_arch = "wasm32", feature = "app")))]
mod files {
    use super::{io, Path};
    use std::fs;

    pub fn folder(dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)
    }
    pub fn there(path: &Path) -> bool {
        path.exists()
    }
    pub fn read(path: &Path) -> io::Result<String> {
        fs::read_to_string(path)
    }
    pub fn replace(path: &Path, text: &str) -> io::Result<()> {
        crate::app::atomic::replace(path, text.as_bytes())
    }
}

#[cfg(all(target_arch = "wasm32", feature = "app"))]
mod files {
    use super::{io, Path};
    use crate::app::browser::Local;
    use crate::app::store::Keys;

    fn key(path: &Path) -> String {
        format!("axui-settings/{}", path.display())
    }
    /// There are none to make; the answer is whether values can be kept at all.
    pub fn folder(_: &Path) -> io::Result<()> {
        Local.get("axui-settings").map(drop)
    }
    pub fn there(path: &Path) -> bool {
        read(path).is_ok()
    }
    pub fn read(path: &Path) -> io::Result<String> {
        let value = Local.get(&key(path))?;
        value.ok_or_else(|| io::ErrorKind::NotFound.into())
    }
    pub fn replace(path: &Path, text: &str) -> io::Result<()> {
        Local.set(&key(path), text)
    }
}

pub use files::{folder, read, replace, there};

//! Documents as JSON, for an app's [`Written`](super::Written).
//!
//! ```
//! use axui::app::store::{json, Unread, Written};
//! # use serde::{Deserialize, Serialize};
//! #[derive(Default, Serialize, Deserialize)]
//! struct Plan {
//!     title: String,
//! }
//! impl Written for Plan {
//!     fn written(&self) -> Vec<u8> {
//!         json::wrapped(self, 1)
//!     }
//!     fn read(bytes: &[u8]) -> Result<Self, Unread> {
//!         json::unwrapped(bytes, 1)
//!     }
//! }
//! let plan = Plan { title: "Trip".to_owned() };
//! assert_eq!(Plan::read(&plan.written()).unwrap().title, "Trip");
//! ```
use super::Unread;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// A value that carries its own version, as text a person can read.
pub fn written<T: Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec_pretty(value).unwrap_or_default()
}

/// Reads what [`written`] wrote. The value has a field `version`; `newest` is
/// the latest this app knows.
pub fn read<T: DeserializeOwned>(bytes: &[u8], newest: u32) -> Result<T, Unread> {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    // First, as a newer one may have what this app cannot read.
    let found: Version = parse(bytes)?;
    if found.version > newest {
        return Err(Unread::Newer);
    }
    parse(bytes)
}

/// A value with its version beside it: `{"version": 1, "data": …}`.
pub fn wrapped<T: Serialize>(value: &T, version: u32) -> Vec<u8> {
    #[derive(Serialize)]
    struct Wrapped<'a, T> {
        version: u32,
        data: &'a T,
    }
    written(&Wrapped {
        version,
        data: value,
    })
}

/// Reads what [`wrapped`] wrote, or Rasat's Keep before it. `newest` is the
/// latest version this app knows.
pub fn unwrapped<T: DeserializeOwned>(bytes: &[u8], newest: u32) -> Result<T, Unread> {
    #[derive(Deserialize)]
    struct Unwrapped<T> {
        data: T,
    }
    read::<Unwrapped<T>>(bytes, newest).map(|found| found.data)
}

fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Unread> {
    serde_json::from_slice(bytes).map_err(|why| Unread::Damaged(why.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrapped_value_comes_back_and_so_does_one_that_keep_wrote() {
        let names = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(unwrapped(&wrapped(&names, 3), 3), Ok(names.clone()));
        let old = br#"{"keep": 1, "version": 2, "data": ["a", "b"]}"#;
        assert_eq!(unwrapped(old, 3), Ok(names));
    }

    #[test]
    fn a_newer_one_is_told_from_a_damaged_one() {
        let newer = br#"{"version": 4, "data": {"in": "another shape"}}"#;
        assert_eq!(unwrapped::<Vec<String>>(newer, 3), Err(Unread::Newer));
        for damaged in [&b""[..], b"{", b"[]", br#"{"version": 3}"#] {
            let read = unwrapped::<Vec<String>>(damaged, 3);
            assert!(matches!(read, Err(Unread::Damaged(_))), "{read:?}");
        }
    }
}

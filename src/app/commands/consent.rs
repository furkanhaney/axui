//! Whether commands may use a private app.
//!
//! The person says so once for each app, and may change their mind in Settings: it
//! is one more answer of [`sharing`]. A command that finds no answer has the open
//! host ask, as only a window can, and waits for it. The host takes each [`Plea`]
//! from [`Host::changes`](crate::app::hosted::Host::changes), keeps what the person
//! says with [`allow`], and only then answers.
//!
//! A yes is for every program that runs as the person, and holds while their safe
//! is open.
use super::{change, Reason, Refusal};
use crate::app::prefs::data_dir;
use crate::app::private::Seal;
use crate::app::runtime::AppSpec;
use crate::app::sharing::{self, Share};
use serde::{Deserialize, Serialize};
use std::io;
use std::time::Duration;

/// The id of the host that asks, whose store is in its own folder.
pub const HOST: &str = "org.rasat.Mosaic";
/// The reader in the person's answer, and the set: all that the app answers.
pub const READER: &str = "commands";
/// How long a command waits for the person.
const PATIENCE: Duration = Duration::from_secs(60);

/// A command that asks to use the app with this id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plea {
    pub app: String,
}

fn share(app: &str) -> Share {
    Share {
        reader: READER.to_owned(),
        owner: app.to_owned(),
        set: READER.to_owned(),
    }
}

/// What the person said about the private app with this id, if they were asked.
///
/// # Errors
/// When their answers cannot be read.
pub fn allowed(app: &str) -> io::Result<Option<bool>> {
    Ok(sharing::answers()?.get(&share(app)).copied())
}

/// Notes what they say.
///
/// # Errors
/// When it could not be noted. Then they are asked again.
pub fn allow(app: &str, may: bool) -> io::Result<()> {
    sharing::answer(&share(app), Some(may))
}

/// Refuses unless the app is no private one, or the person lets commands use it
/// and has their safe open.
pub(super) fn check(spec: &AppSpec) -> Result<(), Refusal> {
    let Some(open) = spec.private else {
        return Ok(());
    };
    let name = spec.name;
    let locked = |why: String| Err(Refusal::because(Reason::Locked, why));
    let said = || allowed(spec.app_id).map_err(|why| Refusal::new(why.to_string()));
    let may = match said()? {
        Some(may) => may,
        None => {
            let asked = ask(spec);
            match (said()?, asked) {
                (Some(may), _) => may,
                (None, true) => {
                    return locked(format!(
                        "{name} is private, and Mosaic got no answer on whether commands may use \
                         it; run this again to be asked again"
                    ))
                }
                (None, false) => {
                    return locked(format!(
                        "{name} is private: open Mosaic, which asks whether commands may use it, \
                         and run this again"
                    ))
                }
            }
        }
    };
    if !may {
        return locked(format!(
            "commands may not use {name}; Settings, Storage is where to change that"
        ));
    }
    match open(spec.app_id).wait(None) {
        Seal::Open => Ok(()),
        Seal::Locked => locked(format!(
            "the vault is locked: open {name} and give your passphrase"
        )),
        Seal::Missing => locked("there is no vault yet: open Vault to make one".to_owned()),
        Seal::Unreachable(why) => Err(Refusal::because(
            Reason::Unreachable,
            format!("the vault does not answer: {why}"),
        )),
    }
}

/// Has the host ask, and waits until the person answered, or for long enough. False
/// if no host is open.
fn ask(spec: &AppSpec) -> bool {
    let plea = Plea {
        app: spec.app_id.to_owned(),
    };
    let Ok(line) = serde_json::to_string(&plea) else {
        return false;
    };
    let meanwhile = format!(
        "{} is private: Mosaic is asking whether commands may use it.",
        spec.name
    );
    change::ask("Mosaic", &data_dir(HOST), &line, PATIENCE, &meanwhile).is_some()
}

#[cfg(all(test, unix))]
#[path = "consent_tests.rs"]
mod tests;

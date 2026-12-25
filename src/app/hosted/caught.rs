//! The one place that stops a panic. An app in another app's window may fail
//! without ending the window, and the other apps in it with their unsaved work.
use super::Context;
use crate::design::typography::Token;
use crate::surface::Ink;
use crate::text::strings::Word;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Runs something of a guest. If it panicked, answers what it said. The guest
/// must be left alone from then on: nobody knows what state it is in.
pub(super) fn caught(act: &mut dyn FnMut()) -> Option<String> {
    let why = catch_unwind(AssertUnwindSafe(act)).err()?;
    Some(match why.downcast::<String>() {
        Ok(words) => *words,
        Err(why) => why.downcast_ref::<&str>().unwrap_or(&"").to_string(),
    })
}

/// Why a guest is not there, when it failed as it started.
pub(super) fn never_started(name: &str, why: &str) -> String {
    format!("{name}: {}\n{why}", Word::AppStopped.text())
}

/// The page of a guest that failed.
pub(super) fn stopped(ctx: &Context<'_>, name: &str, why: &str) {
    ctx.scroll("stopped", false, |ui| {
        ui.text(Token::SectionTitle, name);
        ui.space(8.0);
        ui.label(Word::AppStopped.text());
        ui.space(8.0);
        ui.text_in(Token::Caption, why, Ink::DIM);
    });
}

//! Distinct types for the strings that sit next to each other in a call.
//!
//! Twenty-five functions in this crate took two or more adjacent `&str` parameters —
//! `search_field` took three. Every permutation of those compiled, so a swapped pair
//! produced a running application with the clear-button's text in the placeholder and
//! nothing anywhere reporting it. That is the one failure mode neither a compiler nor a
//! reviewer nor a generating agent catches, because the artifact looks finished.
//!
//! These are the cheapest possible fix: one-field tuple structs, no allocation, no
//! runtime cost, erased entirely by the optimiser. What they buy is that the *position*
//! of a string is now checked at compile time, and every call site says which role each
//! string plays without the reader opening the signature.
//!
//! ```ignore
//! search_field(ui, &mut q, 320.0, A11y("Search"), ClearLabel("Clear"), Placeholder("Search…"));
//! ```
//!
//! There is deliberately no `From<&str>`: an implicit conversion would restore exactly
//! the ambiguity these exist to remove.

/// The screen-reader name of a control — what AccessKit announces, which is often more
/// explicit than the visible label ("Search components", not "Search").
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct A11y<'a>(pub &'a str);

/// Shown *in place of* an empty field. An empty input reads as an unfinished control
/// rather than an invitation, and this is the string that says it is ready.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Placeholder<'a>(pub &'a str);

/// Hover text. Never load-bearing — egui exposes tooltips to no assistive technology,
/// so anything a user must know belongs in [`A11y`] as well.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tooltip<'a>(pub &'a str);

/// The secondary line under a row's title — one sentence, sentence case, no period.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Desc<'a>(pub &'a str);

/// The accessible name of a search field's clear button, distinct from the field's own
/// [`A11y`] because both are announced and "Search" twice tells a listener nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClearLabel<'a>(pub &'a str);

/// A panel or fold's stable identity — never shown, and never the same string as its
/// title, which is why the two must not be interchangeable at a call site.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Id<'a>(pub &'a str);

/// The formatted number a readout displays, as opposed to the name of what it measures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Value<'a>(pub &'a str);

/// A chip's trailing count, already formatted — the numeral convention decided it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Count<'a>(pub &'a str);

/// The confirming action of a dialog. Swapping this with [`Secondary`] used to compile
/// and put Cancel where the reader expects Delete, which is the exact reason this file
/// exists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Primary<'a>(pub &'a str);

/// The dismissing action of a dialog. See [`Primary`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Secondary<'a>(pub &'a str);

fn label_tokens(text: &str) -> Vec<String> {
    const MATH_SYMBOLS: &str = "+-−×÷=*/^%<>≤≥≠≈";
    let mut tokens = Vec::new();
    let mut word = String::new();
    let flush = |word: &mut String, tokens: &mut Vec<String>| {
        if !word.is_empty() {
            tokens.push(std::mem::take(word));
        }
    };

    for character in text.chars() {
        if character.is_alphanumeric() {
            word.extend(character.to_lowercase());
        } else if matches!(character, '\'' | '’') {
            // Ordinary apostrophes do not split a spoken word: "don't" and "dont" match.
        } else if MATH_SYMBOLS.contains(character) {
            flush(&mut word, &mut tokens);
            tokens.push(character.to_string());
        } else {
            flush(&mut word, &mut tokens);
        }
    }
    flush(&mut word, &mut tokens);
    tokens
}

/// Whether a programmatic name contains a visible label under WCAG 2.2 SC 2.5.3's
/// speech-oriented comparison: case and ordinary punctuation are ignored, word order is not,
/// and mathematical operators remain meaningful tokens.
#[must_use]
pub(crate) fn accessible_name_contains_label(visible_label: &str, accessible_name: &str) -> bool {
    if !visible_label.is_empty() && accessible_name.contains(visible_label) {
        return true;
    }
    let label = label_tokens(visible_label);
    let name = label_tokens(accessible_name);
    !label.is_empty() && name.windows(label.len()).any(|window| window == label)
}

/// Enforce Label in Name at a Kit API that receives painted and accessible text separately.
pub(crate) fn assert_visible_label_in_name(visible_label: &str, accessible_name: &str) {
    assert!(
        accessible_name_contains_label(visible_label, accessible_name),
        "WCAG 2.2 SC 2.5.3: accessible name {accessible_name:?} does not contain visible label {visible_label:?} in the same order"
    );
}

//! The search seam: the typed contract behind the Universal Semantic Search
//! Bar — one query box that means the same thing in every kit app (Files
//! today; Settings, the Launcher, and Studio next) and can answer with a hit
//! in a *different* app. Full rationale, the five design lessons, and the
//! adoption path live in `docs/search.md`; this module is only the shapes
//! and the merge law those lessons demand.
//!
//! # The five lessons, as types
//!
//! - **Schema, not a bag.** A [`Provider`] declares its [`HitKind`]s up front
//!   ([`Provider::kinds`]); nothing answers a kind it never declared.
//! - **Owner-local, one contract.** Each app owns a [`Federator`] and
//!   registers only its own providers — there is no process-wide registry to
//!   corrupt. A launcher that wants cross-app results asks each app's own
//!   providers (or a mirrored copy of them), never a shared mutable index.
//! - **Readable and diffable.** [`Hit`] and [`VerbInvocation`] are plain
//!   strings — an app id, a verb name, `(key, value)` args — never an opaque
//!   blob, so a hit is loggable and a deep link is greppable.
//! - **Deep links are verbs, not paths.** [`Hit::action`] is a
//!   [`VerbInvocation`]: the same closed vocabulary [`crate::app::verbs`] already
//!   gives the voice daemon and agents, reused here so "jump to this setting"
//!   and "say next-tab" dispatch through one door.
//! - **Context is an input, never persisted.** [`Context`] rides inside
//!   [`Query`] on every call and nothing in this module stores one; a
//!   [`Provider`] that wants memory keeps it itself, outside this contract.
//!
//! # Ranking
//!
//! A [`Provider`] ranks only its own hits — it has no visibility into any
//! other provider's candidates. [`Federator::search`] asks each registered
//! provider for at most its per-provider cap, concatenates in registration
//! order, and stable-sorts by score descending: two hits that tie keep the
//! order their providers were registered in, so the merge is deterministic
//! and never reshuffles between runs on unchanged input.
//!
//! # "Semantic" in v1
//!
//! [`score_match`] is lexical: case-insensitive subsequence fuzzy matching,
//! the same family as a command palette. Nothing here forecloses an
//! embedding-backed provider later — it is exactly another [`Provider`] impl
//! returning the same [`Hit`] shape; [`Federator`] cannot tell the
//! difference and does not need to.

use crate::app::prefs::{PrefKind, PrefSchema};

/// The caller's on-screen state at the moment of the query — never stored by
/// this module or by [`Federator`]. A provider that wants history keeps its
/// own; this struct exists only to travel with one [`Query`] and be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// The app issuing the query (`"files"`, `"studio"`, …).
    pub app: String,
    /// The focused view or tab's label, if the app has one (a tab title, a
    /// panel name) — free text, not an id, so a provider can match on it.
    pub view: Option<String>,
    /// The current text selection, if any — a filename, a cell's contents.
    pub selection: Option<String>,
    /// The current path in view, if the app is path-shaped (a directory, a
    /// document). Not necessarily a filesystem path — whatever "where am I"
    /// means for that app.
    pub path: Option<String>,
}

impl Context {
    /// A context that carries only the app id — the common case for a query
    /// typed with no other state worth passing (a cold search-bar focus).
    #[must_use]
    pub fn for_app(app: impl Into<String>) -> Self {
        Self {
            app: app.into(),
            ..Self::default()
        }
    }
}

/// One search: free text, plus the [`Context`] it was typed against. Built
/// fresh per keystroke or per submit — nothing about it survives the call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    pub context: Context,
}

impl Query {
    #[must_use]
    pub fn new(text: impl Into<String>, context: Context) -> Self {
        Self {
            text: text.into(),
            context,
        }
    }
}

/// The closed vocabulary a [`Hit`] belongs to. A [`Provider`] declares the
/// subset it can ever answer with ([`Provider::kinds`]); this is the shared
/// list every app's providers pick from, the same way [`crate::app::verbs`] is a
/// shared vocabulary of verb names rather than a free string per app.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum HitKind {
    /// A command the app can run right now (a toolbar action, a menu item).
    Action,
    /// A settings entry — what [`PrefsProvider`] answers with.
    Setting,
    /// A document, file, or record the app owns.
    Document,
    /// An open tab or window the app already has.
    Tab,
    /// Another app entirely — a launcher-level "open X" hit.
    App,
}

/// One answer to a [`Query`]: what to show, and what happens if it is
/// chosen. `score` is provider-local — only meaningful relative to that same
/// provider's other hits for this query; [`Federator`] is what makes scores
/// from different providers comparable, by capping each provider's
/// contribution rather than trusting the numbers across providers.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub kind: HitKind,
    pub title: String,
    pub subtitle: Option<String>,
    pub score: f32,
    pub action: VerbInvocation,
}

/// A deep link, expressed the way [`crate::app::verbs`] expresses everything: an
/// app id, a verb name, and — since the verb socket carries one bare line
/// today — optional `(key, value)` arguments folded into that line by
/// [`VerbInvocation::encode`]. Plain text end to end, so a hit is as
/// greppable as the verb log it dispatches through.
#[derive(Clone, Debug, PartialEq)]
pub struct VerbInvocation {
    pub app: String,
    pub verb: String,
    pub args: Vec<(String, String)>,
}

impl VerbInvocation {
    #[must_use]
    pub fn new(app: impl Into<String>, verb: impl Into<String>) -> Self {
        Self {
            app: app.into(),
            verb: verb.into(),
            args: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_arg(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.args.push((key.into(), value.into()));
        self
    }

    /// The wire line this invocation sends over the verb socket: the verb
    /// name, then each arg as `key=value`, space-separated. `key`/`value`
    /// are expected to be space-free (kebab-case keys, ids and short tokens
    /// as values) — the same assumption the verb name itself already makes.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut line = self.verb.clone();
        for (key, value) in &self.args {
            line.push(' ');
            line.push_str(key);
            line.push('=');
            line.push_str(value);
        }
        line
    }
}

/// The verb [`PrefsProvider`] links to: "open this setting." Not (yet) named
/// in [`crate::app::verbs`]'s own shared list because only settings surfaces speak
/// it today; the moment a second, non-prefs provider needs the same verb it
/// belongs there instead, per that module's own naming rule.
pub const OPEN_SETTING: &str = "open-setting";

/// One source of hits, owned by exactly one app (or one kit-provided
/// contract like [`PrefsProvider`]). A provider ranks only what it returns —
/// never sees, and never needs to see, any other provider's candidates.
pub trait Provider {
    /// A short, stable id for logs and per-provider caps — `"prefs"`,
    /// `"tabs"`, `"files"`.
    fn id(&self) -> &'static str;

    /// The [`HitKind`]s this provider can ever answer with, declared once so
    /// a caller never gets a kind it did not ask for.
    fn kinds(&self) -> &'static [HitKind];

    /// At most `limit` hits for `query`, ranked best-first. An empty
    /// `query.text` may reasonably return nothing — there is no browse
    /// contract here, only search.
    fn search(&self, query: &Query, limit: usize) -> Vec<Hit>;
}

/// Owns a set of boxed providers and merges their answers into one ranked
/// list. This is the "owner-local, one contract" seam: an app builds its own
/// `Federator` from its own providers; the Launcher federates by holding one
/// `Federator` per app (or asking each app's own, over the verb socket) —
/// there is never a single process-wide index every provider writes into.
#[derive(Default)]
pub struct Federator {
    providers: Vec<Box<dyn Provider>>,
    per_provider_cap: usize,
}

/// A cap of zero would silently mean "no results ever" — every provider gets
/// at least this many slots to contribute even if a caller passes zero.
const MIN_PER_PROVIDER_CAP: usize = 1;

impl Federator {
    /// A federator with room for `per_provider_cap` hits from each
    /// registered provider, before the overall `limit` on
    /// [`Federator::search`] trims the merge. Keeping this per-provider,
    /// rather than a single shared budget, is what stops one chatty provider
    /// from crowding every other one out of the result.
    #[must_use]
    pub fn new(per_provider_cap: usize) -> Self {
        Self {
            providers: Vec::new(),
            per_provider_cap: per_provider_cap.max(MIN_PER_PROVIDER_CAP),
        }
    }

    /// Add a provider. Registration order is the tiebreak [`Federator::search`]
    /// falls back to when two hits score equally, so call this in whatever
    /// order the app considers its providers' priority.
    pub fn register(&mut self, provider: Box<dyn Provider>) {
        self.providers.push(provider);
    }

    /// The registered providers' ids, in registration order — for tests and
    /// for a caller that wants to show "searching: files, prefs, tabs."
    #[must_use]
    pub fn provider_ids(&self) -> Vec<&'static str> {
        self.providers
            .iter()
            .map(|provider| provider.id())
            .collect()
    }

    /// Ask every registered provider for up to the per-provider cap, then
    /// merge: concatenate in registration order and stable-sort by score
    /// descending. The stable sort is the whole determinism guarantee — a
    /// tie keeps the relative order it arrived in, so the same query against
    /// the same providers always renders the same list.
    #[must_use]
    pub fn search(&self, query: &Query, limit: usize) -> Vec<Hit> {
        let mut hits: Vec<Hit> = self
            .providers
            .iter()
            .flat_map(|provider| provider.search(query, self.per_provider_cap))
            .collect();
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(limit);
        hits
    }
}

/// Case-insensitive subsequence fuzzy score, the same family a command
/// palette uses: every character of `query` must appear in `text` in order,
/// not necessarily contiguous. Returns `None` when it does not match at all,
/// so a provider can filter with `.filter_map` in one pass.
///
/// The score rewards matches that start earlier in `text` and matches whose
/// characters run together, so `"stg"` ranks `"Settings"` (contiguous `s`,
/// then a gap, then `tg` together) above a scattered equally-valid match in
/// a longer string. It is a heuristic, not a law — see the module doc
/// comment for why v1 stops at lexical/fuzzy rather than embeddings.
/// One character, lowercased and stripped of its accent: `ğ` and `g` are one
/// letter to a query, `İ`, `ı` and `i` too, `ü` and `u`, `ñ` and `n`. A
/// person types the letters their keyboard has (owner, 2026-09-10: "search
/// stumbles when I write Doga icin cal"); the shelf keeps its spelling.
#[must_use]
pub fn fold_char(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' | 'ģ' => 'g',
        'ì' | 'í' | 'î' | 'ï' | 'ı' | 'ī' | 'į' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ş' | 'ś' | 'š' => 's',
        'ż' | 'ź' | 'ž' => 'z',
        'ł' => 'l',
        'ř' => 'r',
        'ť' => 't',
        'ď' => 'd',
        'æ' => 'a',
        'œ' => 'o',
        'ß' => 's',
        c => c,
    }
}

/// `fold_char` over a string, lowercased: what two texts are compared as.
/// (`İ` lowercases to `i` plus a combining dot, which is dropped.)
#[must_use]
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| *c != '\u{307}')
        .map(fold_char)
        .collect()
}

#[must_use]
pub fn score_match(text: &str, query: &str) -> Option<f32> {
    if query.is_empty() {
        return Some(0.0);
    }
    let haystack: Vec<char> = fold(text).chars().collect();
    let needle: Vec<char> = fold(query).chars().collect();

    let mut score = 0.0f32;
    let mut hay_idx = 0;
    let mut first_match: Option<usize> = None;
    let mut previous_match: Option<usize> = None;

    for &wanted in &needle {
        let found = haystack[hay_idx..].iter().position(|&ch| ch == wanted)? + hay_idx;
        first_match.get_or_insert(found);
        // Consecutive characters score far higher than a scattered match —
        // this is what makes "stg" prefer "Settings" over "Storage Tag".
        score += if previous_match == Some(found.wrapping_sub(1)) {
            3.0
        } else {
            1.0
        };
        previous_match = Some(found);
        hay_idx = found + 1;
    }

    // An earlier first match wins ties: "Settings" over "App Settings" for
    // the same query, all else equal.
    let position_penalty = first_match.unwrap_or(0) as f32 * 0.01;
    // Normalize by length so a long haystack with the same match quality
    // doesn't automatically outscore a short, precise one.
    let length_penalty = haystack.len() as f32 * 0.001;
    Some((score - position_penalty - length_penalty).max(0.0))
}

/// The kit's own settings schema, made discoverable through the search seam:
/// every [`crate::app::prefs::PrefDef`] in a [`PrefSchema`] becomes a
/// [`HitKind::Setting`] hit, matched against its label, key, and group, and
/// linked back to the app with [`OPEN_SETTING`] carrying the pref's key as
/// an argument. This is the "settings entries themselves must be
/// searchable" half of the contract — a settings surface gets this for
/// free by handing its existing [`PrefSchema`] to [`PrefsProvider::new`],
/// exactly as it already hands that schema to [`crate::app::prefs::Store::open`].
pub struct PrefsProvider {
    app: &'static str,
    schema: PrefSchema,
}

impl PrefsProvider {
    /// `app` is the id `search` results should deep-link back to — normally
    /// the same id the app binds its verb socket under
    /// ([`crate::app::verbs::Verbs::listen`]). `schema` is cloned once, at
    /// construction; this provider never touches the live [`crate::app::prefs::Store`].
    #[must_use]
    pub fn new(app: &'static str, schema: &PrefSchema) -> Self {
        Self {
            app,
            schema: schema.clone(),
        }
    }
}

const PREFS_KINDS: &[HitKind] = &[HitKind::Setting];

impl Provider for PrefsProvider {
    fn id(&self) -> &'static str {
        "prefs"
    }

    fn kinds(&self) -> &'static [HitKind] {
        PREFS_KINDS
    }

    fn search(&self, query: &Query, limit: usize) -> Vec<Hit> {
        let mut hits: Vec<Hit> = self
            .schema
            .prefs
            .iter()
            .filter_map(|pref| {
                let label_score = score_match(pref.label, &query.text);
                let key_score = score_match(pref.key, &query.text);
                let group_score = score_match(pref.group, &query.text).map(|score| score * 0.5);
                let score = [label_score, key_score, group_score]
                    .into_iter()
                    .flatten()
                    .fold(None, |best: Option<f32>, score| {
                        Some(best.map_or(score, |current| current.max(score)))
                    })?;
                let subtitle = match &pref.kind {
                    PrefKind::Bool => Some(pref.group.to_string()),
                    PrefKind::Choice { .. } => Some(pref.group.to_string()),
                };
                Some(Hit {
                    kind: HitKind::Setting,
                    title: pref.label.to_string(),
                    subtitle,
                    score,
                    action: VerbInvocation::new(self.app, OPEN_SETTING).with_arg("key", pref.key),
                })
            })
            .collect();
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(limit);
        hits
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

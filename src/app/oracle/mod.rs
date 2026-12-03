//! The oracle — the fleet's shared learning substrate, no LLM anywhere in it.
//!
//! Owner ruling 2026-09-09 (rasat `docs/personal-models.md`, "The rollout"):
//! *shared learning infrastructure, separate behavioural models.* Every app
//! keeps its own legible event log (the Launcher's `casts.tsv`, Melody's
//! `plays.tsv`) — raw evidence that never leaves the house and is kept
//! forever. What this module owns is the part they were each about to
//! reinvent: the model that turns a stream of `(where I was, what I chose)`
//! into a ranking of what comes next, the decay that lets it forget, the
//! confidence that lets a caller abstain, and the prequential evaluator that
//! scores every prediction against what the person actually did next.
//!
//! The model is deliberately a first-order Markov chain with exponential
//! forgetting, backed off to decayed frequency, backed off to the order the
//! caller gave. Measured on the Launcher's log (`src/research/launcher-oracle`,
//! 622 casts, 19 apps) this "few counters" model reaches 52% top-1 and 75%
//! top-3, and nothing heavier beat it; on Melody's (`src/research/melody-next`)
//! it is the best of eight baselines. The ladder — counts → Markov →
//! contextual Markov → linear → tree → sequence — climbs one rung per surface
//! only when the rung survives [`replay`]. So there is no feature vector here,
//! no weights file, no training step: the model IS the log, replayed.
//!
//! Zero dependencies, like [`crate::app::prefs`]: the kit's one dependency is
//! `egui`, and a substrate every app pins must build standalone.
//!
//! # Vocabulary
//!
//! - **state** — where the person was when they chose: the app they stood in,
//!   the song that was playing. `None` when unknown (the chain then answers
//!   from frequency alone).
//! - **pick** — what they chose next.
//! - **candidates** — the list that was in front of them, in the order shown.
//!   Ranking is a permutation of exactly this list: the oracle never invents an
//!   option, and ties keep the shown order, so a caller's own ordering is the
//!   floor the model can only improve on.
//! - **evidence** — the decayed count behind a pick; **share** — its fraction
//!   of the mass out of that state. Both are what a caller gates on.
//!
//! # Decay
//!
//! **The dumbest model, everywhere.** Owner, 2026-09-13: the opposite of
//! putting the smartest model in one place. A decayed first-order Markov
//! chain is a few hundred lines with no dependencies and no inference cost,
//! so every surface in the family can carry one — the bar's next app, the
//! shelf's next song, later the next file and the next command. It is not a
//! good model of a person. It is a model that can be in thirty places at
//! once, learn from the first day, run with the network down, and be read
//! by the person it is about. The ladder above it (`docs/personal-models.md`)
//! is climbed only where the data says the bottom rung has run out.
//!
//! Two half-lives, both counted in observations (not wall time — a week away
//! from the machine must not erase a habit). Transitions forget slowly
//! (default 34 observations, the launcher study's `markovFd`) because a state
//! is visited rarely; frequency forgets fast (default 7) so a newly arrived
//! app or song can climb at the log's pace. Masses are decayed lazily on
//! read, so observing is O(1) and nothing is ever rewritten.

use std::collections::BTreeMap;

/// Half-life of a transition's mass, in observations.
pub const TRANSITION_HALF_LIFE: f64 = 34.0;
/// Half-life of a plain frequency count, in observations.
pub const FREQUENCY_HALF_LIFE: f64 = 7.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mass {
    weight: f64,
    at: u64,
}

impl Mass {
    fn now(self, clock: u64, half_life: f64) -> f64 {
        if self.weight == 0.0 {
            return 0.0;
        }
        let age = clock.saturating_sub(self.at) as f64;
        self.weight * 0.5f64.powf(age / half_life)
    }

    fn add(&mut self, clock: u64, half_life: f64) {
        self.weight = self.now(clock, half_life) + 1.0;
        self.at = clock;
    }
}

/// A first-order Markov chain with exponential forgetting. Build one from a
/// log by [`Chain::observe`]-ing every choice in order, then ask it to
/// [`Chain::rank`] or [`Chain::predict`] the next one.
#[derive(Clone, Debug)]
pub struct Chain {
    transition_half_life: f64,
    frequency_half_life: f64,
    /// Observations seen; the clock every mass is decayed against.
    clock: u64,
    transitions: BTreeMap<String, BTreeMap<String, Mass>>,
    frequency: BTreeMap<String, Mass>,
}

impl Default for Chain {
    fn default() -> Self {
        Self::new(TRANSITION_HALF_LIFE, FREQUENCY_HALF_LIFE)
    }
}

/// What the oracle thinks comes next, and how much it has to go on.
#[derive(Clone, Debug, PartialEq)]
pub struct Prediction {
    pub pick: String,
    /// Decayed count of this exact (state → pick) — or of the pick alone when
    /// the state was unknown or never seen.
    pub evidence: f64,
    /// This pick's fraction of the decayed mass out of the state (0..=1).
    pub share: f64,
    /// Whether the transition table answered (true) or frequency did (false).
    pub from_transition: bool,
}

impl Chain {
    pub fn new(transition_half_life: f64, frequency_half_life: f64) -> Self {
        Self {
            transition_half_life: transition_half_life.max(1e-9),
            frequency_half_life: frequency_half_life.max(1e-9),
            clock: 0,
            transitions: BTreeMap::new(),
            frequency: BTreeMap::new(),
        }
    }

    /// Observations so far.
    pub fn len(&self) -> u64 {
        self.clock
    }

    pub fn is_empty(&self) -> bool {
        self.clock == 0
    }

    /// One choice: the person stood in `state` (if known) and chose `pick`.
    /// A self-transition (`state == pick`) teaches frequency but not the
    /// chain — "where I am" is never the answer to "where next".
    pub fn observe(&mut self, state: Option<&str>, pick: &str) {
        self.clock += 1;
        let clock = self.clock;
        self.frequency
            .entry(pick.to_string())
            .or_default()
            .add(clock, self.frequency_half_life);
        if let Some(state) = state.filter(|s| !s.is_empty() && *s != pick) {
            self.transitions
                .entry(state.to_string())
                .or_default()
                .entry(pick.to_string())
                .or_default()
                .add(clock, self.transition_half_life);
        }
    }

    /// Decayed mass of the transition `state → pick`.
    pub fn transition(&self, state: &str, pick: &str) -> f64 {
        self.transitions
            .get(state)
            .and_then(|row| row.get(pick))
            .map_or(0.0, |m| m.now(self.clock, self.transition_half_life))
    }

    /// Decayed frequency of `pick`, regardless of state.
    pub fn frequency(&self, pick: &str) -> f64 {
        self.frequency
            .get(pick)
            .map_or(0.0, |m| m.now(self.clock, self.frequency_half_life))
    }

    /// Total decayed mass out of `state`.
    pub fn mass_out(&self, state: &str) -> f64 {
        self.transitions.get(state).map_or(0.0, |row| {
            row.values()
                .map(|m| m.now(self.clock, self.transition_half_life))
                .sum()
        })
    }

    /// `candidates`, best first: by transition mass out of `state`, then by
    /// frequency, then in the order given. A stable permutation — no
    /// candidate is added or dropped.
    pub fn rank<'a>(&self, state: Option<&str>, candidates: &[&'a str]) -> Vec<&'a str> {
        let mut scored: Vec<(f64, f64, usize, &'a str)> = candidates
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let t = state.map_or(0.0, |s| self.transition(s, c));
                (t, self.frequency(c), i, *c)
            })
            .collect();
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                .then(a.2.cmp(&b.2))
        });
        scored.into_iter().map(|(.., c)| c).collect()
    }

    /// The top of [`Chain::rank`] with its evidence attached, or `None` when
    /// the chain has never seen any candidate at all — then the caller's own
    /// order stands and there is nothing to say.
    pub fn predict(&self, state: Option<&str>, candidates: &[&str]) -> Option<Prediction> {
        let pick = *self.rank(state, candidates).first()?;
        let from_state = state
            .map(|s| (s, self.transition(s, pick)))
            .filter(|(_, t)| *t > 0.0);
        Some(match from_state {
            Some((s, t)) => Prediction {
                pick: pick.to_string(),
                evidence: t,
                share: t / self.mass_out(s).max(f64::MIN_POSITIVE),
                from_transition: true,
            },
            None => {
                let f = self.frequency(pick);
                if f <= 0.0 {
                    return None;
                }
                let total: f64 = candidates.iter().map(|c| self.frequency(c)).sum();
                Prediction {
                    pick: pick.to_string(),
                    evidence: f,
                    share: f / total.max(f64::MIN_POSITIVE),
                    from_transition: false,
                }
            }
        })
    }
}

// ---------------------------------------------------------------- prequential evaluation

/// One choice as an app's log records it, for [`replay`]: what the person
/// was standing in, what they picked, and the list they picked from (in the
/// order shown; empty when the log did not keep it — then the row teaches the
/// chain but is not scored). Every app maps its own TSV to this; the schema
/// stays the app's, the scoring is shared.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub state: Option<String>,
    pub pick: String,
    pub shown: Vec<String>,
}

/// The prequential score: every row predicted from the rows strictly before
/// it, then learned from. This is the ONE metric across surfaces the
/// programme asks for — the same number for the next app, the next song, the
/// next file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Rows learned from.
    pub observed: usize,
    /// Rows scored (pick was among more than one shown candidate).
    pub scored: usize,
    pub top1: usize,
    pub top3: usize,
    pub top5: usize,
    pub top10: usize,
    pub reciprocal_rank_sum: f64,
    /// Mean number of candidates shown on scored rows.
    pub candidates: f64,
    /// Rows the caller's own order (the shown list) got right at top-1: the
    /// floor the oracle is measured against.
    pub shown_top1: usize,
}

impl Report {
    pub fn top1_rate(&self) -> f64 {
        rate(self.top1, self.scored)
    }
    pub fn top3_rate(&self) -> f64 {
        rate(self.top3, self.scored)
    }
    pub fn top5_rate(&self) -> f64 {
        rate(self.top5, self.scored)
    }
    pub fn top10_rate(&self) -> f64 {
        rate(self.top10, self.scored)
    }
    pub fn mrr(&self) -> f64 {
        if self.scored == 0 {
            0.0
        } else {
            self.reciprocal_rank_sum / self.scored as f64
        }
    }

    /// Wilson 95% interval on the top-1 rate.
    pub fn top1_interval(&self) -> (f64, f64) {
        wilson(self.top1, self.scored)
    }

    /// The `--oracle` verb's text, the same shape in every app.
    pub fn render(&self, what: &str) -> String {
        if self.scored == 0 {
            return format!("{what}: {} observed, nothing scored yet\n", self.observed);
        }
        let (lo, hi) = self.top1_interval();
        let mut s = format!(
            "{what}: {} scored of {} observed, {:.1} candidates shown (chance top-1 {:.3})\n",
            self.scored,
            self.observed,
            self.candidates,
            1.0 / self.candidates.max(1.0)
        );
        s.push_str(&format!(
            "{:<12}{:>7}{:>7}{:>7}{:>7}{:>7}   top-1 95% CI\n",
            "ranker", "top1", "top3", "top5", "top10", "mrr"
        ));
        s.push_str(&format!(
            "{:<12}{:>7.3}{:>7.3}{:>7.3}{:>7.3}{:>7.3}   [{lo:.2}, {hi:.2}]  ({}/{})\n",
            "oracle",
            self.top1_rate(),
            self.top3_rate(),
            self.top5_rate(),
            self.top10_rate(),
            self.mrr(),
            self.top1,
            self.scored
        ));
        s.push_str(&format!(
            "{:<12}{:>7.3}   (the app's own order, the floor)\n",
            "shown-order",
            rate(self.shown_top1, self.scored)
        ));
        s
    }
}

fn rate(k: usize, n: usize) -> f64 {
    if n == 0 {
        0.0
    } else {
        k as f64 / n as f64
    }
}

/// Wilson score interval, 95%.
pub fn wilson(k: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (0.0, 0.0);
    }
    let (z, n) = (1.96f64, n as f64);
    let p = k as f64 / n;
    let d = 1.0 + z * z / n;
    let c = (p + z * z / (2.0 * n)) / d;
    let h = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / d;
    ((c - h).max(0.0), (c + h).min(1.0))
}

/// Score `rows` prequentially with a fresh chain of the given half-lives.
pub fn replay<'a>(rows: impl IntoIterator<Item = &'a Row>, chain: Chain) -> Report {
    let mut chain = chain;
    let mut report = Report::default();
    let mut shown_total = 0usize;
    for row in rows {
        if row.shown.len() > 1 && row.shown.contains(&row.pick) {
            let candidates: Vec<&str> = row.shown.iter().map(String::as_str).collect();
            let order = chain.rank(row.state.as_deref(), &candidates);
            if let Some(i) = order.iter().position(|c| *c == row.pick) {
                report.scored += 1;
                shown_total += candidates.len();
                report.top1 += usize::from(i == 0);
                report.top3 += usize::from(i < 3);
                report.top5 += usize::from(i < 5);
                report.top10 += usize::from(i < 10);
                report.reciprocal_rank_sum += 1.0 / (i + 1) as f64;
                report.shown_top1 += usize::from(candidates[0] == row.pick);
            }
        }
        chain.observe(row.state.as_deref(), &row.pick);
        report.observed += 1;
    }
    report.candidates = rate(shown_total, report.scored);
    report
}

/// Places that never move for a die: the top of any list, where habit lives.
/// Owner, 2026-09-13: 1-5 extremely stable, 6-12 adaptive, 13-18 adaptive
/// with occasional exploration, 19+ discovery territory.
pub const STABLE: usize = 5;
/// The first place a die may replace the occupant. Below this a list is the
/// model's answer; from here it is allowed a question.
pub const EXPLORE_FROM: usize = 12;
/// How many places the model must change its mind by before anything moves.
///
/// The anti-nervousness term. Owner: predicted position 3, current position
/// 4 — leave it at 4, because the benefit of moving it one slot is smaller
/// than the cost of disturbing the person. A smart launcher should not look
/// nervous, and the whole value of a list is that the eye learns where
/// things are.
pub const HYSTERESIS: usize = 3;

/// How a ranking is SHOWN: a learned order that is deliberately reluctant to
/// change, with exploration confined to the places nobody has memorised.
///
/// A list is a stronger instrument than a grid because the ORDER is itself
/// information — `1 > 2 > … > 20`, where a grid's position 17 says nothing
/// about position 3. That only holds if the order is worth reading, and it
/// stops being worth reading the moment it starts twitching.
///
/// So the rule is a trade, not a sort:
///
/// ```text
/// max( retrieval utility − λ · reordering cost )
/// ```
///
/// - `shown_before` is the order the person last saw. Anything in it stays
///   where it was unless the chain has changed its mind by at least
///   [`HYSTERESIS`] places. One interaction cannot move an app from 3 to 14.
/// - The first [`STABLE`] places are never touched by a die.
/// - From [`EXPLORE_FROM`] on, and only with probability `epsilon`, one place
///   becomes a question: something from further down, weighted towards the
///   plausible end, because surfacing what has been untouched for nine months
///   is not exploration but noise.
/// - A list too short to reach [`EXPLORE_FROM`] is never explored at all. With
///   five apps on screen there is nowhere to be curious that is not also
///   somewhere the person is looking.
///
/// The two dice are arguments rather than taken here, so the behaviour is a
/// pure function of them; `epsilon = 0.0` is a caller who never thinks about
/// exploration, and `shown_before = &[]` is a first run.
///
/// ```
/// # use axui::app::oracle::{Chain, ranked_order};
/// let mut chain = Chain::default();
/// for pick in ["b", "c", "b"] {
///     chain.observe(Some("a"), pick);
/// }
/// let first = ranked_order(&chain, Some("a"), &["a", "b", "c", "d"], &[], 0.0, 0.9, 0.0);
/// assert_eq!(first[0], "b");
/// // and it holds that order against a small change of mind
/// chain.observe(Some("a"), "c");
/// let again = ranked_order(&chain, Some("a"), &["a", "b", "c", "d"], &first, 0.0, 0.9, 0.0);
/// assert_eq!(again, first);
/// ```
pub fn ranked_order<'a>(
    chain: &Chain,
    state: Option<&str>,
    candidates: &[&'a str],
    shown_before: &[&str],
    epsilon: f64,
    roll: f64,
    pick: f64,
) -> Vec<&'a str> {
    let ranked = chain.rank(state, candidates);
    let want = |name: &str| ranked.iter().position(|r| *r == name).unwrap_or(usize::MAX);
    let had = |name: &str| shown_before.iter().position(|s| *s == name);
    // Where each candidate sits after the reordering cost is paid: its old
    // place when the model has barely changed its mind, its new one when the
    // model has changed it enough to be worth the disturbance.
    let mut order: Vec<&'a str> = ranked.clone();
    order.sort_by_key(|name| {
        let fresh = want(name);
        let key = match had(name) {
            Some(old) if fresh.abs_diff(old) < HYSTERESIS => old,
            _ => fresh,
        };
        (key, fresh)
    });
    if order.len() <= EXPLORE_FROM || roll >= epsilon {
        return order;
    }
    // One place, in the bands nobody has memorised, becomes a question.
    let field = &order[EXPLORE_FROM..];
    let weights: Vec<f64> = (0..field.len()).map(|i| 1.0 / (i as f64 + 1.0)).collect();
    let total: f64 = weights.iter().sum();
    let mut want_mass = pick.clamp(0.0, 1.0) * total;
    let mut chosen = field.len() - 1;
    for (i, weight) in weights.iter().enumerate() {
        if want_mass < *weight {
            chosen = i;
            break;
        }
        want_mass -= weight;
    }
    // lift it to the top of the exploring band, where it can be seen
    let lifted = order.remove(EXPLORE_FROM + chosen);
    order.insert(EXPLORE_FROM, lifted);
    order
}

/// The format tag and version of [`Chain::to_text`]./// The format tag and version of [`Chain::to_text`].
const CHAIN_TAG: &str = "rasat-oracle";

impl Chain {
    /// The whole chain as text, so a model trained in one place can be read
    /// in another. Tab-separated like every ledger in this family, and
    /// dependency-free on purpose: the kit carries one dependency and a
    /// serialization crate is not going to be the second.
    ///
    /// It is the TRAINED MODEL that travels between hosts, not the log that
    /// made it — a few kilobytes instead of megabytes, and the same bytes
    /// whoever asks.
    pub fn to_text(&self) -> String {
        let mut out = format!("{CHAIN_TAG}\t1\n");
        out.push_str(&format!(
            "half-life\t{}\t{}\n",
            self.transition_half_life, self.frequency_half_life
        ));
        out.push_str(&format!("clock\t{}\n", self.clock));
        for (pick, mass) in &self.frequency {
            out.push_str(&format!(
                "f\t{}\t{}\t{}\n",
                flat(pick),
                mass.weight,
                mass.at
            ));
        }
        for (state, picks) in &self.transitions {
            for (pick, mass) in picks {
                out.push_str(&format!(
                    "t\t{}\t{}\t{}\t{}\n",
                    flat(state),
                    flat(pick),
                    mass.weight,
                    mass.at
                ));
            }
        }
        out
    }

    /// Read back what [`Chain::to_text`] wrote. An unknown tag or version is
    /// refused rather than guessed at: a model read wrong would not fail, it
    /// would quietly rank badly, which is the hardest kind of bug to see.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        match lines.next().map(|l| l.split('\t').collect::<Vec<_>>()) {
            Some(head) if head.first() == Some(&CHAIN_TAG) && head.get(1) == Some(&"1") => {}
            Some(head) => return Err(format!("not a version 1 {CHAIN_TAG}: {head:?}")),
            None => return Err("empty".into()),
        }
        let mut chain = Self::default();
        for (n, line) in lines.enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            let at = |i: usize| -> Result<&str, String> {
                f.get(i)
                    .copied()
                    .ok_or_else(|| format!("line {}: {} fields", n + 2, f.len()))
            };
            let num = |s: &str| -> Result<f64, String> {
                s.parse()
                    .map_err(|_| format!("line {}: {s:?} is not a number", n + 2))
            };
            let count = |s: &str| -> Result<u64, String> {
                s.parse()
                    .map_err(|_| format!("line {}: {s:?} is not a count", n + 2))
            };
            match f[0] {
                "half-life" => {
                    chain.transition_half_life = num(at(1)?)?.max(1e-9);
                    chain.frequency_half_life = num(at(2)?)?.max(1e-9);
                }
                "clock" => chain.clock = count(at(1)?)?,
                "f" => {
                    let mass = Mass {
                        weight: num(at(2)?)?,
                        at: count(at(3)?)?,
                    };
                    chain.frequency.insert(at(1)?.to_string(), mass);
                }
                "t" => {
                    let mass = Mass {
                        weight: num(at(3)?)?,
                        at: count(at(4)?)?,
                    };
                    chain
                        .transitions
                        .entry(at(1)?.to_string())
                        .or_default()
                        .insert(at(2)?.to_string(), mass);
                }
                other => return Err(format!("line {}: unknown row {other:?}", n + 2)),
            }
        }
        Ok(chain)
    }
}

/// Flatten a field for a one-line-per-event TSV: tabs and newlines become
/// spaces. Every app's log helper did this by hand; here it is once.
pub fn flat(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c == '\t' || c == '\n' || c == '\r' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

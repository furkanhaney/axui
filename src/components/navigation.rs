/// A navigation row's label size relative to the body text.
pub const NAV_LABEL_SCALE: f32 = 1.10;
/// Navigation rows are one contiguous sequence. Kept as a public zero for the application
/// shells that still call `add_space(NAV_ROW_GAP)` after each row.
pub const NAV_ROW_GAP: f32 = 0.0;

/// Why a control the user can SEE cannot act right now, and what would lift the block.
///
/// Build one only where the action is CONCEPTUALLY RELEVANT to what is on screen but is
/// currently refused. An action that makes no sense for this object is not blocked, it is
/// inapplicable, and an inapplicable action is not rendered at all — a row of grey controls
/// that could never apply teaches the user to ignore grey. See `docs/ui/availability.md`.
#[derive(Clone, Copy)]
pub struct Blocked<'a> {
    /// Why it is refused, in the user's terms: "This project is read-only".
    pub reason: &'a str,
    /// The step that would lift the block: "Make a local copy first". `None` ONLY when no
    /// user action can lift it — and a control the user can never unblock is usually a
    /// control that should not be on screen.
    pub remediation: Option<&'a str>,
}

/// What a control may do right now. Two RENDERED states — the third, inapplicable, is the
/// absence of the control.
pub enum Availability<'a> {
    /// The user can do this.
    Available,
    /// The user cannot do this yet, and this is why.
    Blocked(Blocked<'a>),
}

/// The availability gate: THE one hook that decides whether a control may act, and the only
/// way to read the click of one that may not.
///
/// Atlas deliberately does NOT use egui's native disabled state for a blocked action. A
/// widget rendered under `add_enabled(false, …)` is dropped from focus registration outright
/// — `interested_in_focus = w.enabled && …` in egui's `context.rs` — so a keyboard user
/// cannot reach it, cannot hover it, and is told nothing whatsoever, while a pointer user at
/// least gets `on_disabled_hover_text`. Greying a control out is the exact moment the UI owes
/// the user MORE information, so the state that hands them least is the wrong mechanism.
///
/// A blocked control here therefore stays a REAL control — enabled, focusable, hoverable,
/// clickable. It merely refuses, and says why. Disabling is a precision tool: it needs the
/// same justification a confirm dialog needs, which is why the reason is not optional.
///
/// The user-facing explanation for a blocked control: the reason, then the remediation as its
/// own paragraph. Separate from [`gate`] so the wording contract is pinned by a test rather
/// than by reading a `format!` inside a painting function.
pub fn blocked_help(blocked: &Blocked<'_>) -> String {
    match blocked.remediation {
        Some(next) => format!("{}\n\n{next}", blocked.reason),
        None => blocked.reason.to_owned(),
    }
}

/// The primary action button: accent-soft pill warming toward the accent on hover.
/// What the one dialog footer reported.
pub struct DialogFooter {
    pub primary_clicked: bool,
    pub secondary_clicked: bool,
}

/// Emphasis tier for a compact [`chip`].
pub enum ChipKind {
    /// Quiet glass; warms to the accent on hover (Reveal, Interp…).
    Neutral,
    /// Confirmed/success state: a durable positive assertion that remains reversible.
    Success,
    /// Destructive: muted at rest — the danger colour appears only on hover, so the bar
    /// isn't a row of permanent red alarms (Clear, Exclude).
    Danger,
}

/// Emphasis tier for a compact dashboard toolbar action.
///
/// `Copy`, carried over from the duplicate `toolbar.rs` twin this absorbed on 2026-08-20: a
/// fieldless emphasis tier that a caller has to clone to use twice is friction with no
/// meaning behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarActionKind {
    /// Ordinary action: quiet at rest, with a subtle neutral lift in tone on hover.
    Neutral,
    /// Active filter/toggle: soft accent fill and a durable accent ring.
    Selected,
    /// Destructive action: quiet at rest, danger color revealed on hover.
    Danger,
}

/// Semantic state families for [`compact_state_button`].
///
/// Both are true 24-point controls with identical geometry. `Accent` marks a selected/solo
/// state; `Completion` marks a durable finished state with the palette's success colour. Keeping
/// these as named families prevents callers from rebuilding state chrome from arbitrary colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompactStateButtonKind {
    /// Ordinary selectable state, accented while active.
    Accent(bool),
    /// Completion state, success-coloured while complete.
    Completion(bool),
}

/// Emphasis for [`icon_button_at`] — which of a surface's actions is the dominant intent.
pub enum IconButtonKind {
    /// The card's dominant action: a filled accent square. One per card, at most.
    Primary,
    /// The alternative destination: quiet glass that warms toward the accent on hover.
    Secondary,
}

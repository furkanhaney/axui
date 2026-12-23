//! Panels as OBJECTS, not paint recipes.
//!
//! `panel.rs` is twenty-five functions returning `Frame` — `raised_panel`, `editor_card`,
//! `fleet_machine_panel`. A `Frame` is a paint style: there is nothing there to close, hide,
//! collapse or restore. So every request to "add a close button" had no single place to land
//! and became one more bespoke control on one more surface, which is why after 2923 commits
//! no surface in the application could be dismissed by the person looking at it.
//!
//! A panel here has an identity, declared capabilities, and serializable state. The kit owns
//! the state and the restore semantics; the host owns durable storage, exactly as the
//! product-family contract says.
//!
//! Three laws are enforced by construction rather than by review:
//!
//! 1. **A capability that is not declared renders no affordance.** Never a greyed-out verb —
//!    a disabled control that cannot explain itself is a lying affordance.
//! 2. **Hide is not close.** Hide means the panel persists with its visibility off; close means
//!    this instance terminates. One glyph conflating them is how a user asks "did I just lose
//!    that?", which lands on the no-data-loss tenet.
//! 3. **Dismissal without restore is refused.** `hidden()` enumerates every hidden panel with
//!    its title, so a host cannot ship a hide verb without a surface that can bring it back.
//!    A dismissal the user cannot reverse is a trap, not a feature.

use std::collections::BTreeMap;
use std::sync::Mutex;
#[cfg(not(test))]
use std::sync::OnceLock;

/// What a panel permits. Undeclared verbs do not render.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelCaps {
    /// Visibility off; the panel and its state persist and can be restored.
    pub hide: bool,
    /// Content folds to the title bar; the panel keeps its slot.
    pub collapse: bool,
    /// Fills its container, other peers yield.
    pub maximize: bool,
    /// This instance terminates. Distinct from `hide` deliberately — see law 2.
    pub close: bool,
}

impl PanelCaps {
    /// The common layout panel: hideable and collapsible, never closable.
    #[must_use]
    pub const fn layout() -> Self {
        Self {
            hide: true,
            collapse: true,
            maximize: false,
            close: false,
        }
    }

    /// A panel that also takes over its container.
    #[must_use]
    pub const fn expandable() -> Self {
        Self {
            hide: true,
            collapse: true,
            maximize: true,
            close: false,
        }
    }

    /// A terminating instance — a document, a tab, a transient inspector.
    #[must_use]
    pub const fn closable() -> Self {
        Self {
            hide: false,
            collapse: false,
            maximize: false,
            close: true,
        }
    }

    #[must_use]
    pub const fn permits(self, verb: PanelVerb) -> bool {
        match verb {
            PanelVerb::Hide | PanelVerb::Show => self.hide,
            PanelVerb::Collapse | PanelVerb::Expand => self.collapse,
            PanelVerb::Maximize | PanelVerb::Restore => self.maximize,
            PanelVerb::Close => self.close,
        }
    }
}

/// The universal verb set. One vocabulary for every panel in every host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelVerb {
    Hide,
    Show,
    Collapse,
    Expand,
    Maximize,
    Restore,
    Close,
}

/// Serializable panel state. The kit owns the shape; the host persists it.
///
/// Every field is `Option<bool>`, and that is the whole point rather than a nicety. A plain
/// `hidden: false` cannot distinguish *the user showed this* from *nobody ever touched it*,
/// and those two must never be treated alike: a later release may freely change a DEFAULT and
/// may never silently overwrite a DECISION. `None` means the user has not spoken; `Some` means
/// they have, and it outranks any default the product later prefers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelState {
    pub hidden: Option<bool>,
    pub collapsed: Option<bool>,
    pub maximized: Option<bool>,
    pub closed: Option<bool>,
}

/// What a host prefers when the user has not spoken. Changing these is always safe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelDefaults {
    pub hidden: bool,
    pub collapsed: bool,
    pub maximized: bool,
}

impl PanelState {
    /// The value in force: the user's decision when one exists, otherwise the host's default.
    #[must_use]
    pub fn resolve(self, d: PanelDefaults) -> ResolvedPanel {
        ResolvedPanel {
            hidden: self.hidden.unwrap_or(d.hidden),
            collapsed: self.collapsed.unwrap_or(d.collapsed),
            maximized: self.maximized.unwrap_or(d.maximized),
            closed: self.closed.unwrap_or(false),
        }
    }

    /// True when the user has expressed any intent about this panel at all. A change that would
    /// alter one of these has to say so — never break silently.
    #[must_use]
    pub const fn user_has_spoken(self) -> bool {
        self.hidden.is_some()
            || self.collapsed.is_some()
            || self.maximized.is_some()
            || self.closed.is_some()
    }
}

/// The values actually in force this frame, after decisions outrank defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResolvedPanel {
    pub hidden: bool,
    pub collapsed: bool,
    pub maximized: bool,
    pub closed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenPanel {
    pub id: String,
    pub title: String,
}

#[derive(Default)]
struct Registry {
    state: BTreeMap<String, PanelState>,
    title: BTreeMap<String, String>,
    caps: BTreeMap<String, PanelCaps>,
}

/// A test has one of its own, which no other can restore a layout into.
#[cfg(test)]
fn registry() -> &'static Mutex<Registry> {
    thread_local! {
        static R: &'static Mutex<Registry> = Box::leak(Box::default());
    }
    R.with(|registry| *registry)
}
#[cfg(not(test))]
fn registry() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Registry::default()))
}

/// Declare a panel. Idempotent — call it every frame from the surface that owns the panel, so
/// the registry always reflects what actually exists rather than what once did.
pub fn declare(id: crate::components::labels::Id<'_>, title: &str, caps: PanelCaps) {
    let id = id.0;
    let mut r = registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    r.title.insert(id.to_owned(), title.to_owned());
    r.caps.insert(id.to_owned(), caps);
    r.state.entry(id.to_owned()).or_default();
}

#[must_use]
/// One panel's state, or the default for an id that has never been
/// [`declare`]d — asking about an unknown panel is a normal
/// startup-ordering event, not an error.
pub fn state(id: &str) -> PanelState {
    let r = registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    r.state.get(id).copied().unwrap_or_default()
}

/// Apply a verb. Returns false and changes nothing when the panel never declared the
/// capability — a host cannot drive a verb it did not offer, so a stray keybinding or command
/// palette entry cannot hide something that renders no way back.
pub fn apply(id: &str, verb: PanelVerb) -> bool {
    let mut r = registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(caps) = r.caps.get(id).copied() else {
        return false;
    };
    if !caps.permits(verb) {
        return false;
    }
    let s = r.state.entry(id.to_owned()).or_default();
    // Every arm writes Some(_): driving a verb IS the user speaking, and from here on the
    // value outranks whatever default the product later prefers.
    match verb {
        PanelVerb::Hide => s.hidden = Some(true),
        PanelVerb::Show => s.hidden = Some(false),
        PanelVerb::Collapse => s.collapsed = Some(true),
        PanelVerb::Expand => s.collapsed = Some(false),
        PanelVerb::Maximize => s.maximized = Some(true),
        PanelVerb::Restore => s.maximized = Some(false),
        PanelVerb::Close => s.closed = Some(true),
    }
    true
}

/// Every hidden panel, with the title a restore surface shows. Law 3: a host that offers hide
/// must render this somewhere, or the user has been given a one-way door.
#[must_use]
/// Every panel currently hidden, with the title to show in a "restore" menu.
///
/// A panel with no registered title falls back to its id rather than being skipped: an
/// entry the user can restore under an ugly name beats a panel that vanished with no way
/// back.
pub fn hidden() -> Vec<HiddenPanel> {
    let r = registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    r.state
        .iter()
        .filter(|(_, s)| s.hidden == Some(true))
        .map(|(id, _)| HiddenPanel {
            id: id.clone(),
            title: r.title.get(id).cloned().unwrap_or_else(|| id.clone()),
        })
        .collect()
}

/// The full serializable set, for a host writing durable storage.
#[must_use]
/// A copy of every panel's state, for persisting a layout or restoring one at startup.
pub fn snapshot() -> BTreeMap<String, PanelState> {
    registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .state
        .clone()
}

/// Restore durable storage on launch. Unknown ids are kept: a panel may declare itself later
/// in the frame than the restore runs, and dropping its state would silently discard a
/// decision the user made — the intent ledger outlives the widget.
pub fn restore(saved: BTreeMap<String, PanelState>) {
    let mut r = registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for (id, s) in saved {
        r.state.insert(id, s);
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

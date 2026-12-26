//! What of `palette` is drawn with egui, for apps written to egui itself.
use super::*;
use egui::Color32;
use std::sync::OnceLock;

impl SystemThemes {
    /// The id for an explicit desktop preference.
    #[must_use]
    pub const fn resolve(self, os: egui::Theme) -> u8 {
        match os {
            egui::Theme::Light => self.light,
            egui::Theme::Dark => self.dark,
        }
    }

    /// The id for the desktop preference this context is seeing right now. Cheap enough to
    /// call every frame, which is how a host picks up a preference changed while it runs.
    #[must_use]
    pub fn for_ctx(self, ctx: &egui::Context) -> u8 {
        self.resolve(os_theme(ctx))
    }
}

/// What the operating system is asking for, as far as this process can tell.
///
/// Three sources, in falling order of authority:
///
/// 1. `Context::system_theme`, the preference the windowing layer reported. Right answer
///    where it exists — and it does not exist on Linux: winit 0.30 implements
///    `system_theme()` for Windows and macOS and returns a hardcoded `None` for the whole
///    Linux backend (`platform_impl/linux/mod.rs`), so egui asks and is told nothing.
/// 2. The XDG desktop portal, which is where a Linux desktop actually keeps the answer, and
///    which reported `prefer-dark` on the very session where step 1 returned `None`. See
///    [`desktop_portal_theme`] for why it is a subprocess and what that costs.
/// 3. `Context::theme`, which always answers — resolving egui's own `ThemePreference` and
///    falling back to Dark. It is last rather than first because a host that has set a
///    `ThemePreference` of its own would otherwise be told its own answer back.
#[must_use]
///
/// The desktop's light/dark preference, by the most reliable route available: egui's own
/// detection, then the XDG desktop portal on Linux, then egui's current theme as a floor.
///
/// The portal fallback exists because `system_theme()` returns `None` on most Linux
/// desktops — the compositor never tells the window. Without it a GNOME user in dark mode
/// got a light application and no setting explaining why.
pub fn os_theme(ctx: &egui::Context) -> egui::Theme {
    ctx.system_theme()
        .or_else(desktop_portal_theme)
        .unwrap_or_else(|| ctx.theme())
}

/// The Linux desktop's colour-scheme preference, read from the XDG desktop portal —
/// `org.freedesktop.appearance`'s `color-scheme`, whose values are 0 no preference, 1 prefer
/// dark, 2 prefer light. `None` on any other platform, and on a Linux session with no portal.
///
/// **Why a subprocess.** Speaking D-Bus in-process means a `zbus` dependency, and this crate
/// has exactly one dependency — egui — on purpose (portability finding #4 exists because of
/// what a second one cost). `gdbus` ships with glib, so it is present anywhere a portal is.
/// The kit is not the place to decide that a design-system crate now links a D-Bus stack.
///
/// **Why it is read once.** A subprocess per frame is not affordable, so the answer is cached
/// for the life of the process. The consequence is stated plainly: a desktop switched from
/// light to dark WHILE an app is running is not followed until that app restarts. Following
/// it live means subscribing to the portal's `SettingChanged` signal, which is the D-Bus
/// dependency this function exists to avoid. Starting in the right theme is the whole of what
/// is offered here, and it is the part that was actually broken.
#[must_use]
/// Linux only: read `org.freedesktop.appearance color-scheme` from the XDG desktop portal.
/// `None` everywhere else, and `None` on Linux when no portal answers.
///
/// Cached for the process. The portal is a D-Bus round trip and the answer does not change
/// often enough to justify paying for it per frame — a user who switches the desktop theme
/// mid-session restarts, which is also true of every other application they own.
pub fn desktop_portal_theme() -> Option<egui::Theme> {
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
    #[cfg(target_os = "linux")]
    {
        static CACHED: OnceLock<Option<egui::Theme>> = OnceLock::new();
        *CACHED.get_or_init(|| parse_portal_color_scheme(&read_portal_color_scheme()?))
    }
}

/// `gdbus` prints the variant, not the number: a `prefer-dark` reply arrives as the literal
/// `(<uint32 1>,)`. Split out from the call so the shape can be tested without a session bus.
#[cfg(any(test, target_os = "linux"))]
pub(super) fn parse_portal_color_scheme(reply: &str) -> Option<egui::Theme> {
    // The LAST digit run, not the first: `uint32` carries digits of its own, and a parser
    // that reached for the first one would read every reply as the type name's `32`.
    let value = reply
        .rsplit(|c: char| !c.is_ascii_digit())
        .find(|run| !run.is_empty())?;
    match value.parse::<u32>().ok()? {
        1 => Some(egui::Theme::Dark),
        2 => Some(egui::Theme::Light),
        // 0 is "no preference", and so is anything a future portal adds. Saying nothing lets
        // the caller fall through to its own default rather than inventing a preference.
        _ => None,
    }
}

/// egui's stock `Visuals` for a theme id, carrying the kit's own surface roles.
///
/// egui paints things the kit does not: the `CentralPanel` backdrop, stock windows, the
/// `extreme_bg_color` behind text edits and scroll troughs. Left at egui's defaults they are
/// a DIFFERENT grey from `palette.bg`/`panel`/`well`, and the seam shows wherever a stock
/// widget sits beside a kit one.
///
/// This lived as `apply_theme` on `StudioApp` until `source/system-monitor` — a second
/// application on a frozen copy of the kit — needed the same bridge and had nowhere to get
/// it. The values are Studio's, moved rather than redesigned. Shadows are cleared on both
/// themes because the kit's own surfaces carry their elevation in fill and edge, and a stock
/// shadow under one of them reads as a second, contradictory depth system.
///
/// A caller owns WHEN to push this (`ctx.set_visuals`) and any app-specific override on top;
/// the kit owns only what the theme means.
#[must_use]
/// egui's own [`Visuals`](egui::Visuals) reconciled with a kit palette, for the stock
/// widgets the kit does not replace.
///
/// Shadows are removed outright. egui's defaults blur under a surface that already carries
/// a hairline edge, and the two read as a rendering fault rather than as depth — the kit
/// separates surfaces with `edge`, not with shadow.
pub fn visuals(theme: u8) -> egui::Visuals {
    let p = palette(theme);
    let mut visuals = if p.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.panel;
    visuals.extreme_bg_color = p.well;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    // Selected text, found text and what stays pressed, which egui would show in its own blue.
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = egui::Stroke::new(1.0, p.accent);
    scene_palette::apply(&mut visuals);
    visuals
}

/// Deterministic per-instance accent off a CLASS color, for telling apart same-class
/// instances that legitimately share one base hue (e.g. two entities both labeled "red
/// blood cell", one occluding the other). `index` 0 always returns `base` unchanged — the
/// first/only instance of a class never shifts, so a lone-instance class is pixel-identical
/// to before this existed. Every other index nudges HSV value (brightness) and saturation
/// within a small **±10% band**, so the class hue stays the dominant, obvious signal and
/// only a subtle lightness/richness difference separates instances. The per-index offset
/// is spread via the golden-ratio conjugate (irrational step) so consecutive indices don't
/// alias onto similar shifts the way `index / N` would for small `N`.
///
/// Deterministic and pure: same `(base, index)` always returns the same color; no randomness,
/// no global state.
pub fn instance_accent(base: Color32, index: usize) -> Color32 {
    if index == 0 {
        return base;
    }
    const BAND: f32 = 0.10; // ±10%
    const GOLDEN_CONJUGATE: f32 = 0.618_034;
    // fract(index * φ⁻¹) is well-spread in [0,1) for consecutive indices (low-discrepancy).
    let t = (index as f32 * GOLDEN_CONJUGATE).fract();
    let delta = (t - 0.5) * 2.0 * BAND; // in [-BAND, +BAND]
    let mut hsva = egui::ecolor::Hsva::from(base);
    hsva.v = (hsva.v + delta).clamp(0.0, 1.0);
    hsva.s = (hsva.s + delta * 0.5).clamp(0.0, 1.0); // half-strength on saturation
    Color32::from(hsva)
}

#[cfg(target_os = "linux")]
pub(super) fn read_portal_color_scheme() -> Option<String> {
    let output = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.ReadOne",
            "org.freedesktop.appearance",
            "color-scheme",
        ])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

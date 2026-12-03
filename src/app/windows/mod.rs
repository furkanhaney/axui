//! Shared desktop window discovery and activation via org.rasat.Windows.
//!
//! The shell extension remains in Launcher; every app uses this one client.
//! Blocking desktop calls have a one-second bus timeout: call them off the UI
//! thread. Unsupported hosts report unavailable rather than an empty desktop.

/// One running window, as the shell reports them: most-recently-used first,
/// all workspaces — the same order Alt+Tab reasons in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppWindow {
    pub id: u64,
    pub class: String,
    pub title: String,
    pub focus: bool,
}

/// Parse `busctl --json=short` output of org.rasat.Windows.List: the payload is a
/// JSON string inside busctl's JSON envelope. ANY malformation is an empty list —
/// a broken seam must degrade to launch-always, never to a crash.
pub fn parse_windows(busctl_json: &str) -> Vec<AppWindow> {
    parse_windows_result(busctl_json).unwrap_or_default()
}

fn parse_windows_result(busctl_json: &str) -> Result<Vec<AppWindow>, String> {
    let envelope: serde_json::Value = serde_json::from_str(busctl_json)
        .map_err(|error| format!("Invalid window-service reply: {error}"))?;
    let payload = envelope["data"][0]
        .as_str()
        .ok_or_else(|| "Window-service reply has no window list".to_owned())?;
    let list: serde_json::Value =
        serde_json::from_str(payload).map_err(|error| format!("Invalid window list: {error}"))?;
    let items = list
        .as_array()
        .ok_or_else(|| "Window-service window list is not an array".to_owned())?;
    Ok(items
        .iter()
        .filter_map(|w| {
            Some(AppWindow {
                id: w["id"].as_u64()?,
                class: w["class"].as_str()?.to_string(),
                title: w["title"].as_str().unwrap_or_default().to_string(),
                focus: w["focus"].as_bool().unwrap_or(false),
            })
        })
        .collect())
}

/// Ask the seam what windows exist. One short-timeout busctl round trip at
/// summon time; any failure is the empty list.
pub fn query_windows() -> Vec<AppWindow> {
    query_windows_result().unwrap_or_default()
}

/// Query the window service, preserving unavailable and malformed-reply errors
/// so a switcher can distinguish failure from a desktop with no open windows.
#[cfg(target_os = "linux")]
pub fn query_windows_result() -> Result<Vec<AppWindow>, String> {
    let output = std::process::Command::new("busctl")
        .args([
            "--user",
            "--timeout=1",
            "--json=short",
            "call",
            "org.rasat.Windows",
            "/org/rasat/Windows",
            "org.rasat.Windows",
            "List",
        ])
        .output()
        .map_err(|error| format!("Window service unavailable: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Window service unavailable: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    parse_windows_result(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(not(target_os = "linux"))]
pub fn query_windows_result() -> Result<Vec<AppWindow>, String> {
    Err("Window switching is unavailable on this host".to_owned())
}

/// Focus a window through the seam. `false` on any failure — the caller falls
/// back to spawning, and the bar still never does nothing.
#[cfg(target_os = "linux")]
pub fn activate_window(id: u64) -> bool {
    let output = std::process::Command::new("busctl")
        .args([
            "--user",
            "--timeout=1",
            "--json=short",
            "call",
            "org.rasat.Windows",
            "/org/rasat/Windows",
            "org.rasat.Windows",
            "Activate",
            "t",
            &id.to_string(),
        ])
        .output();
    match output {
        Ok(out) if out.status.success() => {
            serde_json::from_str::<serde_json::Value>(&String::from_utf8_lossy(&out.stdout))
                .is_ok_and(|v| v["data"][0].as_bool().unwrap_or(false))
        }
        _ => false,
    }
}

#[cfg(not(target_os = "linux"))]
pub fn activate_window(_id: u64) -> bool {
    false
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

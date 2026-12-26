//! App-owned factories and lifecycle for pages retained inside a shared host.
//!
//! This does not launch processes or decide which apps a host carries. A host
//! supplies real registrations, selects a page, and calls its normal KitApp API.

use super::{AppSpec, Harness, KitApp, Renderer};
use crate::app::hosted::{self, Host, Maker, Registration, Shelf};
use eframe::Storage as _;
use std::ffi::OsString;

/// Native rendering handles plus this application's isolated persisted state.
///
/// Constructors must read `storage` here, not `creation.storage`: eframe's
/// CreationContext has private native handles and cannot safely be cloned with
/// a replacement storage reference. Existing constructors can share a private
/// constructor taking their rendering context and storage as separate arguments.
pub struct HostContext<'a, 's> {
    pub creation: &'a eframe::CreationContext<'s>,
    pub storage: Option<&'a dyn eframe::Storage>,
}

pub type AppFactory =
    for<'a, 's> fn(HostContext<'a, 's>, Harness, Vec<OsString>) -> Result<Box<dyn KitApp>, String>;

/// A real application entrypoint. Construction errors stay errors; registering
/// an app never manufactures a placeholder page or claims missing capabilities.
#[derive(Clone, Copy)]
pub struct AppRegistration {
    pub spec: AppSpec,
    pub create: AppFactory,
    /// Exact unscoped keys owned by this app in a previous embedding host.
    /// Empty for apps without such history; never list another app's keys.
    pub legacy_keys: &'static [&'static str],
}

fn migration_key(app_id: &str) -> String {
    format!("rasat.hosted.migrated:{}:{app_id}", app_id.len())
}

fn storage_key(app_id: &str, key: &str) -> String {
    // Length-delimiting identity also isolates arbitrary keys containing colons.
    format!("rasat.hosted:{}:{app_id}{key}", app_id.len())
}

/// Writable per-application view of the host's durable storage. Construction and
/// save use exactly the same key mapping; no unscoped fallback aliases state.
pub struct NamespacedStorage<'a> {
    app_id: &'a str,
    storage: &'a mut dyn eframe::Storage,
}

impl<'a> NamespacedStorage<'a> {
    pub fn new(app_id: &'a str, storage: &'a mut dyn eframe::Storage) -> Self {
        Self { app_id, storage }
    }
}

impl eframe::Storage for NamespacedStorage<'_> {
    fn get_string(&self, key: &str) -> Option<String> {
        self.storage.get_string(&storage_key(self.app_id, key))
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.storage
            .set_string(&storage_key(self.app_id, key), value);
    }
    fn flush(&mut self) {
        self.storage.flush();
    }
}

// Only an immutable Storage reference is exposed during app construction.
struct ReadStorage<'a> {
    app_id: &'a str,
    storage: &'a dyn eframe::Storage,
    legacy_keys: &'static [&'static str],
    migrating: bool,
}
impl eframe::Storage for ReadStorage<'_> {
    fn get_string(&self, key: &str) -> Option<String> {
        self.storage
            .get_string(&storage_key(self.app_id, key))
            .or_else(|| {
                (self.migrating && self.legacy_keys.contains(&key))
                    .then(|| self.storage.get_string(key))
                    .flatten()
            })
    }
    fn set_string(&mut self, _key: &str, _value: String) {
        unreachable!("construction storage is exposed read-only")
    }
    fn flush(&mut self) {
        unreachable!("construction storage is exposed read-only")
    }
}

/// One retained page. It forwards the full eframe and Kit contracts rather than
/// wrapping a second renderer. The outer host owns foreground selection, close
/// routing, and calling background_tick for pages behind the foreground.
pub struct HostedApp {
    spec: AppSpec,
    inner: Box<dyn KitApp>,
    legacy_values: Vec<(String, String)>,
    shelf: Shelf,
}

impl HostedApp {
    /// Takes an [`AppRegistration`] or a neutral [`Registration`].
    pub fn create(
        registration: impl Into<Registration>,
        creation: &eframe::CreationContext<'_>,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Result<Self, String> {
        let registration = registration.into();
        if registration.spec.renderer == Renderer::Wgpu {
            #[cfg(feature = "wgpu")]
            let available = creation.wgpu_render_state.is_some();
            #[cfg(not(feature = "wgpu"))]
            let available = false;
            if !available {
                return Err(format!("{} requires a Wgpu host", registration.spec.name));
            }
        }
        // What the standalone runner gives an app before `new`, minus the shared fonts
        // and theme the host already installed: the app's own named faces (a family of
        // its own, so no other app's text changes).
        for face in registration.spec.fonts {
            creation
                .egui_ctx
                .add_font(egui::epaint::text::FontInsert::new(
                    face.name,
                    egui::FontData::from_static(face.bytes),
                    vec![egui::epaint::text::InsertFontFamily {
                        family: egui::FontFamily::Name(face.family.into()),
                        priority: egui::epaint::text::FontPriority::Highest,
                    }],
                ));
        }
        let waker = hosted::waker_of(&creation.egui_ctx);
        let shelf = Shelf::of(&registration.spec, &harness, waker);
        Self::enter(registration, shelf.clone(), creation.storage, |storage| {
            let host = HostContext { creation, storage };
            match registration.create {
                Maker::Toolkit(create) => create(host, harness, args),
                Maker::Neutral(create) => {
                    let host = Host::with(&host, shelf);
                    let app = hosted::started(&registration.spec, create, &host, harness, args);
                    Ok(hosted::listed(app?))
                }
            }
        })
    }

    /// What every window does around making a guest: its values are read under
    /// its own name, and its palettes installed (ids of its own).
    pub(in crate::app) fn enter(
        registration: Registration,
        shelf: Shelf,
        storage: Option<&dyn eframe::Storage>,
        make: impl FnOnce(Option<&dyn eframe::Storage>) -> Result<Box<dyn KitApp>, String>,
    ) -> Result<Self, String> {
        if registration.spec.app_id.is_empty() {
            return Err("hosted application requires a stable app_id".into());
        }
        let storage = storage.map(|storage| ReadStorage {
            app_id: registration.spec.app_id,
            storage,
            legacy_keys: registration.legacy_keys,
            migrating: storage
                .get_string(&migration_key(registration.spec.app_id))
                .is_none(),
        });
        let legacy_values = storage
            .as_ref()
            .filter(|s| s.migrating)
            .map(|s| {
                s.legacy_keys
                    .iter()
                    .filter_map(|key| {
                        s.storage
                            .get_string(key)
                            .map(|value| ((*key).to_owned(), value))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if let Some(palettes) = registration.spec.host_palettes {
            crate::design::palette::install_host_palettes(palettes);
        }
        let inner = make(storage.as_ref().map(|s| s as &dyn eframe::Storage))?;
        Ok(Self {
            spec: registration.spec,
            inner,
            legacy_values,
            shelf,
        })
    }

    pub fn spec(&self) -> &AppSpec {
        &self.spec
    }
    /// Waits until what the app gave to be stored is.
    pub(in crate::app) fn finish(&self) {
        self.shelf.finish();
    }
}

/// Runs an [`AppRegistration`]'s constructor in a window that is not the
/// toolkit's. It is handed an empty one that is never shown, because eframe makes
/// its context no other way. A [`Registration::new`] needs none of this.
#[cfg(all(
    feature = "own-backend",
    not(any(target_os = "android", target_arch = "wasm32"))
))]
pub(in crate::app) fn create_unseen(
    create: AppFactory,
    storage: Option<&dyn eframe::Storage>,
    harness: Harness,
    args: Vec<OsString>,
) -> Result<Box<dyn KitApp>, String> {
    let creation = eframe::CreationContext::_new_kittest(egui::Context::default());
    let host = HostContext {
        creation: &creation,
        storage,
    };
    create(host, harness, args)
}

/// Whether the page being drawn is a guest in another app's window.
pub(in crate::app) fn is_guest(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new(GUEST)))
        .unwrap_or(false)
}
const GUEST: &str = "axui.hosted.guest";

impl eframe::App for HostedApp {
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        self.inner.as_any_mut()
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Put back after, as the window's own app goes on around its guest.
        let key = egui::Id::new(GUEST);
        let outer = is_guest(ctx);
        ctx.data_mut(|d| d.insert_temp(key, true));
        self.inner.update(ctx, frame);
        ctx.data_mut(|d| d.insert_temp(key, outer));
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let mut namespace = NamespacedStorage::new(self.spec.app_id, storage);
        for (key, value) in &self.legacy_values {
            if namespace.get_string(key).is_none() {
                namespace.set_string(key, value.clone());
            }
        }
        self.inner.save(&mut namespace);
        storage.set_string(&migration_key(self.spec.app_id), "v1".into());
        self.legacy_values.clear();
        self.shelf.finish();
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.inner.on_exit(gl);
        self.shelf.finish();
    }
    fn auto_save_interval(&self) -> std::time::Duration {
        self.inner.auto_save_interval()
    }
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.inner.clear_color(visuals)
    }
    fn persist_egui_memory(&self) -> bool {
        self.inner.persist_egui_memory()
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.inner.raw_input_hook(ctx, input);
    }
}

impl KitApp for HostedApp {
    fn neutral(&mut self) -> Option<&mut dyn crate::app::hosted::App> {
        self.inner.neutral()
    }
    fn before_titlebar(&mut self, ctx: &egui::Context) {
        self.inner.before_titlebar(ctx);
    }
    fn work_tabs(&self) -> Option<Vec<crate::components::tabs::HorizontalTab<'_>>> {
        self.inner.work_tabs()
    }
    fn on_work_tab(
        &mut self,
        ctx: &egui::Context,
        action: crate::components::tabs::HorizontalTabAction,
    ) {
        self.inner.on_work_tab(ctx, action);
    }
    fn work_tab_add(&self) -> Option<String> {
        self.inner.work_tab_add()
    }
    fn work_tab_menu(&self) -> Option<crate::components::tabs::TabMenu> {
        self.inner.work_tab_menu()
    }
    fn on_work_tab_command(
        &mut self,
        ctx: &egui::Context,
        index: usize,
        command: crate::components::tabs::TabCommand,
    ) {
        self.inner.on_work_tab_command(ctx, index, command);
    }
    fn language(&self) -> Option<crate::text::strings::Lang> {
        self.inner.language()
    }

    fn applications(&self) -> Option<Vec<crate::components::titlebar::OpenApp<'_>>> {
        self.inner.applications()
    }
    fn on_application(&mut self, id: u64) {
        self.inner.on_application(id);
    }

    fn open_args(&mut self, args: Vec<std::ffi::OsString>) {
        self.inner.open_args(args);
    }
    fn on_activate(&mut self, ctx: &egui::Context) {
        self.inner.on_activate(ctx);
    }
    fn on_close(&mut self, ctx: &egui::Context) {
        self.inner.on_close(ctx);
    }
    fn background_tick(&mut self, ctx: &egui::Context) {
        self.inner.background_tick(ctx);
    }
    fn menus(&self) -> Vec<crate::components::menu::Menu<'_>> {
        self.inner.menus()
    }
    fn on_menu(&mut self, id: &str) {
        self.inner.on_menu(id);
    }
    fn tabs(&self) -> Vec<crate::components::menu::Tab<'_>> {
        self.inner.tabs()
    }
    fn on_tab(&mut self, id: &str) {
        self.inner.on_tab(id);
    }
    fn titlebar_search(&self) -> Option<crate::components::titlebar::Search<'_>> {
        self.inner.titlebar_search()
    }
    fn titlebar_federator(&self) -> Option<&crate::components::search::Federator> {
        self.inner.titlebar_federator()
    }
    fn titlebar_search_context(&self) -> crate::components::search::Context {
        self.inner.titlebar_search_context()
    }
    fn on_titlebar_hit(&mut self, hit: crate::components::search::Hit) {
        self.inner.on_titlebar_hit(hit);
    }
    fn titlebar_scope(&self) -> Option<crate::components::shell::Scope<'_>> {
        self.inner.titlebar_scope()
    }
    fn on_titlebar_scope(&mut self, event: crate::components::shell::ShellEvent) {
        self.inner.on_titlebar_scope(event);
    }
    fn titlebar_controls_width(&self) -> f32 {
        self.inner.titlebar_controls_width()
    }
    fn titlebar_controls(&self, ui: &mut egui::Ui, rect: egui::Rect) -> Option<String> {
        self.inner.titlebar_controls(ui, rect)
    }
    fn on_titlebar_control(&mut self, action: &str) {
        self.inner.on_titlebar_control(action);
    }
    fn on_titlebar_search(&mut self, value: String, submitted: bool) {
        self.inner.on_titlebar_search(value, submitted);
    }
    fn dirty(&self) -> bool {
        self.inner.dirty() || self.shelf.unsaved()
    }
    fn shows_dirty(&self) -> bool {
        self.inner.shows_dirty() || self.shelf.failed()
    }
    fn mark(&self) -> crate::components::titlebar::Mark<'_> {
        self.inner.mark()
    }
    fn windowed(&self) -> bool {
        self.inner.windowed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::{App, Storage};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Memory(HashMap<String, String>);
    impl Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn flush(&mut self) {}
    }
    struct Probe {
        state: String,
        events: Arc<Mutex<Vec<&'static str>>>,
    }
    impl Probe {
        fn record(&self, event: &'static str) {
            self.events.lock().unwrap().push(event);
        }
    }
    impl App for Probe {
        fn update(&mut self, _: &egui::Context, _: &mut eframe::Frame) {
            self.record("update");
        }
        fn save(&mut self, storage: &mut dyn Storage) {
            storage.set_string("app", self.state.clone());
        }
        fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
            self.record("exit");
        }
        fn raw_input_hook(&mut self, _: &egui::Context, _: &mut egui::RawInput) {
            self.record("input");
        }
        fn auto_save_interval(&self) -> std::time::Duration {
            std::time::Duration::from_secs(7)
        }
        fn persist_egui_memory(&self) -> bool {
            false
        }
        fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
            [0.1, 0.2, 0.3, 1.0]
        }
    }
    impl KitApp for Probe {
        fn on_activate(&mut self, _: &egui::Context) {
            self.record("activate");
        }
        fn on_close(&mut self, _: &egui::Context) {
            self.record("close");
        }
        fn background_tick(&mut self, _: &egui::Context) {
            self.record("background");
        }
        fn on_menu(&mut self, _: &str) {
            self.record("menu");
        }
        fn on_titlebar_search(&mut self, _: String, _: bool) {
            self.record("search");
        }
        fn dirty(&self) -> bool {
            true
        }
        fn titlebar_controls_width(&self) -> f32 {
            23.0
        }
    }
    fn factory(
        host: HostContext<'_, '_>,
        _: Harness,
        args: Vec<OsString>,
    ) -> Result<Box<dyn KitApp>, String> {
        let events = host.creation.egui_ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Arc<Mutex<Vec<&'static str>>>>(egui::Id::new("events"))
                .clone()
        });
        Ok(Box::new(Probe {
            state: host
                .storage
                .and_then(|s| s.get_string("app"))
                .unwrap_or_else(|| args[0].to_string_lossy().into_owned()),
            events,
        }))
    }
    fn registration(app_id: &'static str) -> AppRegistration {
        AppRegistration {
            spec: AppSpec {
                app_id,
                ..AppSpec::default()
            },
            create: factory,
            legacy_keys: &[],
        }
    }
    fn harness() -> Harness {
        Harness::parse(|_| None)
    }

    #[test]
    fn two_apps_restore_and_save_the_same_key_without_overwriting_each_other() {
        let mut storage = Memory::default();
        storage.set_string("app", "host-owned".into());
        let ctx = egui::Context::default();
        let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
        cc.storage = Some(&storage);
        let mut a =
            HostedApp::create(registration("app.a"), &cc, harness(), vec!["alpha".into()]).unwrap();
        let mut b =
            HostedApp::create(registration("app.b"), &cc, harness(), vec!["beta".into()]).unwrap();
        a.save(&mut storage);
        b.save(&mut storage);
        assert_eq!(storage.get_string("app").as_deref(), Some("host-owned"));
        assert_eq!(
            NamespacedStorage::new("app.a", &mut storage)
                .get_string("app")
                .as_deref(),
            Some("alpha")
        );
        assert_eq!(
            NamespacedStorage::new("app.b", &mut storage)
                .get_string("app")
                .as_deref(),
            Some("beta")
        );
        // Reconstruction must read each namespace, not the host's raw `app` key.
        let mut cc = eframe::CreationContext::_new_kittest(ctx);
        cc.storage = Some(&storage);
        let mut a = HostedApp::create(
            registration("app.a"),
            &cc,
            harness(),
            vec!["wrong-a".into()],
        )
        .unwrap();
        let mut b = HostedApp::create(
            registration("app.b"),
            &cc,
            harness(),
            vec!["wrong-b".into()],
        )
        .unwrap();
        a.save(&mut storage);
        b.save(&mut storage);
        assert_eq!(
            NamespacedStorage::new("app.a", &mut storage)
                .get_string("app")
                .as_deref(),
            Some("alpha")
        );
        assert_eq!(
            NamespacedStorage::new("app.b", &mut storage)
                .get_string("app")
                .as_deref(),
            Some("beta")
        );
        assert_ne!(storage_key("a", "bc"), storage_key("ab", "c"));
    }

    #[test]
    fn legacy_migration_is_explicit_preserves_values_and_runs_once() {
        let mut storage = Memory::default();
        storage.set_string("app", "old-app".into());
        storage.set_string("extra", "opaque:preserve-verbatim".into());
        storage.set_string("foreign", "other-app".into());
        let mut reg = registration("migrated");
        reg.legacy_keys = &["app", "extra"];
        let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        cc.storage = Some(&storage);
        let mut page = HostedApp::create(reg, &cc, harness(), vec!["fresh".into()]).unwrap();
        page.save(&mut storage);
        assert_eq!(
            storage
                .get_string(&storage_key("migrated", "app"))
                .as_deref(),
            Some("old-app")
        );
        assert_eq!(
            storage
                .get_string(&storage_key("migrated", "extra"))
                .as_deref(),
            Some("opaque:preserve-verbatim")
        );
        assert!(storage
            .get_string(&storage_key("migrated", "foreign"))
            .is_none());
        assert_eq!(storage.get_string("foreign").as_deref(), Some("other-app"));
        assert_eq!(storage.get_string("app").as_deref(), Some("old-app"));
        assert!(storage.get_string(&migration_key("migrated")).is_some());
        // A later absent namespaced key must not resurrect stale global state.
        storage.0.remove(&storage_key("migrated", "app"));
        let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        cc.storage = Some(&storage);
        let mut page = HostedApp::create(reg, &cc, harness(), vec!["fresh".into()]).unwrap();
        page.save(&mut storage);
        assert_eq!(
            storage
                .get_string(&storage_key("migrated", "app"))
                .as_deref(),
            Some("fresh")
        );
    }

    #[test]
    fn existing_namespaced_value_wins_over_legacy_even_before_marker() {
        let mut storage = Memory::default();
        storage.set_string("app", "obsolete".into());
        NamespacedStorage::new("partial", &mut storage).set_string("app", "current".into());
        let mut reg = registration("partial");
        reg.legacy_keys = &["app"];
        let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        cc.storage = Some(&storage);
        let mut page = HostedApp::create(reg, &cc, harness(), vec!["wrong".into()]).unwrap();
        page.save(&mut storage);
        assert_eq!(
            storage
                .get_string(&storage_key("partial", "app"))
                .as_deref(),
            Some("current")
        );
    }

    #[test]
    fn retained_page_receives_host_lifecycle_and_preserves_app_policy() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut page =
            HostedApp::create(registration("page"), &cc, harness(), vec!["state".into()]).unwrap();
        page.on_activate(&ctx);
        page.background_tick(&ctx);
        page.raw_input_hook(&ctx, &mut egui::RawInput::default());
        page.update(&ctx, &mut eframe::Frame::_new_kittest());
        page.on_menu("save");
        page.on_titlebar_search("query".into(), true);
        page.on_close(&ctx);
        page.on_exit(None);
        let events = ctx.data(|d| {
            d.get_temp::<Arc<Mutex<Vec<&'static str>>>>(egui::Id::new("events"))
                .unwrap()
        });
        assert_eq!(
            *events.lock().unwrap(),
            [
                "activate",
                "background",
                "input",
                "update",
                "menu",
                "search",
                "close",
                "exit"
            ]
        );
        assert!(page.dirty());
        assert!(!page.persist_egui_memory());
        assert_eq!(page.auto_save_interval(), std::time::Duration::from_secs(7));
        assert_eq!(page.titlebar_controls_width(), 23.0);
        assert_eq!(
            page.clear_color(&egui::Visuals::default()),
            [0.1, 0.2, 0.3, 1.0]
        );
    }

    #[test]
    fn missing_renderer_or_failed_constructor_is_an_error_not_a_page() {
        let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        let mut reg = registration("gpu");
        reg.spec.renderer = Renderer::Wgpu;
        assert!(HostedApp::create(reg, &cc, harness(), Vec::new())
            .err()
            .unwrap()
            .contains("Wgpu"));
        let mut reg = registration("fallible");
        reg.create = |_, _, _| Err("provider unavailable".into());
        assert_eq!(
            HostedApp::create(reg, &cc, harness(), Vec::new())
                .err()
                .unwrap(),
            "provider unavailable"
        );
    }
}

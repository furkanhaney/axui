//! An app inside another one's window.
use super::{Context, HostContext, HostedApp, Lang, Menu, Resident, Saved, Through};
use crate::app::hosted::caught::{caught, never_started, stopped};
use crate::app::hosted::Registration;
use crate::app::runtime::{Harness, KitApp};
use std::cell::RefCell;
use std::ffi::OsString;

/// Runs `f` with what the toolkit remembers between frames swapped for `data`.
fn apart<R>(ctx: &egui::Context, data: &mut egui::util::IdTypeMap, f: impl FnOnce() -> R) -> R {
    ctx.memory_mut(|m| std::mem::swap(&mut m.data, data));
    let result = f();
    ctx.memory_mut(|m| std::mem::swap(&mut m.data, data));
    result
}

/// Runs `act` once, and answers what it said if it panicked.
fn guarded(act: impl FnOnce()) -> Option<String> {
    let mut act = Some(act);
    caught(&mut || {
        if let Some(act) = act.take() {
            act();
        }
    })
}

#[cfg(test)]
#[path = "lodger_tests.rs"]
mod tests;

pub(super) struct Lodger {
    app: HostedApp,
    data: egui::util::IdTypeMap,
    ctx: egui::Context,
    /// What it said when it failed. It is left alone from then on.
    failed: RefCell<Option<String>>,
}
impl Lodger {
    pub(super) fn new(
        host: &HostContext<'_, '_>,
        registration: Registration,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Result<Self, String> {
        let ctx = host.creation.egui_ctx.clone();
        let mut data = egui::util::IdTypeMap::default();
        let name = registration.spec.name;
        let mut made = Err(String::new());
        let failed = apart(&ctx, &mut data, || {
            guarded(|| made = HostedApp::create(registration, host.creation, harness, args))
        });
        if let Some(why) = failed {
            return Err(never_started(name, &why));
        }
        Ok(Self {
            app: made?,
            data,
            ctx,
            failed: RefCell::new(None),
        })
    }
    /// Runs `act` with what the app remembers in the toolkit's place.
    fn visit(&mut self, act: impl FnOnce(&mut HostedApp, &egui::Context)) {
        if self.failed.borrow().is_none() {
            let Self { app, data, ctx, .. } = self;
            let failed = apart(ctx, data, || guarded(|| act(app, ctx)));
            self.failed.replace(failed);
        }
    }
    fn told(&mut self, tell: impl FnOnce(&mut HostedApp)) {
        if self.failed.borrow().is_none() {
            let failed = guarded(|| tell(&mut self.app));
            self.failed.replace(failed);
        }
    }
    /// What the app answers, or nothing if it failed.
    fn asked<'a, R: Default>(&'a self, ask: impl FnOnce(&'a HostedApp) -> R) -> R {
        let mut answer = R::default();
        if self.failed.borrow().is_none() {
            let failed = guarded(|| answer = ask(&self.app));
            self.failed.replace(failed);
        }
        answer
    }
}
impl Resident for Lodger {
    fn show(&mut self, window: &mut dyn std::any::Any) {
        let Some(frame) = window.downcast_mut::<eframe::Frame>() else {
            return;
        };
        let before = self.failed.borrow().is_some();
        self.visit(|app, ctx| eframe::App::update(app, ctx, frame));
        if let Some(why) = &*self.failed.borrow() {
            if !before {
                // Half a page is drawn: draw this frame again without it.
                self.ctx.request_discard("an app stopped");
                self.ctx.request_repaint();
            }
            stopped(&Context(&self.ctx, None), self.app.spec().name, why);
        }
    }
    fn dirty(&self) -> bool {
        self.asked(KitApp::dirty)
    }
    fn shows_dirty(&self) -> bool {
        self.asked(KitApp::shows_dirty)
    }
    fn language(&self) -> Option<Lang> {
        self.asked(KitApp::language)
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.asked(KitApp::menus)
    }
    fn on_menu(&mut self, id: &str) {
        self.told(|app| app.on_menu(id));
    }
    fn on_activate(&mut self) {
        self.visit(KitApp::on_activate);
    }
    fn on_close(&mut self) {
        self.visit(KitApp::on_close);
    }
    fn background(&mut self) {
        self.visit(KitApp::background_tick);
    }
    fn open_args(&mut self, args: Vec<OsString>) {
        self.visit(|app, _| app.open_args(args));
    }
    fn save(&mut self, saved: &mut Saved<'_>) {
        self.told(|app| eframe::App::save(app, &mut Through(saved)));
    }
    fn on_exit(&mut self) {
        self.told(|app| eframe::App::on_exit(app, None));
        if self.failed.borrow().is_some() {
            // What it gave to be stored before it failed.
            self.app.finish();
        }
    }
}

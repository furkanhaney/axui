//! What stands in for a private app: a locked page until the person opens the
//! safe, and then the app itself, started only then.
use super::backend::{Keep, Start};
use super::{
    App, Context, Create, Entry, Guest, Host, Locker, Notice, Offered, Registration, Saved, Shelf,
    Ui, Waker, WindowTabs,
};
use crate::app::preferences::fleet_for;
use crate::app::prefs::{config_dir, PrefSchema, Store as Prefs};
use crate::app::private::{InMemory, Refusal, Safe, Seal};
use crate::app::runtime::{AppSpec, Harness};
use crate::app::store::{Document, Plain, Unread, Written};
use crate::components::menu::Menu;
use crate::components::tabs::TabRailResponse;
use crate::design::icons::Icon;
use crate::design::theme::{fleet_schema, theme_pref, Theme};
use crate::design::typography::Token;
use crate::surface::{Canvas, Ink, Rect};
use crate::text::strings::{word, Lang, Word};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// Opens the safe of a made-up page, for a picture or a test of the locked one.
const MADE_UP: &str = "demo";
/// The document that has the app's own values: see [`Host::saved`].
const VALUES: &str = "axui.values.json";
const WIDTH: f32 = 520.0;

/// Starts the app a registration names, behind a gate if it is private.
pub(in crate::app) fn started(
    spec: &AppSpec,
    create: Create,
    host: &Host<'_>,
    harness: Harness,
    args: Vec<OsString>,
) -> Result<Box<dyn App>, String> {
    if spec.private.is_none() {
        return create(host, harness, args);
    }
    Ok(Box::new(Gate::new(spec, create, host, harness, args)))
}

/// Opens a private app in a window of its own: the one [`AppSpec::private`] is
/// set for. Any other kind of window refuses it, so that what it keeps is
/// never written in the open.
pub fn run_private(registration: Registration) -> Result<(), String> {
    let spec = registration.spec;
    let create = match registration.create {
        super::Maker::Neutral(create) => create,
        #[cfg(feature = "egui")]
        super::Maker::Toolkit(..) => return Err(format!("{} cannot be private", spec.name)),
    };
    if spec.private.is_none() {
        return Err(format!("{} does not say how it is private", spec.name));
    }
    super::start::run_any(spec, move |host, harness, args| {
        Gate::new(&spec, create, host, harness, args)
    })
}

/// The app's values, in its own store.
#[derive(Default)]
struct Values(BTreeMap<String, String>);
impl Written for Values {
    fn written(&self) -> Vec<u8> {
        serde_json::to_vec(&self.0).unwrap_or_default()
    }
    fn read(bytes: &[u8]) -> Result<Self, Unread> {
        let read = serde_json::from_slice(bytes);
        read.map(Self)
            .map_err(|why| Unread::Damaged(why.to_string()))
    }
}
impl Keep for &mut Values {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
}

/// What the app may ask while it starts, long after its window did.
struct Late<'a> {
    page: &'a Context<'a>,
    values: &'a Values,
    #[cfg(feature = "wgpu")]
    gpu: Option<super::Gpu>,
}
impl Start for Late<'_> {
    fn saved(&self, key: &str) -> Option<String> {
        self.values.0.get(key).cloned()
    }
    #[cfg(feature = "wgpu")]
    fn gpu(&self) -> Option<super::Gpu> {
        self.gpu.clone()
    }
    fn set_theme(&self, theme: Theme) {
        self.page.set_theme(theme);
    }
}

/// The app, while there is one.
struct Running {
    app: Box<dyn App>,
    shelf: Shelf,
    values: RefCell<Document<Values>>,
    /// What the person is to know of the files it had, until they put it away.
    told: Vec<String>,
}
impl Running {
    /// Whether ending it now would lose something.
    fn unsaved(&self) -> bool {
        self.app.dirty() || self.shelf.unsaved()
    }
    fn shows_unsaved(&self) -> bool {
        self.app.shows_dirty() || self.shelf.failed()
    }
    fn tell(&mut self, ctx: &Context<'_>) {
        for plain in self.shelf.store().plain() {
            let (what, path) = match plain {
                Plain::InTrash(path) => (Word::PlainInTrash, path),
                Plain::Left(path) => (Word::PlainLeft, path),
            };
            self.told.push(format!("{} {}", word(what), path.display()));
        }
        let notice = |message| Notice {
            id: message,
            message,
            error: None,
            dismiss: word(Word::Close),
            remaining: None,
        };
        let told: Vec<_> = self.told.iter().map(|told| notice(told)).collect();
        if told.is_empty() {
            return;
        }
        if let Some(read) = ctx.notices(&told) {
            self.told.remove(read);
        }
    }
    fn keep_values(&self) {
        let mut now = Values::default();
        self.app.save(&mut Saved(Box::new(&mut now)));
        let mut kept = self.values.borrow_mut();
        if kept.get().0 != now.0 {
            kept.set(now);
        }
    }
    /// Ends it. Nothing can be written once the safe is locked, and nothing
    /// may still wait to be: it would later replace what is newer.
    fn end(mut self, open: bool) {
        if open {
            self.keep_values();
        }
        for guest in self.app.guests() {
            guest.on_exit();
        }
        self.app.on_exit();
        drop(self.app);
        match open {
            true => self.shelf.finish(),
            false => self.shelf.store().abandon(),
        }
    }
}

pub(super) struct Gate {
    spec: AppSpec,
    create: Create,
    harness: Harness,
    /// Things to open that came while there was no app.
    args: Vec<OsString>,
    safe: Arc<dyn Safe>,
    /// The page shows made-up things, and this shelf has them.
    made_up: Option<Shelf>,
    /// How the safe stands, as the thread that listens to it last heard.
    heard: Arc<Mutex<Option<Seal>>>,
    waker: Waker,
    locker: Locker,
    #[cfg(feature = "wgpu")]
    gpu: Option<super::Gpu>,
    passphrase: String,
    opening: Option<Receiver<Result<(), Refusal>>>,
    refusal: Option<Refusal>,
    /// The app would not start, and why.
    trouble: Option<String>,
    running: Option<Running>,
}

impl Gate {
    pub fn new(
        spec: &AppSpec,
        create: Create,
        host: &Host<'_>,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Self {
        let made_up = harness.is_harness || host.1.made_up();
        let (safe, seal): (Arc<dyn Safe>, _) = match spec.private {
            Some(open) if !made_up => (open(spec.app_id), None),
            _ => {
                let seal = match harness.fixture.as_deref() {
                    Some("locked") => Seal::Locked,
                    _ => Seal::Open,
                };
                let safe = InMemory::new(seal.clone(), MADE_UP);
                (Arc::new(safe), Some(seal))
            }
        };
        let mut gate = Self::over(spec, create, host, harness, args, safe, seal);
        gate.made_up = made_up.then(|| host.1.clone());
        gate
    }

    fn over(
        spec: &AppSpec,
        create: Create,
        host: &Host<'_>,
        harness: Harness,
        args: Vec<OsString>,
        safe: Arc<dyn Safe>,
        seal: Option<Seal>,
    ) -> Self {
        let waker = host.1.waker();
        let heard = Arc::new(Mutex::new(seal));
        listen(&safe, &heard, &waker);
        let own = PrefSchema {
            app: spec.name,
            prefs: vec![theme_pref()],
        };
        let fleet = match harness.is_harness {
            true => Prefs::ephemeral(fleet_schema()),
            false => fleet_for(&config_dir(spec.app_id)),
        };
        host.set_theme(Theme::resolve(&Prefs::ephemeral(own), &fleet));
        Self {
            spec: *spec,
            create,
            harness,
            args,
            safe,
            made_up: None,
            heard,
            locker: Locker::new(waker.clone()),
            waker,
            #[cfg(feature = "wgpu")]
            gpu: host.gpu(),
            passphrase: String::new(),
            opening: None,
            refusal: None,
            trouble: None,
            running: None,
        }
    }

    fn seal(&self) -> Option<Seal> {
        let heard = self.heard.lock();
        heard.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Takes up what happened to the safe. True if the app is to be shown.
    fn follow(&mut self, ctx: &Context<'_>) -> bool {
        if self.locker.asked() {
            self.lock();
        }
        let seal = self.seal();
        if let Some(answer) = &self.opening {
            match answer.try_recv() {
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.opening = None,
                // What was typed stays only to be corrected.
                Ok(Err(refusal)) => (self.opening, self.refusal) = (None, Some(refusal)),
                Ok(Ok(())) => {
                    self.opening = None;
                    wipe(&mut self.passphrase);
                }
            }
        }
        if seal != Some(Seal::Open) {
            // What is not saved is kept, unseen, until it can be.
            let over = |running: &mut Running| !running.unsaved();
            if self.running.as_mut().is_some_and(over) {
                if let Some(running) = self.running.take() {
                    running.end(false);
                }
            }
            return false;
        }
        if self.running.is_none() && self.trouble.is_none() {
            self.refusal = None;
            wipe(&mut self.passphrase);
            self.start(ctx);
        }
        self.running.is_some()
    }

    fn start(&mut self, ctx: &Context<'_>) {
        let shelf = match &self.made_up {
            Some(shelf) => shelf.clone(),
            None => Shelf::sealed(&self.spec, self.safe.clone(), self.waker.clone()),
        };
        let shelf = shelf.with_locker(self.locker.clone());
        let values = shelf.store().document::<Values>(VALUES);
        let late = Late {
            page: ctx,
            values: values.get(),
            #[cfg(feature = "wgpu")]
            gpu: self.gpu.clone(),
        };
        let args = std::mem::take(&mut self.args);
        match (self.create)(&Host(&late, shelf.clone()), self.harness.clone(), args) {
            Ok(app) => {
                let values = RefCell::new(values);
                self.running = Some(Running {
                    app,
                    shelf,
                    values,
                    told: Vec::new(),
                });
            }
            Err(why) => self.trouble = Some(why),
        }
    }

    /// Saves, and locks the safe for every app.
    fn lock(&mut self) {
        if let Some(running) = &self.running {
            running.keep_values();
            running.shelf.finish();
        }
        let safe = self.safe.clone();
        thread::spawn(move || safe.lock());
    }

    fn unlock(&mut self) {
        let (tell, answer) = channel();
        let (safe, waker) = (self.safe.clone(), self.waker.clone());
        let mut passphrase = self.passphrase.clone();
        thread::spawn(move || {
            let _ = tell.send(safe.unlock(&passphrase));
            wipe(&mut passphrase);
            waker.wake();
        });
        (self.opening, self.refusal) = (Some(answer), None);
    }

    fn page(&mut self, ctx: &Context<'_>) {
        ctx.scroll_column("axui-locked", WIDTH, |ui| {
            ui.space(48.0);
            ui.text(Token::ScreenTitle, self.spec.name);
            match (self.trouble.clone(), self.seal()) {
                (Some(why), _) => ui.text_in(Token::Body, why, Ink::DANGER),
                (None, Some(Seal::Locked)) => self.locked(ui),
                (None, Some(Seal::Missing)) => ui.text(Token::Body, word(Word::NoVault)),
                (None, Some(Seal::Unreachable(why))) => {
                    ui.text(Token::Body, word(Word::VaultUnreachable));
                    ui.space(8.0);
                    ui.text_in(Token::Metadata, why, Ink::DIM);
                }
                (None, _) => ui.text_in(Token::Body, word(Word::Opening), Ink::DIM),
            }
        });
    }

    fn locked(&mut self, ui: &mut Ui<'_>) {
        ui.text(Token::Body, word(Word::VaultLocked));
        if self.running.is_some() {
            ui.space(8.0);
            ui.text_in(Token::Body, word(Word::KeptUnsaved), Ink::WARN);
        }
        ui.space(16.0);
        ui.text(Token::Metadata, word(Word::Passphrase));
        let busy = self.opening.is_some();
        let field = Entry::new(word(Word::Passphrase), WIDTH)
            .secret()
            .focus(!busy && self.passphrase.is_empty());
        let enter = ui.enter(field, &mut self.passphrase).submitted;
        ui.space(10.0);
        match &self.refusal {
            _ if busy => ui.text_in(Token::Body, word(Word::Opening), Ink::DIM),
            Some(Refusal::WrongPassphrase) => {
                ui.text_in(Token::Body, word(Word::WrongPassphrase), Ink::DANGER);
            }
            Some(Refusal::Failed(why)) => ui.text_in(Token::Body, why, Ink::DANGER),
            None => {}
        }
        ui.space(8.0);
        let asked = ui.primary(160.0, word(Word::Unlock)) || enter;
        if asked && !busy && !self.passphrase.is_empty() {
            self.unlock();
        }
    }

    /// The app, unless it is kept out of sight.
    fn shown(&self) -> Option<&dyn App> {
        let running = self.running.as_ref()?;
        (self.seal() == Some(Seal::Open)).then_some(&*running.app)
    }
    fn shown_mut(&mut self) -> Option<&mut (dyn App + 'static)> {
        let open = self.seal() == Some(Seal::Open);
        let running = self.running.as_mut()?;
        open.then_some(&mut *running.app)
    }
}

/// Tells `heard` how the safe stands for as long as a gate asks.
fn listen(safe: &Arc<dyn Safe>, heard: &Arc<Mutex<Option<Seal>>>, waker: &Waker) {
    let (safe, heard, waker) = (safe.clone(), Arc::downgrade(heard), waker.clone());
    thread::spawn(move || {
        let mut known = None;
        loop {
            let now = safe.wait(known.as_ref());
            let Some(heard) = heard.upgrade() else {
                return;
            };
            if known.as_ref() != Some(&now) {
                *heard.lock().unwrap_or_else(PoisonError::into_inner) = Some(now.clone());
                waker.wake();
            }
            drop(heard);
            // These are not waited for: somebody makes a safe, or starts it.
            if !matches!(now, Seal::Open | Seal::Locked) {
                thread::sleep(Duration::from_secs(1));
            }
            known = Some(now);
        }
    });
}

/// Writes over what was typed before letting go of it.
fn wipe(text: &mut String) {
    let mut bytes = std::mem::take(text).into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

impl Drop for Gate {
    fn drop(&mut self) {
        wipe(&mut self.passphrase);
    }
}

impl App for Gate {
    fn frame(&mut self, ctx: &Context<'_>) {
        if self.follow(ctx) {
            if let Some(app) = self.shown_mut() {
                app.frame(ctx);
            }
            if let Some(running) = &mut self.running {
                running.tell(ctx);
                running.shelf.ask(ctx);
            }
        } else {
            self.page(ctx);
            let ready = self.seal().is_some();
            ctx.capture_when(&mut self.harness, ready);
        }
    }
    fn background(&mut self, ctx: &Context<'_>) {
        if self.follow(ctx) {
            if let Some(app) = self.shown_mut() {
                app.background(ctx);
            }
        }
    }
    fn before_frame(&mut self, ctx: &Context<'_>) {
        if let Some(app) = self.shown_mut() {
            app.before_frame(ctx);
        }
    }
    fn on_activate(&mut self, ctx: &Context<'_>) {
        if let Some(app) = self.shown_mut() {
            app.on_activate(ctx);
        }
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.shown().map(App::menus).unwrap_or_default()
    }
    fn on_menu(&mut self, id: &str) {
        if let Some(app) = self.shown_mut() {
            app.on_menu(id);
        }
    }
    fn guests(&mut self) -> Vec<&mut Guest> {
        self.shown_mut().map(App::guests).unwrap_or_default()
    }
    fn window_tabs(&self) -> Option<WindowTabs<'_>> {
        self.shown()?.window_tabs()
    }
    fn on_window_tabs(&mut self, ctx: &Context<'_>, done: TabRailResponse) {
        if let Some(app) = self.shown_mut() {
            app.on_window_tabs(ctx, done);
        }
    }
    fn applications(&self) -> Option<Vec<Offered<'_>>> {
        self.shown()?.applications()
    }
    fn on_application(&mut self, id: u64) {
        if let Some(app) = self.shown_mut() {
            app.on_application(id);
        }
    }
    fn mark_panel(&self) -> Option<(f32, String)> {
        self.shown()?.mark_panel()
    }
    fn mark_panel_ui(&mut self, ui: &mut Ui<'_>) -> bool {
        self.shown_mut().is_some_and(|app| app.mark_panel_ui(ui))
    }
    fn draw_mark(&self) -> Option<fn(&mut dyn Canvas, Rect)> {
        self.shown()?.draw_mark()
    }
    fn mark(&self) -> Option<Icon> {
        match self.shown() {
            Some(app) => app.mark(),
            None => Some(Icon::Lock),
        }
    }
    fn dirty(&self) -> bool {
        self.running.as_ref().is_some_and(Running::unsaved)
    }
    fn shows_dirty(&self) -> bool {
        self.running.as_ref().is_some_and(Running::shows_unsaved)
    }
    fn language(&self) -> Option<Lang> {
        self.shown()?.language()
    }
    fn may_close(&mut self) -> bool {
        self.shown_mut().is_none_or(App::may_close)
            && self.running.as_ref().is_none_or(|r| r.shelf.may_close())
    }
    fn open_args(&mut self, args: Vec<OsString>) {
        match self.shown_mut() {
            Some(app) => app.open_args(args),
            None => self.args.extend(args),
        }
    }
    fn on_exit(&mut self) {
        if let Some(running) = self.running.take() {
            running.end(self.seal() == Some(Seal::Open));
        }
    }
    /// Its values go in its own store and not in the host's, which anyone can
    /// read.
    fn save(&self, _: &mut Saved<'_>) {
        if let Some(running) = &self.running {
            running.keep_values();
        }
    }
    fn keeps_layout(&self) -> bool {
        self.shown().is_none_or(App::keeps_layout)
    }
    fn save_every(&self) -> Duration {
        self.shown()
            .map_or(Duration::from_secs(30), App::save_every)
    }
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;

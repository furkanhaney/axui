//! Asks the person for one of their files or folders.
//!
//! With the feature `system-dialogs` a desktop shows its own dialog. Elsewhere, as on
//! MosaicOS or on a test's bench, Axui draws one on the page. That one answers on a
//! later frame, so an app keeps the dialog until it does:
//!
//! ```
//! # use axui::app::{file_dialog::{Answer, FileDialog}, hosted::Context};
//! # #[derive(Default)] struct Notes { dialog: Option<FileDialog> }
//! # impl Notes {
//! fn frame(&mut self, ctx: &Context<'_>) {
//!     // "Open" was pressed: self.dialog = Some(FileDialog::open());
//!     match FileDialog::answer(&mut self.dialog, ctx) {
//!         Some(Answer::Chosen(path)) => println!("{}", path.display()),
//!         Some(Answer::Cancelled) | None => {}
//!     }
//! }
//! # }
//! ```
//!
//! It only answers with a path. Read it, and save to it through [`files`](super::files).

use crate::app::hosted::{Context, Entry, Ui};
use crate::design::geometry::Height;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::surface::Ink;
use crate::text::strings::Word;
use std::io;
use std::path::{Path, PathBuf};

const WIDTH: f32 = 560.0;
const LIST: f32 = 300.0;
/// A dialog's first frame may give its field the keyboard and lose it again, so the
/// field asks until it had it for this many.
const HELD: u8 = 2;

/// What the person said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Chosen(PathBuf),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    File,
    Folder,
    /// A place and a name for a file, which may be there already.
    Place,
}

/// A question for a file or a folder: see the [module](self).
#[derive(Debug)]
pub struct FileDialog {
    wanted: Wanted,
    /// Where it starts, and then the folder it shows.
    folder: Option<PathBuf>,
    name: String,
    only: Option<(String, Vec<String>)>,
    title: Option<String>,
    seen: Option<Seen>,
    /// The person was told that this name is taken.
    taken: Option<PathBuf>,
    /// How many frames the name had the keyboard for, up to [`HELD`].
    held: u8,
}

/// What is in the folder.
#[derive(Debug, Default)]
struct Seen {
    things: Vec<Thing>,
    problem: Option<String>,
}

#[derive(Debug)]
struct Thing {
    name: String,
    folder: bool,
}

/// What was done on one frame.
enum Step {
    Enter(PathBuf),
    Accept,
    Cancel,
}

impl FileDialog {
    fn new(wanted: Wanted) -> Self {
        Self {
            wanted,
            folder: None,
            name: String::new(),
            only: None,
            title: None,
            seen: None,
            taken: None,
            held: 0,
        }
    }

    /// Asks for a file that is there.
    #[must_use]
    pub fn open() -> Self {
        Self::new(Wanted::File)
    }

    /// Asks for a folder that is there.
    #[must_use]
    pub fn folder() -> Self {
        Self::new(Wanted::Folder)
    }

    /// Asks where to save, and offers `name`. The person has agreed to replace the
    /// file if one has the name they chose.
    #[must_use]
    pub fn save(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::new(Wanted::Place)
        }
    }

    /// Asks where to save, and offers the place and name `path` has.
    #[must_use]
    pub fn save_beside(path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let dialog = Self::save(name);
        match path.parent() {
            Some(folder) => dialog.starting_in(folder),
            None => dialog,
        }
    }

    /// The folder it shows first. Without one that is the person's own.
    #[must_use]
    pub fn starting_in(self, folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: Some(folder.into()),
            seen: None,
            ..self
        }
    }

    /// Shows only files with one of these extensions, given without a dot. `label`
    /// says what they are. It does not add an extension to a name.
    #[must_use]
    pub fn only(self, label: impl Into<String>, extensions: &[&str]) -> Self {
        let extensions = extensions.iter().map(|&one| one.to_owned()).collect();
        let only = Some((label.into(), extensions));
        Self { only, ..self }
    }

    /// Says what the file or folder is for, in place of plain words such as
    /// "Choose a folder".
    #[must_use]
    pub fn titled(self, title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            ..self
        }
    }

    /// Shows the dialog in `kept`, if there is one, and takes it away with the answer.
    /// Call it on each frame, after the page.
    pub fn answer(kept: &mut Option<Self>, ctx: &Context<'_>) -> Option<Answer> {
        let answer = kept.as_mut()?.show(ctx)?;
        *kept = None;
        Some(answer)
    }

    fn show(&mut self, ctx: &Context<'_>) -> Option<Answer> {
        #[cfg(all(
            feature = "system-dialogs",
            not(any(target_os = "android", target_os = "mosaicos", target_arch = "wasm32"))
        ))]
        if !crate::app::hosted::shelf::benched() {
            return Some(self.system());
        }
        self.drawn(ctx)
    }

    /// The desktop's own. The page waits for it.
    #[cfg(all(
        feature = "system-dialogs",
        not(any(target_os = "android", target_os = "mosaicos", target_arch = "wasm32"))
    ))]
    fn system(&self) -> Answer {
        let mut dialog = rfd::FileDialog::new();
        if let Some(folder) = &self.folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some((label, extensions)) = &self.only {
            dialog = dialog.add_filter(label, extensions);
        }
        if let Some(title) = &self.title {
            dialog = dialog.set_title(title);
        }
        let path = match self.wanted {
            Wanted::File => dialog.pick_file(),
            Wanted::Folder => dialog.pick_folder(),
            Wanted::Place => dialog.set_file_name(&self.name).save_file(),
        };
        path.map_or(Answer::Cancelled, Answer::Chosen)
    }

    fn drawn(&mut self, ctx: &Context<'_>) -> Option<Answer> {
        let folder = self.folder.take().map_or_else(home, whole);
        let seen = self.seen.take().unwrap_or_else(|| self.look(&folder));
        let mut step = None;
        let title = match self.wanted {
            Wanted::File => Word::OpenFile,
            Wanted::Folder => Word::ChooseFolder,
            Wanted::Place => Word::SaveAs,
        };
        let title = self
            .title
            .clone()
            .unwrap_or_else(|| title.text().to_owned());
        let left = ctx.dialog("axui.file", &title, WIDTH, |ui| {
            step = self.page(ui, &title, &folder, &seen);
        });
        if left {
            step = Some(Step::Cancel);
        }
        let stepped = step.is_some();
        let mut now = folder;
        let mut answer = None;
        let mut entered = None;
        match step {
            Some(Step::Cancel) => return Some(Answer::Cancelled),
            Some(Step::Enter(folder)) => entered = Some(folder),
            Some(Step::Accept) => match self.accept(&now) {
                Accepted::Path(path) => answer = Some(Answer::Chosen(path)),
                Accepted::Folder(folder) => {
                    self.name.clear();
                    entered = Some(folder);
                }
                Accepted::Asked => {}
            },
            None => {}
        }
        if let Some(folder) = entered {
            if self.wanted == Wanted::File {
                self.name.clear();
            }
            self.taken = None;
            self.seen = Some(self.look(&folder));
            now = folder;
        } else {
            self.seen = Some(seen);
        }
        self.folder = Some(now);
        let asks = self.wanted == Wanted::Place && self.held < HELD;
        if stepped || asks {
            ctx.repaint_after(std::time::Duration::ZERO);
        }
        answer
    }

    fn page(&mut self, ui: &mut Ui<'_>, title: &str, folder: &Path, seen: &Seen) -> Option<Step> {
        let mut step = None;
        ui.heading(title);
        ui.row(|ui| {
            let word = Word::ParentFolder.text();
            if ui.icon_button(Icon::ArrowUp, word, word) {
                step = folder.parent().map(|up| Step::Enter(up.to_path_buf()));
            }
            ui.line(ui.width(), Height::Control.pt(), |ui| {
                let shown = folder.display().to_string();
                let mut room = ui.room();
                let tall = ui.text_height(Token::Body, "/", room.width);
                room.y += (Height::Control.pt() - tall) / 2.0;
                ui.text_at(room, Token::Body, &shown, Ink::DIM, 1, false);
            });
        });
        // Each folder starts at its top.
        ui.scroll(&folder.to_string_lossy(), LIST, |ui| {
            if let Some(problem) = &seen.problem {
                ui.warning(problem.clone());
            } else if seen.things.is_empty() {
                ui.text_in(Token::Body, Word::NothingHere.text(), Ink::DIM);
            }
            ui.rows(Height::Row.pt(), 0.0, seen.things.len(), |ui, i| {
                let thing = &seen.things[i];
                let icon = if thing.folder {
                    Icon::Folder
                } else {
                    Icon::File
                };
                let chosen = !thing.folder && self.name == thing.name;
                let row = ui.list_row_with(icon, &thing.name, chosen);
                if row.clicked && thing.folder {
                    step = Some(Step::Enter(folder.join(&thing.name)));
                } else if row.clicked {
                    self.name.clone_from(&thing.name);
                    self.taken = None;
                }
                if row.double_clicked && !thing.folder {
                    step = Some(Step::Accept);
                }
            });
        });
        if self.wanted == Wanted::Place {
            let word = Word::FileName.text();
            let entry = Entry::new(word, ui.width())
                .hint(word)
                .focus(self.held < HELD);
            let said = ui.enter(entry, &mut self.name);
            self.held = HELD.min(self.held + u8::from(said.focused));
            if said.changed {
                self.taken = None;
            }
            if said.submitted {
                step = Some(Step::Accept);
            }
        }
        if self.taken.is_some() {
            ui.warning(Word::NameTaken.text().to_owned());
        }
        let (word, why) = match self.wanted {
            Wanted::File => (
                Word::Open,
                self.name.is_empty().then_some(Word::ChooseFirst),
            ),
            Wanted::Folder => (
                Word::UseFolder,
                seen.problem.as_ref().map(|_| Word::NothingHere),
            ),
            Wanted::Place if self.taken.is_some() => (Word::Replace, None),
            Wanted::Place => (
                Word::Save,
                (!is_a_name(&self.name)).then_some(Word::NameFirst),
            ),
        };
        ui.trailing(|ui| {
            if ui.primary_unless(why.map(Word::text), 160.0, word.text()) {
                step = Some(Step::Accept);
            }
            if ui.button(110.0, Word::Cancel.text()) {
                step = Some(Step::Cancel);
            }
        });
        step
    }

    fn accept(&mut self, folder: &Path) -> Accepted {
        if self.wanted == Wanted::Folder {
            return Accepted::Path(folder.to_path_buf());
        }
        if !is_a_name(&self.name) {
            return Accepted::Asked;
        }
        let path = folder.join(&self.name);
        if path.is_dir() {
            return Accepted::Folder(path);
        }
        // A link that leads nowhere has the name too.
        let there = path.symlink_metadata().is_ok();
        if self.wanted == Wanted::Place && there && self.taken.as_ref() != Some(&path) {
            self.taken = Some(path);
            return Accepted::Asked;
        }
        Accepted::Path(path)
    }

    /// Folders and then files, by name. Hidden ones are left out. A folder that is not
    /// there yet is an empty one: saving makes it.
    fn look(&self, folder: &Path) -> Seen {
        let mut seen = Seen::default();
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(why) if why.kind() == io::ErrorKind::NotFound => return seen,
            Err(why) => {
                seen.problem = Some(why.to_string());
                return seen;
            }
        };
        for entry in entries.flatten() {
            // A name that is not Unicode could not be shown and found again.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let folder = entry.path().is_dir();
            if !name.starts_with('.') && (folder || self.shows(&name)) {
                seen.things.push(Thing { name, folder });
            }
        }
        seen.things
            .sort_by_cached_key(|one| (!one.folder, one.name.to_lowercase(), one.name.clone()));
        seen
    }

    fn shows(&self, name: &str) -> bool {
        if self.wanted == Wanted::Folder {
            return false;
        }
        let Some((_, extensions)) = &self.only else {
            return true;
        };
        let has = Path::new(name).extension().and_then(|one| one.to_str());
        has.is_some_and(|has| extensions.iter().any(|one| one.eq_ignore_ascii_case(has)))
    }
}

enum Accepted {
    Path(PathBuf),
    /// The name is a folder's, so the person meant to look into it.
    Folder(PathBuf),
    /// Not yet: the dialog says why.
    Asked,
}

/// Whether it names a file in the folder shown, and no other place.
fn is_a_name(name: &str) -> bool {
    Path::new(name).file_name().is_some_and(|only| only == name)
}

/// The person's own folder.
fn home() -> PathBuf {
    let home = crate::app::folders::var("HOME").filter(|home| !home.is_empty());
    home.map_or_else(|| whole(PathBuf::new()), PathBuf::from)
}

/// `folder` from the root, so that it has parents to go to.
fn whole(folder: PathBuf) -> PathBuf {
    if folder.is_absolute() {
        return folder;
    }
    let here = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    if folder.as_os_str().is_empty() {
        here
    } else {
        here.join(folder)
    }
}

//! Lines of text as masks the rasteriser can tint. Shaping, fallback and
//! wrapping are `text::unicode`'s; this keeps what it made and says where the
//! baseline goes.
use super::brush::Anchor;
use super::raster::{Area, Mask, Paint};
use crate::design::palette::Color;
use crate::design::typography::{FamilyRole, RealWeight, Token};
use crate::surface::{Point, Rect, Side};
use crate::text::backend::Align;
use crate::text::unicode::{Layout, LayoutOptions, Look, Presentation, Row, TextSystem};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// The most the layout engine takes, in physical pixels.
pub const WIDEST: f32 = 4096.0;
pub const TALLEST: f32 = 2048.0;
/// Runs kept before those the last frame did not use are dropped.
const KEPT: usize = 512;

/// Stands for a letter that no font has.
const UNKNOWN: char = '\u{25FB}';

/// How a run is set, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub weight: u16,
    pub size: f32,
    /// The height of a line; None is the font's own.
    pub line: Option<f32>,
    pub tracking: f32,
    pub mono: bool,
}
impl Face {
    /// The plain face at any size, for text a picture sizes itself.
    pub fn plain(size: f32) -> Self {
        Self {
            weight: RealWeight::Regular.value(),
            size,
            line: None,
            tracking: 0.0,
            mono: false,
        }
    }
    pub fn scaled(token: Token, scale: f32) -> Self {
        let spec = token.spec();
        Self {
            weight: spec.weight.value(),
            size: spec.size * scale,
            line: Some(spec.line_height * scale),
            tracking: spec.tracking * scale,
            mono: spec.family_role == FamilyRole::Monospace,
        }
    }
}
impl From<Token> for Face {
    fn from(token: Token) -> Self {
        Self::scaled(token, 1.0)
    }
}

/// How words are set in their room.
#[derive(Clone, Copy, Debug)]
pub struct Setting<'a> {
    /// An added face, or the interface's own when it is empty.
    pub own: &'a str,
    /// Where they wrap, in points.
    pub wrap: Option<f32>,
    /// Which side of that width every row stands on.
    pub side: Side,
    /// The letters are dark, on a light ground.
    pub light: bool,
}

/// A run of text, laid out once, and drawn once when it is first seen.
pub struct Run {
    drawn: OnceCell<Letters>,
    /// What draws it; gone once it has.
    layout: RefCell<Option<Layout>>,
    /// The added face it is in, and whether its letters are dark.
    own: String,
    light: bool,
    /// How far up from its first baseline the engine's own corner is.
    rise: i32,
    pub words: Arc<str>,
    /// The size of its box in points.
    pub width: f32,
    pub height: f32,
    /// The first baseline in physical pixels, down from the box's top.
    baseline: f32,
    /// There is more of it than can be drawn.
    pub cut: bool,
    /// Its face has no picture for some of it.
    pub missing: bool,
    /// Its rows letter by letter, in points from its corner, made only while
    /// somebody listens.
    pub rows: Option<Rc<Vec<Row>>>,
}
impl Run {
    /// Its box with the point of it that `anchor` names on `at`.
    pub fn around(&self, at: Point, anchor: Anchor) -> Rect {
        Rect {
            x: at.x - anchor.0 * self.width,
            y: at.y - anchor.1 * self.height,
            width: self.width,
            height: self.height,
        }
    }
    /// Where letters go for a box at this physical point. The baseline sits
    /// on a whole pixel, so a line's letters are all equally sharp.
    pub fn place(&self, letters: &Letters, left: f32, top: f32) -> (i32, i32) {
        let baseline = (top + self.baseline).round() as i32;
        (
            left.round() as i32 + letters.corner.0,
            baseline + letters.corner.1,
        )
    }
    /// All its letters could touch with its box at this physical point, which
    /// is more than the box: some reach out of theirs.
    pub fn reach(&self, left: f32, top: f32, scale: f32) -> Area {
        let spare = 2.0 * self.baseline + 2.0;
        Area::new(
            (left - spare) as i32,
            (top - spare) as i32,
            (left + self.width * scale + spare) as i32,
            (top + self.height * scale + spare) as i32,
        )
    }
}

/// A run's letters, drawn.
pub struct Letters {
    pub mask: Arc<Mask>,
    /// The mask's corner from the start of the first baseline.
    corner: (i32, i32),
}
impl Letters {
    fn none() -> Self {
        Self {
            mask: Arc::default(),
            corner: (0, 0),
        }
    }
}

#[derive(PartialEq, Eq, Hash)]
struct Key {
    words: String,
    weight: u16,
    mono: bool,
    /// An added face, by its name; none is the interface's own.
    own: String,
    /// Size, line, tracking and wrapping width, in physical pixels.
    sizes: [u32; 4],
    /// As in [`Setting`].
    side: u8,
    light: bool,
}
struct Kept {
    run: Rc<Run>,
    used: u64,
}

pub struct Text {
    system: TextSystem,
    /// Somebody listens, who may go through words letter by letter.
    heard: bool,
    runs: HashMap<Key, Kept>,
    frame: u64,
    /// Ascent and descent for a size of 1: the interface face, then mono.
    metrics: [(f32, f32); 2],
    /// Faces a page added to show, each with its ascent and descent.
    faces: HashMap<String, (TextSystem, (f32, f32))>,
    /// How wide texts of several looks are, by all that decides it.
    widths: HashMap<u64, f32>,
    /// Whether the system's Chinese face was looked for.
    searched: bool,
}

impl Text {
    pub fn new() -> Self {
        let fonts = fonts();
        // The order `bundled_fonts` has them in: Inter first, mono fifth.
        let metrics = [&fonts[0], &fonts[4]].map(|bytes| height(bytes));
        Self {
            system: TextSystem::new(fonts).unjoined(),
            heard: false,
            runs: HashMap::new(),
            frame: 0,
            metrics,
            faces: HashMap::new(),
            widths: HashMap::new(),
            searched: false,
        }
    }

    /// Call once a frame. `heard` is whether somebody listens.
    pub fn next_frame(&mut self, heard: bool) {
        if heard && !self.heard {
            // The ones made so far have no rows.
            self.runs.clear();
        }
        self.heard = heard;
        if self.runs.len() > KEPT {
            let last = self.frame;
            self.runs.retain(|_, kept| kept.used == last);
        }
        if self.widths.len() > KEPT {
            self.widths.clear();
        }
        self.frame += 1;
    }

    /// `words` in `face`, wrapped to `wrap` points when given, for a display
    /// with `scale` pixels to the point. `light` is for a light ground.
    #[cfg(any(test, feature = "accesskit"))]
    pub fn run(
        &mut self,
        words: &str,
        face: Face,
        wrap: Option<f32>,
        scale: f32,
        light: bool,
    ) -> Rc<Run> {
        let setting = Setting {
            own: "",
            wrap,
            side: Side::Start,
            light,
        };
        self.set(words, face, setting, scale)
    }
    /// Keeps a face to show words in. Answers whether `bytes` are one. A name
    /// is added once.
    pub fn add_face(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        if ttf_parser::Face::parse(&bytes, 0).is_err() {
            return false;
        }
        if !self.faces.contains_key(name) {
            let metrics = height(&bytes);
            let Some(system) = TextSystem::of_face(bytes) else {
                return false;
            };
            self.faces.insert(name.to_owned(), (system, metrics));
        }
        true
    }
    pub fn has_face(&self, name: &str) -> bool {
        self.faces.contains_key(name)
    }

    /// The fonts at hand by what asks for them, each with the ones it falls
    /// back to. An added face stands alone.
    #[cfg(feature = "accesskit")]
    pub fn families(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        let named: Vec<String> = fonts().iter().filter_map(|bytes| called(bytes)).collect();
        let (mono, plain): (Vec<_>, Vec<_>) =
            named.into_iter().partition(|name| name.contains("Mono"));
        let first = [mono.clone(), plain.clone()].concat();
        let added = self
            .faces
            .keys()
            .map(|name| (name.clone(), vec![name.clone()]));
        let own = [("Proportional", plain), ("Monospace", first)];
        let own = own.map(|(name, fonts)| (name.to_owned(), fonts));
        added.chain(own).collect()
    }

    /// [`Text::run`] in an added face, or with rows on another side.
    pub fn set(&mut self, words: &str, face: Face, setting: Setting<'_>, scale: f32) -> Rc<Run> {
        let Setting {
            own,
            wrap,
            side,
            light,
        } = setting;
        // Without a width to stand in, a side says nothing.
        let side = wrap.map_or(Side::Start, |_| side);
        let words = crate::design::typography::veil(words.to_owned());
        let shown = self.faces.get(own);
        let (up, down) = shown.map_or(self.metrics[usize::from(face.mono)], |face| face.1);
        let size = (face.size * scale).max(1.0);
        let natural = (up + down) * size;
        let line = face.line.map_or(natural.round(), |line| line * scale);
        // A hair over, so a run measured before wraps where it did then.
        let wrap = wrap.map(|width| (width * scale + 0.5).clamp(1.0, WIDEST));
        let sizes = [size, line, face.tracking * scale, wrap.unwrap_or(0.0)];
        let key = Key {
            words,
            weight: face.weight,
            mono: face.mono,
            own: own.to_owned(),
            sizes: sizes.map(f32::to_bits),
            side: side as u8,
            light,
        };
        if let Some(kept) = self.runs.get_mut(&key) {
            kept.used = self.frame;
            return kept.run.clone();
        }
        let options = LayoutOptions {
            width: wrap.unwrap_or(WIDEST),
            height: TALLEST,
            font_size: size,
            line_height: line,
            weight: face.weight,
            tracking: face.tracking * scale,
            monospace: face.mono,
            wrap: wrap.is_some(),
            presentation: Presentation::Paragraphs,
        };
        let mut layout = match self.faces.get_mut(own) {
            Some((system, _)) => Layout::new(system, &key.words, options),
            None => self.editable(&key.words, options),
        };
        let unknown = layout.unknown();
        if own.is_empty() && !unknown.is_empty() {
            // A plain box, as on the desktop, and not the font's own sign.
            let known = |c| if unknown.contains(&c) { UNKNOWN } else { c };
            let words: String = key.words.chars().map(known).collect();
            layout = self.editable(&words, options);
        }
        let system = match self.faces.get_mut(own) {
            Some((system, _)) => system,
            None => &mut self.system,
        };
        layout.align(system, aligned(side));
        let [mut width, height] = layout.content_size();
        if side != Side::Start {
            // Its rows stand in the whole width, so that is how wide it is.
            width = options.width;
        }
        // Of one with a box for some letter, the rows would say the box.
        let rows = (self.heard && unknown.is_empty()).then(|| {
            let rows = layout.rows(0.0, usize::MAX).into_iter();
            Rc::new(rows.map(|row| row.in_points(scale)).collect())
        });
        let missing = !unknown.is_empty();
        // The engine centres letters in a line taller than they are and cuts
        // the baseline to whole pixels. The desktop hangs them from the top.
        let drawn = ((line - natural) / 2.0 + up * size).trunc() as i32;
        let run = Rc::new(Run {
            drawn: OnceCell::new(),
            layout: RefCell::new(Some(layout)),
            own: own.to_owned(),
            light,
            rise: drawn,
            words: key.words.as_str().into(),
            width: width / scale,
            height: height.max(line) / scale,
            baseline: up * size,
            cut: width > WIDEST || height >= TALLEST,
            missing,
            rows,
        });
        let used = self.frame;
        let kept = Kept {
            run: run.clone(),
            used,
        };
        self.runs.insert(key, kept);
        run
    }

    /// A run's letters, which are drawn the first time.
    pub fn letters<'r>(&mut self, run: &'r Run) -> &'r Letters {
        run.drawn.get_or_init(|| {
            let system = match self.faces.get_mut(&run.own) {
                Some((system, _)) => system,
                None => &mut self.system,
            };
            let ink = asked(run.light);
            let layout = run.layout.take();
            layout.map_or_else(Letters::none, |layout| {
                let image = layout.text_image(system, ink);
                let size = (image.raster.width, image.raster.height);
                let [x, y] = image.origin.map(|v| v as i32);
                Letters {
                    mask: Arc::new(mask(size, &image.raster.pixels, ink)),
                    corner: (x, y - run.rise),
                }
            })
        })
    }

    /// The height of a line of `face` where it has none of its own, in points.
    pub fn natural(&self, face: Face, scale: f32) -> f32 {
        let (up, down) = self.metrics[usize::from(face.mono)];
        ((up + down) * face.size * scale).round() / scale
    }
    /// Which fonts there are; it changes when more are found.
    pub fn fonts(&self) -> u64 {
        self.system.generation()
    }
    /// What moves about in a layout of [`Text::editable`].
    pub fn system(&mut self) -> &mut TextSystem {
        &mut self.system
    }
    /// Words laid out for a caret to move in, at a physical size.
    pub fn editable(&mut self, words: &str, options: LayoutOptions) -> Layout {
        let layout = Layout::new(&mut self.system, words, options);
        if layout.missing_glyphs() > 0 && self.search() {
            return Layout::new(&mut self.system, words, options);
        }
        layout
    }
    /// Words of several looks.
    pub fn inked(&mut self, words: &str, options: LayoutOptions, looks: &[Look]) -> Layout {
        let layout = Layout::inked(&mut self.system, words, options, looks);
        if layout.missing_glyphs() > 0 && self.search() {
            return Layout::inked(&mut self.system, words, options, looks);
        }
        layout
    }
    /// How wide the longest line of such words is, in physical pixels.
    pub fn width(&mut self, words: &str, options: LayoutOptions, looks: &[Look]) -> f32 {
        let mut hasher = DefaultHasher::new();
        (words, self.fonts(), options.font_size.to_bits()).hash(&mut hasher);
        (options.weight, options.monospace).hash(&mut hasher);
        for look in looks {
            (look.to, look.strong, look.mono.map(f32::to_bits)).hash(&mut hasher);
        }
        let key = hasher.finish();
        if let Some(&width) = self.widths.get(&key) {
            return width;
        }
        let mut layout = self.inked(words, options, looks);
        let [width, _] = layout.total_size(&mut self.system);
        self.widths.insert(key, width);
        width
    }
    /// What a layout of [`Text::inked`] shows, in its own colours.
    pub fn painted(&mut self, layout: &Layout, light: bool) -> Mask {
        const NONE: [u8; 4] = [0; 4];
        let image = layout.raster(&mut self.system, 0..0, None, NONE, NONE);
        let own = image.pixels.chunks_exact(4);
        let own: Vec<Paint> = own
            .map(|p| [p[0], p[1], p[2], weigh(p[3], light)])
            .collect();
        Mask {
            width: image.width,
            height: image.height,
            cover: own.iter().map(|p| p[3]).collect(),
            own: Some(own),
        }
    }
    /// Ascent and descent for a size of 1.
    pub fn metrics(&self, mono: bool) -> (f32, f32) {
        self.metrics[usize::from(mono)]
    }
    /// Puts other words in a layout of [`Text::editable`].
    pub fn change(&mut self, layout: &mut Layout, words: &str) {
        layout.change(&mut self.system, words);
        if layout.missing_glyphs() > 0 && self.search() {
            *layout = Layout::new(&mut self.system, words, layout.options());
        }
    }
    /// What a layout shows of itself: the ground of the bytes `chosen`, if
    /// any are, and the letters, which have inks of their own when `inked`.
    pub fn masks(
        &mut self,
        layout: &Layout,
        chosen: &Range<usize>,
        light: bool,
        inked: bool,
    ) -> (Option<Arc<Mask>>, Arc<Mask>) {
        let letters = asked(light);
        let mut draw = |chosen: Range<usize>| {
            let image = layout.raster(&mut self.system, chosen, None, letters, letters);
            mask((image.width, image.height), &image.pixels, letters)
        };
        let ink = draw(0..0);
        let ground = (!chosen.is_empty()).then(|| {
            // The engine draws the letters onto it. What they cover wholly is
            // left out, as they are drawn there again.
            let mut both = draw(chosen.clone());
            for (cover, &letters) in both.cover.iter_mut().zip(&ink.cover) {
                *cover = if letters < *cover { *cover } else { 0 };
            }
            both.own = None;
            Arc::new(both)
        });
        let ink = if inked {
            self.painted(layout, light)
        } else {
            ink
        };
        (ground, Arc::new(ink))
    }

    /// Adds the system's Chinese face, once and only when something needs it:
    /// it is some 20 MB. Answers whether there is now more to draw with.
    fn search(&mut self) -> bool {
        if std::mem::replace(&mut self.searched, true) {
            return false;
        }
        #[cfg(feature = "cjk")]
        if let Some((bytes, _)) = crate::design::typography::system_cjk_font() {
            self.system = TextSystem::new(fonts().into_iter().chain([bytes.clone()])).unjoined();
            return true;
        }
        false
    }
}

fn fonts() -> Vec<Vec<u8>> {
    let mut fonts = crate::text::controls::bundled_fonts();
    // The symbols and emoji that every family falls back to.
    let symbols = [
        epaint_default_fonts::NOTO_EMOJI_REGULAR,
        epaint_default_fonts::EMOJI_ICON,
        crate::design::typography::MUSIC_SYMBOLS_BYTES,
    ];
    fonts.extend(symbols.map(<[u8]>::to_vec));
    fonts
}

/// What a font is called, with its weight.
#[cfg(feature = "accesskit")]
fn called(bytes: &[u8]) -> Option<String> {
    let face = ttf_parser::Face::parse(bytes, 0).ok()?;
    let full = |name: &ttf_parser::name::Name<'_>| {
        name.name_id == ttf_parser::name_id::FULL_NAME && name.is_unicode()
    };
    face.names().into_iter().find(full)?.to_string()
}

/// A font's ascent and descent for a size of 1.
fn height(bytes: &[u8]) -> (f32, f32) {
    ttf_parser::Face::parse(bytes, 0).map_or((1.0, 0.25), |face| {
        let em = f32::from(face.units_per_em());
        let up = f32::from(face.ascender()) / em;
        (up, -f32::from(face.descender()) / em)
    })
}

/// Which side of its width a row stands on, for the engine.
pub fn aligned(side: Side) -> Align {
    match side {
        Side::Start => Align::Left,
        Side::Middle => Align::Center,
        Side::End => Align::Right,
    }
}

/// The colour letters are asked of the engine in. A mask has none, but the
/// engine draws the soft edges of light letters stronger: they look thinner on
/// a dark ground than the same letters the other way round.
fn asked(light: bool) -> [u8; 4] {
    if light {
        [0, 0, 0, 255]
    } else {
        [255; 4]
    }
}

/// Whether letters of this colour are dark ones, as the engine counts them.
pub fn dark(color: Color) -> bool {
    let [r, g, b, _] = super::colors::paint(color);
    [r, g, b].map(u32::from).iter().sum::<u32>() <= 3 * 127
}

/// Turns text drawn in `ink` into a mask, and keeps the colours of what has its
/// own.
fn mask((width, height): (usize, usize), pixels: &[u8], ink: [u8; 4]) -> Mask {
    let own: Vec<Paint> = pixels
        .chunks_exact(4)
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect();
    let plain = own.iter().all(|p| p[3] == 0 || p[..3] == ink[..3]);
    Mask {
        width,
        height,
        cover: own.iter().map(|p| p[3]).collect(),
        own: (!plain).then_some(own),
    }
}

/// What [`asked`] does, for letters the engine draws in colours of their own:
/// it leaves those as they are.
fn weigh(cover: u8, light: bool) -> u8 {
    if light {
        return cover;
    }
    let c = u32::from(cover);
    ((2 * 255 * c - c * c + 127) / 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inked(mask: &Mask) -> (usize, usize) {
        let rows: Vec<usize> = (0..mask.height)
            .filter(|y| {
                let row = y * mask.width;
                mask.cover[row..row + mask.width].iter().any(|&c| c > 128)
            })
            .collect();
        (rows[0], rows[rows.len() - 1])
    }

    #[test]
    fn letters_stand_on_the_baseline_whatever_the_line_height() {
        let mut text = Text::new();
        for scale in [1.0, 1.5, 2.0] {
            for line in [None, Some(16.0), Some(34.0)] {
                let face = Face {
                    line,
                    ..Face::plain(13.0)
                };
                let run = text.run("H", face, None, scale, false);
                let letters = text.letters(&run);
                let (_, last) = inked(&letters.mask);
                let bottom = run.place(letters, 0.0, 0.0).1 + last as i32 + 1;
                let want = 0.96875 * 13.0 * scale;
                assert!((bottom as f32 - want).abs() <= 1.0, "{bottom} {want}");
            }
        }
    }

    #[test]
    fn a_run_is_as_wide_as_its_words_and_wraps_to_its_room() {
        let mut text = Text::new();
        let face = Face::from(Token::Body);
        let one = text.run("word", face, None, 1.0, false);
        let two = text.run("word word", face, None, 1.0, false);
        assert!(two.width > one.width * 2.0 && one.height == 18.0);
        let wrapped = text.run("word word", face, Some(one.width), 1.0, false);
        assert!((wrapped.width - one.width).abs() < 0.5);
        assert_eq!(wrapped.height, 36.0);
        // Twice the pixels, the same points.
        let sharp = text.run("word word", face, None, 2.0, false);
        assert!((sharp.width - two.width).abs() < 0.6);
        let wide = |text: &mut Text, run| text.letters(run).mask.width;
        assert!(wide(&mut text, &sharp) > wide(&mut text, &two) * 3 / 2);
    }

    #[test]
    fn letters_stay_within_the_reach_of_their_run() {
        let mut text = Text::new();
        for words in [
            "fj",
            "\u{100}\u{301}\u{302}g",
            "नमस्ते",
            "a\nb",
            "",
            "\u{1F600}",
        ] {
            let run = text.run(words, Face::plain(20.0), None, 1.5, false);
            let reach = run.reach(40.0, 60.0, 1.5);
            let letters = text.letters(&run);
            let (x, y) = run.place(letters, 40.0, 60.0);
            let area = letters.mask.area(x, y);
            assert_eq!(area.and(reach), area, "{words:?}");
        }
    }

    #[test]
    fn a_run_is_kept_while_it_is_used() {
        let mut text = Text::new();
        let face = Face::from(Token::Caption);
        let first = text.run("kept", face, None, 1.0, false);
        for i in 0..KEPT {
            text.run(&i.to_string(), face, None, 1.0, false);
        }
        text.next_frame(false);
        let again = text.run("kept", face, None, 1.0, false);
        assert!(Rc::ptr_eq(&first, &again));
        text.next_frame(false);
        assert_eq!(text.runs.len(), 1);
    }

    #[test]
    fn nothing_and_other_scripts_do_not_panic() {
        let mut text = Text::new();
        for words in ["", " ", "שלום", "مرحبا", "नमस्ते", "a\nb"] {
            let run = text.run(words, Face::plain(14.0), None, 1.25, true);
            text.letters(&run);
        }
    }
}

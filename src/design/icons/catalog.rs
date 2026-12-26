/// Which dock icon to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Box,
    Point,
    Hand,
    Paint,
    Erase,
    Polygon,
    ZoomIn,
    ZoomOut,
    Rotate,
    Grid,
    /// Raster source layer — the photograph itself.
    Image,
    /// Text-modality badge — lines on a page.
    TextDoc,
    /// A plain page with a folded corner: a file with nothing more to say.
    File,
    /// Axe language source — a small hatchet, with a separate blade and handle.
    Axe,
    /// Video-modality badge — a frame with a play mark.
    Video,
    /// Audio-modality badge — a waveform, not a speaker: a speaker glyph reads as
    /// "playback control" everywhere else in the kit; this one only ever labels content.
    Audio,
    Back,
    Forward,
    /// Completion toggle: a single affirmative checkmark.
    Complete,
    Reset,
    /// Close or dismiss the current surface: a plain X with no destructive meaning.
    Close,
    /// Clear/delete content: a trash can. Do not use this to close a surface.
    Clear,
    Queue,
    Copy,
    Cut,
    Paste,
    Swap,
    Polyline,
    /// The ellipse TOOL — an outlined oval, wider than tall so it cannot be mistaken
    /// for the circle that already means "point" or "record". A vector editor draws
    /// ellipses and had been standing in with `Polygon`, which reads as a mistake
    /// rather than as a gap (studio/docs/kit-consumer.md, gap 7).
    Ellipse,
    /// The pen TOOL — a nib: shoulders, a vent hole, a slit, and a point. The bezier
    /// tool has been drawn this way since Illustrator 1.0, which is the whole reason
    /// to draw it this way and not another.
    Pen,
    /// The type TOOL — a serif "T" with feet. `TextDoc` is a DOCUMENT (lines on a
    /// page) and cannot stand in for it: one says "this file is text", the other says
    /// "click here and type".
    TypeT,
    FlipH,
    FlipV,
    Select,
    /// Image-level classification: a ticked checkbox (the whole frame gets a label, and the
    /// panel below it is literally a column of checkboxes).
    Classify,
    /// Assist click-to-segment: a magic wand with a spark at its tip (one click, one object).
    Wand,
    /// Assist whole-frame partition: one large four-point sparkle with two small companions
    /// (the model answers the whole frame at once, not one click).
    Sparkle,
    // ---- dashboard nav (sidebar tabs) ----
    /// Home: a house — roof, walls, door (owner 2026-08-06: "Home for home too"; the grid
    /// read as "dashboard", not "home").
    House,
    /// A closed padlock — shackle down, body solid-outlined, keyhole centred. The only
    /// glyph in the kit chosen for readability by someone who cannot read the interface at
    /// all: a padlock is close to a universal sign, which is the whole reason the welcome
    /// screen leans on it instead of a sentence.
    Lock,
    /// Projects: a folder.
    Folder,
    /// Scenes: an isometric cube.
    Cube,
    /// Tasks: a checklist — one ticked row above two plain rows.
    Checklist,
    /// Sort low-to-high / oldest-to-newest: descending line lengths plus an upward arrow.
    SortAsc,
    /// Sort high-to-low / newest-to-oldest: descending line lengths plus a downward arrow.
    SortDesc,
    /// Compact toolbar direction: upward arrow, without implying back/previous navigation.
    ArrowUp,
    /// Compact toolbar direction: downward arrow, without implying next/forward navigation.
    ArrowDown,
    /// What a button that drops something ends in.
    ChevronDown,
    /// Entities: a label tag with its eyelet.
    Tag,
    /// Campaign: a pennant on a pole.
    Flag,
    /// Plugins: a 2×2 module grid with one tile detached.
    Modules,
    /// Compute: a chip with pins.
    Chip,
    /// CPU resource: a processor package with a marked die.
    Cpu,
    /// RAM resource: a DIMM stick with memory packages and edge contacts.
    Memory,
    /// GPU resource: an expansion card with a cooling fan.
    Gpu,
    /// Storage resource: a stacked disk platter.
    Disk,
    /// `NVMe` storage bus: a horizontal M.2 module with controller packages.
    Nvme,
    /// SATA storage bus: a compact drive body with its split edge connector.
    Sata,
    /// Datasets: three stacked plates seen edge-on — a frozen collection, not a folder
    /// (Folder is Projects) and not a cube (Cube is Scenes). The stack is the one shape
    /// that reads as "many frames, sealed together" at 16 pt.
    Layers,
    /// Settings: a gear — ring, hub, and radial teeth.
    Gear,
    /// Task details: three ascending meter bars — the page it opens is completeness
    /// meters and per-entity figures (owner 2026-08-06: the second checklist said
    /// nothing about what the button does).
    Stats,
    /// A sidebar: a window with its left column marked off — the app's own rail
    /// of places, and the control that shows or hides it.
    Sidebar,
    // ---- boolean path ops: two source discs, ghosted, with the RESULT contour solid ----
    /// Union: both discs' outer contour.
    Union,
    /// Difference: the left disc with the right one bitten out of it.
    Difference,
    /// Intersect: the lens the two discs share.
    Intersect,
    /// Set operations: overlapping source shapes with a menu ellipsis.
    SetOps,
    /// Weld: two vector boundaries fused into one shared junction.
    Weld,
    /// Delete: a compact trash can. Used by the hover-to-delete polygon tool.
    Delete,
    /// Move to entity: a polygon crossing into a label tag.
    MoveTo,
    /// More actions: three dots. The app had no glyph for "there is a menu here", so every
    /// menu grew its own text chip and no two looked alike — this is the one affordance.
    More,
    /// Search/filter: a magnifying glass. Distinct from viewport zoom actions.
    Search,
    /// Language selection: a translation glyph beside a Latin A, drawn without fonts.
    Language,
    // ---- plugin cards (Settings ▸ Plugins) ----
    // One glyph per capability. The nav reuses House/Cube/Flag/Chip/Modules/Gear; these five
    // are the ones the set was missing, drawn to the same 24-box, 2 pt stroke as the rest so
    // a plugin card reads as the same object as a nav row.
    /// Photography: a camera — body, viewfinder bump, lens.
    Camera,
    /// Sounds: a speaker cone with two emitted arcs.
    Speaker,
    /// Muted: the speaker cone with a cross where its sound would be.
    Mute,
    /// Seeing, reading: an almond eye with its pupil.
    Eye,
    /// Singing: a microphone on its stand (Melody).
    Microphone,
    /// Studying: two flash cards, one fanned behind the other (Lerneo).
    Cards,
    /// Cloud: the classic three-lobe contour on a flat base.
    Cloud,
    /// Developer: a trace pulse — the cadence diagnostics this plugin records, as a waveform.
    Pulse,
    /// Racing: a tachometer — a swept dial with its needle past centre.
    Gauge,
    /// Expand the collapsed side rail: the panel outline with its rail column and a chevron
    /// pointing the way the edge will travel.
    ///
    /// Deliberately NOT `Forward` — that arrow means "next FRAME" everywhere else in this
    /// app, and wearing it on a panel control made the rail read as navigation history.
    /// There is no matching collapse glyph on purpose: an EXPANDED rail is collapsed by
    /// dragging its border, so the only state needing a button is the one with no border
    /// left to grab.
    PanelExpand,
    /// Veil: a die. The plugin's whole premise is that WHO you are is rolled, not chosen —
    /// three pips on the diagonal, the face a die shows when it has just landed.
    Dice,
    /// A faceted gemstone: a clipped crown over a pointed pavilion.
    Gem,
    /// Add — a bare plus. Exists so "add X" affordances stop borrowing the icon of the
    /// thing they add (a Cloud "Add machine" read as one more remote machine).
    Plus,
    Minus,
    /// Inputs: a keyboard — body outline, a grid of keycaps, one wide spacebar. The Inputs
    /// tab hosts keyboard/mouse/controller configuration; a keyboard reads as "input device"
    /// before the label does, the same reason Compute wears a chip and Datasets a stack.
    Keyboard,
    /// Calculator: a tall body, a display line across the top, a 3×3 grid of keys.
    Calculator,
    /// Contacts: a person — a round head over the curve of the shoulders.
    Person,
    /// World clock: a dial with its hour and minute hands.
    Clock,
    /// Fitness: a heart — two lobes meeting in a point.
    Heart,
    /// Logs: entries, each a mark at the margin then its line of text.
    Log,
    /// Typing: one keycap seen from above — the key's skirt around its smaller top.
    Keycap,
    /// Play: a solid triangle pointing right — start playback.
    Play,
    /// Pause: two upright bars — hold playback where it is.
    Pause,
    /// Nonograms: a 3×3 grid with a picture's cells filled, its clue ticks above
    /// and to the left.
    Nonogram,
    /// Dots and Boxes: a 3×3 grid of dots, one box closed and a second half drawn.
    Dots,
    /// Drift: a bathroom scale seen from above, a dial window with its needle.
    Scale,
    /// Snooker: a cue's tip coming in at an angle to the cue ball, an object ball
    /// beyond it.
    Cue,
    /// Solitaire: a spade, filled.
    Spade,
    /// FreeCell: a club, filled.
    Club,
    /// 21: a diamond, filled, the suit rather than the gem.
    Diamond,
    /// Draughts: four squares of a board, two with pieces on them.
    Draughts,
    /// Backgammon: two points of the board, and a man.
    Backgammon,
    /// Okey: a numbered tile with another behind it.
    Tile,
    /// Hearts: a card with a heart on it.
    HeartCard,
    /// Batak: a trick, the four cards that four people have played.
    Trick,
    /// Tables: a sheet of cells under a filled row of headings.
    Spreadsheet,
    /// Brightness: a disc with eight short rays.
    Sun,
    /// Night light and suspend: a crescent.
    Moon,
    /// Power off: the standby symbol, a broken ring with a bar through its gap.
    Power,
    /// Wi-Fi: three nested arcs over a dot.
    Wifi,
    /// Bluetooth: the rune, a stem with two crossing chevrons.
    Bluetooth,
    /// Log out: an open door frame with an arrow leaving it.
    LogOut,
    /// A capability this build cannot describe: a question mark. Deliberately the ONE glyph
    /// that names an absence — it labels the badge a plugin earns by requesting an authority
    /// newer than the reader's Atlas, where inventing a friendlier icon would misreport what
    /// is actually known.
    Undescribed,
}

impl Icon {
    /// Every icon, in declaration order: for galleries and pickers. A test reads the
    /// enum's source and fails when a variant is missing here.
    pub const ALL: [Self; 114] = [
        Self::Box,
        Self::Point,
        Self::Hand,
        Self::Paint,
        Self::Erase,
        Self::Polygon,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::Rotate,
        Self::Grid,
        Self::Image,
        Self::TextDoc,
        Self::File,
        Self::Axe,
        Self::Video,
        Self::Audio,
        Self::Back,
        Self::Forward,
        Self::Complete,
        Self::Reset,
        Self::Close,
        Self::Clear,
        Self::Queue,
        Self::Copy,
        Self::Cut,
        Self::Paste,
        Self::Swap,
        Self::Polyline,
        Self::Ellipse,
        Self::Pen,
        Self::TypeT,
        Self::FlipH,
        Self::FlipV,
        Self::Select,
        Self::Classify,
        Self::Wand,
        Self::Sparkle,
        Self::House,
        Self::Lock,
        Self::Folder,
        Self::Cube,
        Self::Checklist,
        Self::SortAsc,
        Self::SortDesc,
        Self::ArrowUp,
        Self::ArrowDown,
        Self::ChevronDown,
        Self::Tag,
        Self::Flag,
        Self::Modules,
        Self::Chip,
        Self::Cpu,
        Self::Memory,
        Self::Gpu,
        Self::Disk,
        Self::Nvme,
        Self::Sata,
        Self::Layers,
        Self::Gear,
        Self::Stats,
        Self::Sidebar,
        Self::Union,
        Self::Difference,
        Self::Intersect,
        Self::SetOps,
        Self::Weld,
        Self::Delete,
        Self::MoveTo,
        Self::More,
        Self::Search,
        Self::Language,
        Self::Camera,
        Self::Speaker,
        Self::Mute,
        Self::Eye,
        Self::Microphone,
        Self::Cards,
        Self::Cloud,
        Self::Pulse,
        Self::Gauge,
        Self::PanelExpand,
        Self::Dice,
        Self::Gem,
        Self::Plus,
        Self::Minus,
        Self::Keyboard,
        Self::Calculator,
        Self::Person,
        Self::Clock,
        Self::Heart,
        Self::Log,
        Self::Keycap,
        Self::Play,
        Self::Pause,
        Self::Nonogram,
        Self::Dots,
        Self::Scale,
        Self::Cue,
        Self::Spade,
        Self::Club,
        Self::Diamond,
        Self::Draughts,
        Self::Backgammon,
        Self::Tile,
        Self::HeartCard,
        Self::Trick,
        Self::Spreadsheet,
        Self::Sun,
        Self::Moon,
        Self::Power,
        Self::Wifi,
        Self::Bluetooth,
        Self::LogOut,
        Self::Undescribed,
    ];

    /// The variant's name, as written in code (`Icon::Gem` → `"Gem"`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Box => "Box",
            Self::Point => "Point",
            Self::Hand => "Hand",
            Self::Paint => "Paint",
            Self::Erase => "Erase",
            Self::Polygon => "Polygon",
            Self::ZoomIn => "ZoomIn",
            Self::ZoomOut => "ZoomOut",
            Self::Rotate => "Rotate",
            Self::Grid => "Grid",
            Self::Image => "Image",
            Self::TextDoc => "TextDoc",
            Self::File => "File",
            Self::Axe => "Axe",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Back => "Back",
            Self::Forward => "Forward",
            Self::Complete => "Complete",
            Self::Reset => "Reset",
            Self::Close => "Close",
            Self::Clear => "Clear",
            Self::Queue => "Queue",
            Self::Copy => "Copy",
            Self::Cut => "Cut",
            Self::Paste => "Paste",
            Self::Swap => "Swap",
            Self::Polyline => "Polyline",
            Self::Ellipse => "Ellipse",
            Self::Pen => "Pen",
            Self::TypeT => "TypeT",
            Self::FlipH => "FlipH",
            Self::FlipV => "FlipV",
            Self::Select => "Select",
            Self::Classify => "Classify",
            Self::Wand => "Wand",
            Self::Sparkle => "Sparkle",
            Self::House => "House",
            Self::Lock => "Lock",
            Self::Folder => "Folder",
            Self::Cube => "Cube",
            Self::Checklist => "Checklist",
            Self::SortAsc => "SortAsc",
            Self::SortDesc => "SortDesc",
            Self::ArrowUp => "ArrowUp",
            Self::ArrowDown => "ArrowDown",
            Self::ChevronDown => "ChevronDown",
            Self::Tag => "Tag",
            Self::Flag => "Flag",
            Self::Modules => "Modules",
            Self::Chip => "Chip",
            Self::Cpu => "Cpu",
            Self::Memory => "Memory",
            Self::Gpu => "Gpu",
            Self::Disk => "Disk",
            Self::Nvme => "Nvme",
            Self::Sata => "Sata",
            Self::Layers => "Layers",
            Self::Gear => "Gear",
            Self::Stats => "Stats",
            Self::Sidebar => "Sidebar",
            Self::Union => "Union",
            Self::Difference => "Difference",
            Self::Intersect => "Intersect",
            Self::SetOps => "SetOps",
            Self::Weld => "Weld",
            Self::Delete => "Delete",
            Self::MoveTo => "MoveTo",
            Self::More => "More",
            Self::Search => "Search",
            Self::Language => "Language",
            Self::Camera => "Camera",
            Self::Speaker => "Speaker",
            Self::Mute => "Mute",
            Self::Eye => "Eye",
            Self::Microphone => "Microphone",
            Self::Cards => "Cards",
            Self::Cloud => "Cloud",
            Self::Pulse => "Pulse",
            Self::Gauge => "Gauge",
            Self::PanelExpand => "PanelExpand",
            Self::Dice => "Dice",
            Self::Gem => "Gem",
            Self::Plus => "Plus",
            Self::Minus => "Minus",
            Self::Keyboard => "Keyboard",
            Self::Calculator => "Calculator",
            Self::Person => "Person",
            Self::Clock => "Clock",
            Self::Heart => "Heart",
            Self::Log => "Log",
            Self::Keycap => "Keycap",
            Self::Play => "Play",
            Self::Pause => "Pause",
            Self::Nonogram => "Nonogram",
            Self::Dots => "Dots",
            Self::Scale => "Scale",
            Self::Cue => "Cue",
            Self::Spade => "Spade",
            Self::Club => "Club",
            Self::Diamond => "Diamond",
            Self::Draughts => "Draughts",
            Self::Backgammon => "Backgammon",
            Self::Tile => "Tile",
            Self::HeartCard => "HeartCard",
            Self::Trick => "Trick",
            Self::Spreadsheet => "Spreadsheet",
            Self::Sun => "Sun",
            Self::Moon => "Moon",
            Self::Power => "Power",
            Self::Wifi => "Wifi",
            Self::Bluetooth => "Bluetooth",
            Self::LogOut => "LogOut",
            Self::Undescribed => "Undescribed",
        }
    }
}

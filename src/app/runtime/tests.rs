use super::*;

use std::collections::HashMap;
use std::time::Duration;

use crate::app::prefs::{PrefDef, PrefKind, PrefValue};

/// A fake environment: `Harness::parse` over a map, so no test touches
/// `std::env::set_var` (unsafe since 1.82; the kit denies `unsafe`).
fn env(pairs: &[(&str, &str)]) -> Harness {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    Harness::parse(|key| map.get(key).cloned())
}

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

fn schema() -> PrefSchema {
    PrefSchema {
        app: "probe",
        prefs: vec![PrefDef {
            key: "wrap",
            label: "Word wrap",
            group: "Editing",
            kind: PrefKind::Bool,
            default: PrefValue::Bool(true),
        }],
    }
}

// --- Harness parsing: every variable, bad values ignored ---

#[test]
fn empty_environment_is_not_a_harness() {
    let harness = env(&[]);
    assert_eq!(harness, Harness::default());
    assert!(!harness.is_harness);
}

#[test]
fn size_parses_wxh_and_trims() {
    assert_eq!(
        env(&[("RASAT_SIZE", "1600x900")]).size,
        Some([1600.0, 900.0])
    );
    assert_eq!(
        env(&[("RASAT_SIZE", " 800 x 600 ")]).size,
        Some([800.0, 600.0])
    );
}

#[test]
fn size_bad_values_are_ignored() {
    for bad in ["1600", "1600,900", "wide x tall", "", "x", "1600x"] {
        assert_eq!(env(&[("RASAT_SIZE", bad)]).size, None, "{bad:?}");
    }
}

#[test]
fn pos_parses_x_comma_y() {
    assert_eq!(env(&[("RASAT_POS", "1920,0")]).pos, Some([1920.0, 0.0]));
    assert_eq!(env(&[("RASAT_POS", "-10, 5.5")]).pos, Some([-10.0, 5.5]));
}

#[test]
fn pos_bad_values_are_ignored() {
    for bad in ["1920x0", "1920", "a,b", ""] {
        assert_eq!(env(&[("RASAT_POS", bad)]).pos, None, "{bad:?}");
    }
}

#[test]
fn zoom_parses_a_positive_finite_float() {
    assert_eq!(env(&[("RASAT_ZOOM", "1.6")]).zoom, Some(1.6));
    assert_eq!(env(&[("RASAT_ZOOM", " 2 ")]).zoom, Some(2.0));
}

#[test]
fn zoom_bad_values_are_ignored() {
    for bad in ["big", "0", "-1", "inf", "NaN", ""] {
        assert_eq!(env(&[("RASAT_ZOOM", bad)]).zoom, None, "{bad:?}");
    }
}

#[test]
fn shot_is_a_path() {
    assert_eq!(
        env(&[("RASAT_SHOT", "/tmp/shot.png")]).shot,
        Some(PathBuf::from("/tmp/shot.png"))
    );
    assert_eq!(env(&[("RASAT_SHOT", "")]).shot, None);
}

#[test]
fn shot_at_parses_seconds() {
    assert_eq!(env(&[("RASAT_SHOT_AT", "11.5")]).shot_at, Some(11.5));
    assert_eq!(env(&[("RASAT_SHOT_AT", "chorus")]).shot_at, None);
}

#[test]
fn record_reads_dir_and_companions() {
    let harness = env(&[
        ("RASAT_RECORD", "/tmp/film"),
        ("RASAT_RECORD_FROM", "2.5"),
        ("RASAT_RECORD_TO", "4"),
        ("RASAT_RECORD_FPS", "24"),
    ]);
    let recording = harness.record.expect("a recording");
    assert_eq!(recording.dir, PathBuf::from("/tmp/film"));
    assert_eq!(recording.from, 2.5);
    assert_eq!(recording.to, Some(4.0));
    assert_eq!(recording.fps, 24.0);
    assert_eq!(recording.total_frames(), Some(36));
}

#[test]
fn record_companions_default_and_bad_values_fall_back() {
    let harness = env(&[
        ("RASAT_RECORD", "/tmp/film"),
        ("RASAT_RECORD_FROM", "start"),
        ("RASAT_RECORD_TO", "end"),
        ("RASAT_RECORD_FPS", "-3"),
    ]);
    let recording = harness.record.expect("a recording");
    assert_eq!(recording.from, 0.0);
    assert_eq!(recording.to, None);
    assert_eq!(recording.fps, 30.0);
    assert_eq!(recording.total_frames(), None, "no end, no frame count yet");
}

#[test]
fn record_companions_without_a_dir_record_nothing() {
    let harness = env(&[("RASAT_RECORD_TO", "4"), ("RASAT_RECORD", "")]);
    assert_eq!(harness.record, None);
    assert!(!harness.is_harness);
}

#[test]
fn fixture_is_a_trimmed_name_and_empty_is_unset() {
    assert_eq!(
        env(&[("RASAT_FIXTURE", "busy")]).fixture.as_deref(),
        Some("busy")
    );
    assert_eq!(
        env(&[("RASAT_FIXTURE", " idle ")]).fixture.as_deref(),
        Some("idle")
    );
    assert_eq!(env(&[("RASAT_FIXTURE", "")]).fixture, None);
    assert_eq!(env(&[("RASAT_FIXTURE", "   ")]).fixture, None);
    assert_eq!(env(&[]).fixture, None);
}

#[test]
fn fixture_alone_does_not_make_a_harness_run() {
    // A fixture says what to show, not where the window goes.
    assert!(!env(&[("RASAT_FIXTURE", "busy")]).is_harness);
}

/// The harness could not reach the phone's chrome at all. `host::compact` is a `cfg!` —
/// wasm32 and Android, nothing else — so `RASAT_SIZE=420x760` on a desk binary draws DESK
/// chrome at phone width, and every "phone screenshot" the family has taken of a desk
/// build is a picture of the wrong surface. The launcher's phone list had never been
/// photographed at all.
///
/// One test for both halves, deliberately: the override lives in a thread-local (the
/// thread that reads the harness is the thread that runs the frames), so parsing it and
/// reading it back must happen on one thread or the test proves nothing about the pair.
/// It ends by parsing an environment WITHOUT the variable, which is what clears it — both
/// because that is the contract and because `--test-threads=1` would otherwise leave this
/// thread compact for every test after it.
#[cfg(feature = "egui")]
#[test]
fn rasat_host_compact_reaches_the_phone_surface_on_a_desk_binary() {
    let wide = egui::Context::default();
    let frame = |ctx: &egui::Context, width: f32| {
        let mut compact = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 760.0),
                )),
                ..Default::default()
            },
            |ctx| compact = Some(crate::app::host::compact(ctx)),
        );
        compact.expect("one frame ran")
    };

    assert!(
        !frame(&wide, 420.0),
        "without the variable a desk binary keeps its own chrome, however narrow — \
         this is the bug the seam exists for, and it must still be the default"
    );
    let harness = env(&[("RASAT_HOST", HOST_COMPACT), ("RASAT_SIZE", "420x760")]);
    assert!(harness.compact, "parse must see the variable");
    assert!(
        frame(&wide, 420.0),
        "and `host::compact` must honour it on a desk target"
    );
    assert!(
        frame(&wide, 1920.0),
        "the override is the whole answer, not merely the chrome half: a harness that \
         asked for the phone's surface gets it at whatever width it drives"
    );

    assert!(
        !env(&[("RASAT_HOST", "desk")]).compact,
        "one setting, not a host picker: anything else is no override"
    );
    assert!(
        !crate::app::host::forced_compact(),
        "and it cleared on the way"
    );
    assert!(!env(&[]).compact);
}

/// It is a SEAM, not a setting: a harness run is a run driven by a script, and asking for
/// the phone's chrome is not asking for an isolated window.
#[test]
fn asking_for_the_phone_surface_is_not_by_itself_a_harness_run() {
    let harness = env(&[("RASAT_HOST", HOST_COMPACT)]);
    assert!(harness.compact);
    assert!(!harness.is_harness);
    crate::app::host::set_compact(false);
}

#[test]
fn every_variable_at_once() {
    let harness = env(&[
        ("RASAT_SIZE", "1280x720"),
        ("RASAT_POS", "0,0"),
        ("RASAT_ZOOM", "1.25"),
        ("RASAT_SHOT", "/tmp/a.png"),
        ("RASAT_SHOT_AT", "3"),
        ("RASAT_RECORD", "/tmp/r"),
        ("RASAT_FIXTURE", "busy"),
    ]);
    assert_eq!(harness.fixture.as_deref(), Some("busy"));
    assert_eq!(harness.size, Some([1280.0, 720.0]));
    assert_eq!(harness.pos, Some([0.0, 0.0]));
    assert_eq!(harness.zoom, Some(1.25));
    assert_eq!(
        harness.shot.as_deref(),
        Some(std::path::Path::new("/tmp/a.png"))
    );
    assert_eq!(harness.shot_at, Some(3.0));
    assert!(harness.record.is_some());
    assert!(harness.is_harness);
    assert_eq!(harness.frames(), 0);
}

// --- The persistence isolation decision ---

#[test]
fn size_zoom_shot_and_record_each_make_a_harness_run() {
    for (key, value) in [
        ("RASAT_SIZE", "800x600"),
        ("RASAT_ZOOM", "1.5"),
        ("RASAT_SHOT", "/tmp/s.png"),
        ("RASAT_RECORD", "/tmp/r"),
    ] {
        assert!(env(&[(key, value)]).is_harness, "{key} should isolate");
    }
}

#[test]
fn pos_and_shot_at_alone_do_not() {
    // Position only steers the window onto a monitor; SHOT_AT without SHOT is inert.
    assert!(!env(&[("RASAT_POS", "0,0")]).is_harness);
    assert!(!env(&[("RASAT_SHOT_AT", "3")]).is_harness);
}

#[test]
fn a_bad_value_does_not_make_a_harness_run() {
    assert!(!env(&[("RASAT_SIZE", "wide")]).is_harness);
    assert!(!env(&[("RASAT_ZOOM", "0")]).is_harness);
}

#[test]
fn a_real_run_enables_eframe_persistence_so_window_geometry_survives_restart() {
    assert_eq!(persistence("io.example.App", false), (true, None));
}

#[test]
fn a_harness_run_neither_reads_nor_leaves_geometry() {
    let (persist_window, path) = persistence("io.example.App", true);
    assert!(!persist_window);
    let path = path.expect("a throwaway state file");
    assert!(path.starts_with(std::env::temp_dir()));
    let run = std::process::id();
    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some(format!("io.example.App-{run}-harness-state.ron").as_str()),
        "two runs never share one"
    );
}

// --- The --dump-schema seam ---

#[test]
fn dump_schema_prints_the_app_schema() {
    let spec = AppSpec {
        schema: Some(schema),
        ..AppSpec::default()
    };
    let Seam::DumpSchema(text) = seam(&spec, &args(&["--dump-schema"])) else {
        panic!("expected the schema seam");
    };
    assert_eq!(text, crate::app::prefs::schema_toml(&schema()));
    assert!(text.contains("key = \"wrap\""));
}

#[test]
fn dump_schema_without_a_schema_prints_an_empty_one() {
    let spec = AppSpec {
        name: "Bare",
        ..AppSpec::default()
    };
    let Seam::DumpSchema(text) = seam(&spec, &args(&["--dump-schema"])) else {
        panic!("expected the schema seam");
    };
    assert!(text.starts_with("app = \"Bare\"\n"));
    assert!(!text.contains("[[setting]]"));
}

#[test]
fn dump_schema_wins_over_whatever_follows() {
    let spec = AppSpec::default();
    assert!(matches!(
        seam(&spec, &args(&["--dump-schema", "notes.txt"])),
        Seam::DumpSchema(_)
    ));
}

#[test]
fn plain_arguments_reach_an_app_that_declares_a_positional() {
    let spec = AppSpec {
        positional: Positional::File("the text file to open"),
        ..AppSpec::default()
    };
    assert_eq!(
        seam(&spec, &args(&["notes.txt", "-v"])),
        Seam::Launch(args(&["notes.txt", "-v"]))
    );
    assert_eq!(seam(&spec, &[]), Seam::Launch(Vec::new()));
}

#[test]
fn a_positional_is_refused_when_the_spec_declares_none() {
    let spec = AppSpec::default();
    assert_eq!(spec.positional, Positional::None);
    assert_eq!(
        seam(&spec, &args(&["notes.txt"])),
        Seam::UnexpectedArgument("notes.txt".to_owned())
    );
    // `--` ends flags, but what follows is still a positional — still refused.
    assert_eq!(
        seam(&spec, &args(&["--", "notes.txt"])),
        Seam::UnexpectedArgument("notes.txt".to_owned())
    );
    // Nothing at all is fine.
    assert_eq!(seam(&spec, &[]), Seam::Launch(Vec::new()));
}

#[test]
fn a_valued_flag_is_not_a_positional() {
    // Only the leading argument is judged: what follows a declared flag is
    // that flag's business, so launcher's `--cast hello` still launches.
    let spec = AppSpec {
        flags: &[("--cast", "speak the rest and exit")],
        ..AppSpec::default()
    };
    assert_eq!(
        seam(&spec, &args(&["--cast", "hello"])),
        Seam::Launch(args(&["--cast", "hello"]))
    );
}

#[test]
fn an_unknown_leading_flag_is_an_error_not_a_file() {
    let spec = AppSpec::default();
    assert_eq!(
        seam(&spec, &args(&["--cast", "hello"])),
        Seam::UnknownFlag("--cast".to_owned())
    );
}

#[test]
fn a_flag_the_app_declares_passes_through() {
    let spec = AppSpec {
        flags: &[("--cast", "speak the rest and exit")],
        ..AppSpec::default()
    };
    assert_eq!(
        seam(&spec, &args(&["--cast", "hello"])),
        Seam::Launch(args(&["--cast", "hello"]))
    );
}

#[test]
fn double_dash_ends_flags() {
    let spec = AppSpec {
        positional: Positional::File("the text file to open"),
        ..AppSpec::default()
    };
    assert_eq!(
        seam(&spec, &args(&["--", "--weird-name.txt"])),
        Seam::Launch(args(&["--weird-name.txt"]))
    );
    // A bare `--` on its own is not a flag either — for any spec.
    assert_eq!(seam(&spec, &args(&["--"])), Seam::Launch(Vec::new()));
    assert_eq!(
        seam(&AppSpec::default(), &args(&["--"])),
        Seam::Launch(Vec::new())
    );
}

// --- CLI verbs: the argv door ---

fn verb_spec() -> AppSpec {
    AppSpec {
        name: "Probe",
        verbs: &[
            CliVerb {
                name: "generate",
                help: "print one fresh board and exit",
                run: |rest| Ok(format!("generated {}", rest.len())),
            },
            CliVerb {
                name: "fail",
                help: "refuse, so the error path is honest",
                run: |_| Err("on purpose".to_owned()),
            },
        ],
        positional: Positional::File("the file to open"),
        ..AppSpec::default()
    }
}

#[test]
fn a_declared_verb_is_the_verb_seam_and_takes_the_rest() {
    let spec = verb_spec();
    assert_eq!(
        seam(&spec, &args(&["generate", "--hard", "9"])),
        Seam::Verb(0, args(&["--hard", "9"]))
    );
    assert_eq!(seam(&spec, &args(&["fail"])), Seam::Verb(1, Vec::new()));
}

#[test]
fn a_verb_wins_over_the_positional_and_double_dash_still_opens_the_file() {
    let spec = verb_spec();
    // Bare, the word is the verb…
    assert_eq!(seam(&spec, &args(&["generate"])), Seam::Verb(0, Vec::new()));
    // …and `--` keeps a file really named like one openable.
    assert_eq!(
        seam(&spec, &args(&["--", "generate"])),
        Seam::Launch(args(&["generate"]))
    );
}

#[test]
fn a_bare_word_that_is_no_verb_is_still_judged_by_the_positional_rule() {
    // With a positional declared, an unknown word is that positional.
    let spec = verb_spec();
    assert_eq!(
        seam(&spec, &args(&["notes.txt"])),
        Seam::Launch(args(&["notes.txt"]))
    );
    // Without one, it is refused exactly as before verbs existed.
    let bare = AppSpec {
        verbs: verb_spec().verbs,
        ..AppSpec::default()
    };
    assert_eq!(
        seam(&bare, &args(&["notes.txt"])),
        Seam::UnexpectedArgument("notes.txt".to_owned())
    );
}

#[test]
fn a_verb_runs_from_its_seam_index() {
    let spec = verb_spec();
    let Seam::Verb(index, rest) = seam(&spec, &args(&["generate", "9"])) else {
        panic!("expected the verb seam");
    };
    assert_eq!((spec.verbs[index].run)(&rest), Ok("generated 1".to_owned()));
    let Seam::Verb(index, rest) = seam(&spec, &args(&["fail"])) else {
        panic!("expected the verb seam");
    };
    assert_eq!((spec.verbs[index].run)(&rest), Err("on purpose".to_owned()));
}

#[test]
fn help_lists_every_declared_verb_beside_its_line() {
    let text = help(&verb_spec(), "probe");
    assert!(text.contains("Usage: probe [verb] [FILE]\n"), "{text}");
    assert!(
        text.contains(
            "Verbs (act and exit; no window opens):\n  generate   print one fresh board and exit\n  fail       refuse, so the error path is honest\n"
        ),
        "{text}"
    );
    // An app that declares none keeps its help exactly as it was.
    let bare = help(&AppSpec::default(), "rasat");
    assert!(!bare.contains("Verbs"), "{bare}");
    assert!(AppSpec::default().verbs.is_empty());
}

// --- the renderer hatch ---

#[test]
fn the_default_renderer_is_glow_and_an_app_states_the_other_one() {
    assert_eq!(AppSpec::default().renderer, Renderer::Glow);
    assert_eq!(probe_spec().renderer, Renderer::Glow);
    let three_d = AppSpec {
        renderer: Renderer::Wgpu,
        ..probe_spec()
    };
    assert_eq!(three_d.renderer, Renderer::Wgpu);
}

// --- --help and --version ---

fn probe_spec() -> AppSpec {
    AppSpec {
        name: "Probe",
        about: "a test app that opens nothing",
        version: "1.2.3",
        flags: &[
            ("--keymap", "open the ? overlay at launch"),
            ("--check", "verify the docs root and exit"),
        ],
        positional: Positional::Path("the image or folder to view"),
        schema: Some(schema),
        ..AppSpec::default()
    }
}

#[test]
fn help_and_version_are_seams_that_win_over_whatever_follows() {
    let spec = probe_spec();
    assert_eq!(seam(&spec, &args(&["--help", "x.png"])), Seam::Help);
    assert_eq!(
        seam(&spec, &args(&["--version", "--keymap"])),
        Seam::Version
    );
    // Neither needs declaring: the runner answers them for every app.
    assert_eq!(seam(&AppSpec::default(), &args(&["--help"])), Seam::Help);
    assert_eq!(
        seam(&AppSpec::default(), &args(&["--version"])),
        Seam::Version
    );
}

#[test]
fn version_prints_name_and_crate_version() {
    assert_eq!(version(&probe_spec()), "Probe 1.2.3\n");
    let undeclared = AppSpec {
        name: "Bare",
        ..AppSpec::default()
    };
    assert_eq!(version(&undeclared), "Bare (version not declared)\n");
}

#[test]
fn help_is_rendered_from_the_spec() {
    let text = help(&probe_spec(), "probe");
    assert!(
        text.starts_with("Probe 1.2.3 — a test app that opens nothing\n"),
        "{text}"
    );
    assert!(text.contains("Usage: probe [--flag] [PATH]\n"), "{text}");
    // The positional and its doc.
    assert!(
        text.contains("Arguments:\n  PATH   the image or folder to view\n"),
        "{text}"
    );
    // Every declared flag with its line, padded to line up.
    assert!(text.contains("Flags:\n  --keymap   open the ? overlay at launch\n  --check    verify the docs root and exit\n"), "{text}");
    // The runner's own seams and the harness variables.
    for seam_name in ["--dump-schema", "--help", "--version", "--"] {
        assert!(
            text.contains(&format!("  {seam_name}")),
            "missing {seam_name}: {text}"
        );
    }
    for var in [
        "RASAT_FIXTURE=<name>",
        "RASAT_HOST=compact",
        "RASAT_SIZE=WxH",
        "RASAT_POS=x,y",
        "RASAT_ZOOM=<f32>",
        "RASAT_SHOT=<png>",
        "RASAT_SHOT_AT=<f32>",
        "RASAT_RECORD=<dir>",
        "RASAT_RECORD_FROM/TO/FPS",
    ] {
        assert!(text.contains(var), "missing {var}: {text}");
    }
    // One line on the prefs schema.
    assert!(
        text.ends_with(
            "Preferences: 1 setting (Editing); --dump-schema prints the schema as TOML.\n"
        ),
        "{text}"
    );
}

#[test]
fn help_for_a_bare_app_has_no_arguments_flags_or_preferences() {
    let text = help(&AppSpec::default(), "rasat");
    assert!(
        text.starts_with("Rasat (version not declared)\n\nUsage: rasat\n"),
        "{text}"
    );
    assert!(!text.contains("Arguments:"), "{text}");
    assert!(!text.contains("Flags:"), "{text}");
    assert!(!text.contains("Preferences:"), "{text}");
    assert!(text.contains("Runner seams"), "{text}");
    assert_eq!(prefs_summary(&AppSpec::default()), None);
}

#[test]
fn positional_kinds_name_their_placeholder() {
    assert_eq!(Positional::None.placeholder(), None);
    assert_eq!(Positional::None.help(), None);
    assert_eq!(Positional::File("f").placeholder(), Some("FILE"));
    assert_eq!(Positional::Dir("d").placeholder(), Some("DIR"));
    assert_eq!(Positional::Path("p").placeholder(), Some("PATH"));
    let other = Positional::Other {
        name: "MP4",
        help: "the video to play",
    };
    assert_eq!(other.placeholder(), Some("MP4"));
    assert_eq!(other.help(), Some("the video to play"));
}

// --- The viewport, as the four mains built it ---

#[cfg(feature = "egui")]
#[test]
fn viewport_carries_the_spec() {
    let spec = AppSpec {
        name: "Text",
        app_id: "io.gitlab.furkanhaney.RasatText",
        size: [960.0, 720.0],
        min_size: [480.0, 360.0],
        ..AppSpec::default()
    };
    let viewport = viewport(&spec, &Harness::default());
    assert_eq!(viewport.title.as_deref(), Some("Text"));
    assert_eq!(
        viewport.app_id.as_deref(),
        Some("io.gitlab.furkanhaney.RasatText")
    );
    assert_eq!(viewport.inner_size, Some(egui::vec2(960.0, 720.0)));
    assert_eq!(viewport.min_inner_size, Some(egui::vec2(480.0, 360.0)));
    assert_eq!(
        viewport.decorations,
        Some(false),
        "every app wears the kit's bar, so no window wears a system frame"
    );
    assert_eq!(viewport.maximized, Some(false));
    assert_eq!(viewport.position, None);
    assert!(viewport.icon.is_none());
}

#[cfg(feature = "egui")]
#[test]
fn no_app_gets_the_window_managers_frame() {
    // It used to be `decor: Decor::System` by default, and half the roof never
    // said otherwise — so half the windows wore GNOME's slab. There is no opt-in
    // any more: the runner draws the family's bar, so the frame is always off.
    let spec = AppSpec::default();
    assert_eq!(
        viewport(&spec, &Harness::default()).decorations,
        Some(false)
    );
}

#[cfg(feature = "egui")]
#[test]
fn harness_size_wins_over_the_spec_and_cancels_maximized() {
    let spec = AppSpec {
        size: [1600.0, 720.0],
        maximized: true,
        ..AppSpec::default()
    };
    let plain = viewport(&spec, &Harness::default());
    assert_eq!(plain.maximized, Some(true));
    assert_eq!(plain.inner_size, Some(egui::vec2(1600.0, 720.0)));

    let sized = viewport(&spec, &env(&[("RASAT_SIZE", "1280x720")]));
    assert_eq!(
        sized.maximized,
        Some(false),
        "Melody's rule: a fixed size is not maximized"
    );
    assert_eq!(sized.inner_size, Some(egui::vec2(1280.0, 720.0)));
}

#[cfg(feature = "egui")]
#[test]
fn harness_pos_reaches_the_viewport() {
    let spec = AppSpec::default();
    let viewport = viewport(&spec, &env(&[("RASAT_POS", "1920,40")]));
    assert_eq!(viewport.position, Some(egui::pos2(1920.0, 40.0)));
}

#[cfg(feature = "egui")]
#[test]
fn an_icon_that_does_not_decode_is_ignored() {
    let spec = AppSpec {
        icon: Some(b"not a png"),
        ..AppSpec::default()
    };
    assert!(viewport(&spec, &Harness::default()).icon.is_none());
}

// --- capture: settle, shoot, write, close ---

/// Run one egui frame with `events`, returning what `capture` said and the
/// viewport commands the frame queued.
#[cfg(feature = "egui")]
fn frame(
    ctx: &egui::Context,
    harness: &mut Harness,
    events: Vec<egui::Event>,
) -> (bool, Vec<egui::ViewportCommand>) {
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let mut wrote = false;
    let output = ctx.run(input, |ctx| {
        wrote = harness.capture(ctx);
    });
    (
        wrote,
        output
            .viewport_output
            .into_values()
            .flat_map(|v| v.commands)
            .collect(),
    )
}

#[cfg(feature = "egui")]
#[test]
fn capture_without_a_shot_is_inert() {
    let ctx = egui::Context::default();
    let mut harness = Harness::default();
    let (wrote, commands) = frame(&ctx, &mut harness, Vec::new());
    assert!(!wrote);
    assert!(commands.is_empty());
    assert_eq!(
        harness.frames(),
        0,
        "an inert capture does not even count frames"
    );
}

#[cfg(feature = "egui")]
#[test]
fn capture_settles_twelve_frames_then_shoots_then_writes() {
    let dir = std::env::temp_dir().join(format!("rasat-app-capture-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("shot.png");
    let ctx = egui::Context::default();
    let mut harness = env(&[("RASAT_SHOT", path.to_str().expect("utf-8 temp path"))]);

    for expected in 1..SETTLE_FRAMES {
        let (wrote, commands) = frame(&ctx, &mut harness, Vec::new());
        assert!(!wrote);
        assert_eq!(harness.frames(), expected);
        assert!(
            !commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::Screenshot(_))),
            "frame {expected} is still settling"
        );
    }
    let (wrote, commands) = frame(&ctx, &mut harness, Vec::new());
    assert!(!wrote);
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, egui::ViewportCommand::Screenshot(_))),
        "frame {SETTLE_FRAMES} asks for the framebuffer"
    );

    let image = std::sync::Arc::new(egui::ColorImage::filled(
        [3, 2],
        egui::Color32::from_rgb(10, 20, 30),
    ));
    let event = egui::Event::Screenshot {
        viewport_id: egui::ViewportId::ROOT,
        user_data: egui::UserData::default(),
        image,
    };
    let (wrote, commands) = frame(&ctx, &mut harness, vec![event]);
    assert!(
        wrote,
        "the frame the framebuffer arrives is the one that writes"
    );
    assert!(commands
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::Close)));
    let png = image::open(&path).expect("a readable PNG").to_rgba8();
    assert_eq!(png.dimensions(), (3, 2));
    assert_eq!(png.get_pixel(0, 0).0, [10, 20, 30, 255]);
    let _ = std::fs::remove_dir_all(&dir);
}

// --- the settled seam: a picture of a page that is ready, or a bounded wait ---

#[test]
fn a_settled_app_shoots_on_the_settle_frame_and_not_before() {
    assert!(!shot_is_due(SETTLE_FRAMES - 1, true, Duration::ZERO));
    assert!(shot_is_due(SETTLE_FRAMES, true, Duration::ZERO));
}

#[test]
fn an_unsettled_app_waits_however_many_frames_pass() {
    // Under Xvfb this is the whole point: frames are free, so a frame count says nothing
    // about whether an `nmcli` call has come back.
    for frames in [SETTLE_FRAMES, SETTLE_FRAMES * 100] {
        assert!(
            !shot_is_due(frames, false, SETTLE_BOUND - Duration::from_millis(1)),
            "{frames} frames of 'Reading…' is still 'Reading…'"
        );
    }
}

#[test]
fn an_app_that_never_settles_is_photographed_anyway_at_the_bound() {
    assert!(shot_is_due(0, false, SETTLE_BOUND));
    assert!(shot_is_due(
        SETTLE_FRAMES,
        false,
        SETTLE_BOUND + Duration::from_secs(1)
    ));
}

/// `capture` is `capture_when(.., true)`, and the existing callers must not be able to
/// tell: the same twelve frames, the same request on the twelfth.
#[cfg(feature = "egui")]
#[test]
fn capture_when_settled_holds_the_shutter_until_the_app_says_so() {
    let dir = std::env::temp_dir().join(format!("rasat-app-settled-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("shot.png");
    let ctx = egui::Context::default();
    let mut harness = env(&[("RASAT_SHOT", path.to_str().expect("utf-8 temp path"))]);

    let asked = |harness: &mut Harness, settled: bool| {
        let mut wrote = false;
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            wrote = harness.capture_when(ctx, settled);
        });
        assert!(!wrote);
        output
            .viewport_output
            .into_values()
            .flat_map(|v| v.commands)
            .any(|c| matches!(c, egui::ViewportCommand::Screenshot(_)))
    };

    for _ in 0..SETTLE_FRAMES * 2 {
        assert!(
            !asked(&mut harness, false),
            "an unready page is never photographed on frame count alone"
        );
    }
    assert!(
        harness.frames() > SETTLE_FRAMES,
        "the settle frames are long past: {}",
        harness.frames()
    );
    assert!(
        asked(&mut harness, true),
        "the frame the app reports ready is the frame the shutter opens"
    );
    assert!(
        !asked(&mut harness, true),
        "and the framebuffer is asked for exactly once"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// --- install: the fixed scrollbar every scroll area gets for free ---

#[cfg(feature = "egui")]
#[test]
fn install_sets_a_flush_non_floating_20_point_scrollbar() {
    let ctx = egui::Context::default();
    install(&AppSpec::default(), &ctx);
    let scroll = ctx.style().spacing.scroll;
    assert!(
        !scroll.floating,
        "a Rasat scrollbar is a control, not an overlay"
    );
    assert_eq!(scroll.bar_width, crate::components::scroll::BAR_WIDTH);
    assert_eq!(scroll.bar_inner_margin, 0.0);
    assert_eq!(
        scroll.bar_outer_margin, 0.0,
        "the rail must meet the window edge"
    );
    assert_eq!(
        scroll.allocated_width(),
        crate::components::scroll::BAR_WIDTH
    );
}

/// Theme changes replace visuals, not the geometry and interaction contract.
#[cfg(feature = "egui")]
#[test]
fn a_theme_change_does_not_take_the_fixed_scrollbar_back() {
    let ctx = egui::Context::default();
    install(&AppSpec::default(), &ctx);
    for theme in crate::design::theme::Theme::ALL {
        theme.apply(&ctx);
        let scroll = ctx.style().spacing.scroll;
        assert!(!scroll.floating, "{theme:?} restored a floating scrollbar");
        assert_eq!(scroll.bar_width, crate::components::scroll::BAR_WIDTH);
        assert_eq!(scroll.bar_inner_margin, 0.0);
        assert_eq!(scroll.bar_outer_margin, 0.0);
    }
}

#[cfg(feature = "egui")]
#[test]
fn record_waits_until_the_end_is_known() {
    let ctx = egui::Context::default();
    let mut harness = env(&[("RASAT_RECORD", "/nonexistent/never-created")]);
    let mut seeks = Vec::new();
    for _ in 0..3 {
        let mut done = true;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            done = harness.record(ctx, |t| seeks.push(t));
        });
        assert!(!done);
    }
    assert!(seeks.is_empty(), "no end, no frames issued");
    assert_eq!(harness.frames(), 0, "and no frames counted");
}

#[cfg(feature = "egui")]
#[test]
fn record_issues_one_seek_per_frame_after_settling() {
    let dir = std::env::temp_dir().join(format!("rasat-app-record-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let harness = env(&[
        ("RASAT_RECORD", dir.to_str().expect("utf-8 temp path")),
        ("RASAT_RECORD_FROM", "1"),
        ("RASAT_RECORD_TO", "1.1"),
        ("RASAT_RECORD_FPS", "20"),
    ]);
    assert_eq!(
        harness.record.as_ref().and_then(Recording::total_frames),
        Some(2)
    );
    let mut harness = env(&[
        ("RASAT_RECORD", dir.to_str().expect("utf-8 temp path")),
        ("RASAT_RECORD_FROM", "1"),
        ("RASAT_RECORD_TO", "1.5"),
        ("RASAT_RECORD_FPS", "4"),
    ]);
    assert_eq!(
        harness.record.as_ref().and_then(Recording::total_frames),
        Some(2)
    );
    let mut seeks = Vec::new();
    let mut done = false;
    let mut screenshot = None;
    for _ in 0..SETTLE_FRAMES {
        let events = screenshot.take().into_iter().collect();
        let output = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                done = harness.record(ctx, |t| seeks.push(t));
            },
        );
        let asked = output
            .viewport_output
            .values()
            .flat_map(|v| v.commands.iter())
            .any(|c| matches!(c, egui::ViewportCommand::Screenshot(_)));
        if asked {
            screenshot = Some(egui::Event::Screenshot {
                viewport_id: egui::ViewportId::ROOT,
                user_data: egui::UserData::default(),
                image: std::sync::Arc::new(egui::ColorImage::filled([2, 2], egui::Color32::WHITE)),
            });
        }
        if done {
            break;
        }
    }
    assert!(done, "two frames at 4 fps finish well inside the loop");
    assert_eq!(seeks, vec![1.0, 1.25]);
    assert_eq!(harness.record.as_ref().map(Recording::written), Some(2));
    assert!(dir.join("f00000.png").is_file());
    assert!(dir.join("f00001.png").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The runner's menus: what every app gets, and how an app's own rows fold in.
mod family_menus {
    use super::*;
    use crate::components::menu::{Item, Menu};

    fn labels<'a>(menus: &'a [Menu<'a>]) -> Vec<&'a str> {
        menus.iter().map(|menu| menu.label).collect()
    }

    fn ids<'a>(menu: &'a Menu<'a>) -> Vec<&'a str> {
        menu.items
            .iter()
            .map(|item| match item {
                Item::Action { id, .. } | Item::Toggle { id, .. } => *id,
                _ => "|",
            })
            .collect()
    }

    #[test]
    fn an_app_that_says_nothing_still_gets_file_view_help() {
        let menus = merge_menus(kit_menus(), Vec::new());
        assert_eq!(labels(&menus), ["File", "View", "Help"]);
        assert_eq!(ids(&menus[0]), ["kit.quit"]);
        assert_eq!(
            ids(&menus[1]),
            ["kit.zoom.in", "kit.zoom.out", "kit.zoom.reset"]
        );
        assert_eq!(ids(&menus[2]), ["kit.about"]);
    }

    #[test]
    fn an_apps_rows_sit_above_the_kits_in_the_menu_they_name() {
        let app = vec![Menu::new(
            "File",
            vec![
                Item::keyed("open", "Open…", "Ctrl+O"),
                Item::action("save", "Save"),
            ],
        )];
        let menus = merge_menus(kit_menus(), app);
        assert_eq!(labels(&menus), ["File", "View", "Help"]);
        assert_eq!(
            ids(&menus[0]),
            ["open", "save", "|", "kit.quit"],
            "the app's rows, a rule, then the rows every app has"
        );
    }

    #[test]
    fn a_menu_the_kit_has_no_name_for_lands_before_help() {
        let app = vec![
            Menu::new("Song", vec![Item::action("shuffle", "Shuffle")]),
            Menu::new("View", vec![Item::toggle("ribbon", "Ribbon", true)]),
        ];
        let menus = merge_menus(kit_menus(), app);
        assert_eq!(
            labels(&menus),
            ["File", "View", "Song", "Help"],
            "Help is last, always"
        );
        assert_eq!(ids(&menus[1])[0], "ribbon");
        assert_eq!(ids(&menus[2]), ["shuffle"]);
    }

    #[test]
    fn the_kits_ids_are_namespaced_so_an_app_can_never_shadow_them() {
        for menu in kit_menus() {
            for item in &menu.items {
                let id = match item {
                    Item::Action { id, .. } | Item::Toggle { id, .. } => *id,
                    _ => continue,
                };
                assert!(id.starts_with("kit."), "{id} is not the kit's to own");
            }
        }
    }
}

/// The one surface that is not a window keeps its own frame-less shape.
#[cfg(feature = "egui")]
#[test]
fn a_surface_that_is_not_a_window_says_so_and_the_default_is_a_window() {
    struct Hud;
    impl eframe::App for Hud {
        fn update(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {}
    }
    impl KitApp for Hud {
        fn windowed(&self) -> bool {
            false
        }
    }
    struct Window;
    impl eframe::App for Window {
        fn update(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {}
    }
    impl KitApp for Window {}

    assert!(!Hud.windowed(), "the Launcher is a summoned surface");
    assert!(
        Window.windowed(),
        "everything else wears the bar by saying nothing"
    );
    assert!(Window.menus().is_empty());
    assert!(!Window.dirty());
}

/// The bar is the runner's, but a page whose host already draws chrome would
/// wear two. The rule is the same one `host::compact` states, applied once.
#[cfg(feature = "egui")]
#[test]
fn a_narrow_page_on_a_host_with_chrome_wears_no_bar() {
    assert!(wears_the_bar(true, false), "a window on the desk wears it");
    assert!(
        !wears_the_bar(true, true),
        "a narrow page under a browser bar or a phone's system bar drops it"
    );
    assert!(!wears_the_bar(false, false), "a HUD is not a window");
    assert!(!wears_the_bar(false, true));
}

/// K04's whole trick, restated: `wears_the_bar` stayed exactly as it was, and the specimen
/// even called it — `let _ = wears_the_bar(...)` — before deleting everything the answer
/// was supposed to gate. Every test above this line that only ever calls `wears_the_bar`
/// itself is blind to that: the predicate still resolves the same way, the wiring behind
/// it is gone. These tests never read the predicate's answer. They drive
/// `<Shelled as eframe::App>::update` through a real `egui::Context` and an
/// `eframe::Frame::_new_kittest()`, exactly as `eframe::run_native` would each frame, and
/// read the result back off what was actually painted, actually dispatched to the wrapped
/// app, and actually sent as a viewport command.
#[cfg(feature = "egui")]
mod the_forced_chrome_is_really_produced {
    use super::*;
    use eframe::App as _;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    const PROBE_CLEAR: [f32; 4] = [0.1, 0.2, 0.3, 1.0];

    /// A `KitApp` stand-in that answers only what a test configures, and records what the
    /// runner actually DID to it through cells a test keeps after the `Box<dyn KitApp>` is
    /// handed away. A specimen that quietly stops calling `on_tab`, or stops calling
    /// `update` at all, leaves these counters exactly where the test started them — the
    /// thing the old, predicate-only witness could never see.
    struct Probe {
        windowed: bool,
        tabs: Vec<(&'static str, &'static str)>,
        updates: Rc<Cell<u32>>,
        tab_hits: Rc<RefCell<Vec<String>>>,
    }

    impl eframe::App for Probe {
        fn update(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
            self.updates.set(self.updates.get() + 1);
        }

        fn auto_save_interval(&self) -> std::time::Duration {
            std::time::Duration::from_secs(7)
        }

        fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
            PROBE_CLEAR
        }

        fn persist_egui_memory(&self) -> bool {
            false
        }

        fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
            raw_input.time = Some(42.0);
        }
    }

    impl KitApp for Probe {
        fn windowed(&self) -> bool {
            self.windowed
        }

        fn tabs(&self) -> Vec<crate::components::menu::Tab<'_>> {
            self.tabs
                .iter()
                .map(|(id, label)| crate::components::menu::Tab::new(id, label, false))
                .collect()
        }

        fn on_tab(&mut self, id: &str) {
            self.tab_hits.borrow_mut().push(id.to_owned());
        }
    }

    /// A spec whose three answers (name, version, app id) are each distinct literals, so a
    /// test can tell which one the bar painted rather than guessing from a coincidence.
    fn spec() -> AppSpec {
        AppSpec {
            name: "Probe",
            about: "a stand-in app, not a real one",
            version: "9.9.9",
            app_id: "io.test.probe",
            ..Default::default()
        }
    }

    fn raw_input(events: Vec<egui::Event>, time: f64) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 800.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        }
    }

    /// One real frame of `Shelled::update`, at a steadily advancing clock — the same reason
    /// `panel.rs`'s modal test keeps its own clock rather than leaving `time` unset: a
    /// menu's or a sheet's fade (`style().animation_time`) needs real elapsed time to
    /// finish, and a settle run of frames all stamped `None` never advances it.
    fn drive(
        ctx: &egui::Context,
        shelled: &mut Shelled,
        clock: &Cell<f64>,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let next = clock.get() + 1.0 / 60.0;
        clock.set(next);
        let mut frame = eframe::Frame::_new_kittest();
        ctx.run(raw_input(events, next), |ctx| {
            shelled.update(ctx, &mut frame);
        })
    }

    /// `frames` idle passes with no input — letting layout, and any open popup's fade,
    /// settle before the next assertion or click.
    fn settle(
        ctx: &egui::Context,
        shelled: &mut Shelled,
        clock: &Cell<f64>,
        frames: u32,
    ) -> egui::FullOutput {
        let mut output = None;
        for _ in 0..frames {
            output = Some(drive(ctx, shelled, clock, Vec::new()));
        }
        output.expect("settle always runs at least one frame")
    }

    /// A press then a release at `pos`, as two real pointer events across two frames — a
    /// widget's `clicked()` only answers `true` on the release frame, exactly the shape
    /// `panel.rs`'s `a_modal_blocks_the_control_behind_it_and_reports_the_scrim_click` uses.
    fn click(
        ctx: &egui::Context,
        shelled: &mut Shelled,
        clock: &Cell<f64>,
        pos: egui::Pos2,
    ) -> egui::FullOutput {
        let button = |pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        drive(
            ctx,
            shelled,
            clock,
            vec![egui::Event::PointerMoved(pos), button(true)],
        );
        drive(ctx, shelled, clock, vec![button(false)])
    }

    /// The bounding rect of one exact run of painted text, read off the tessellation-ready
    /// shapes `ctx.run` hands back — the same idiom `controls_tests.rs` uses to prove a
    /// string is really on screen rather than merely computed. A specimen that stops
    /// drawing the bar leaves every one of these `None`.
    fn painted_text(output: &egui::FullOutput, text: &str) -> Option<egui::Rect> {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(t) if t.galley.job.text == text => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
    }

    /// Whether this frame's output sent a real `ViewportCommand::Close` — the same
    /// `viewport_output` walk the `record` tests above use for `Screenshot`.
    fn closed_the_viewport(output: &egui::FullOutput) -> bool {
        output
            .viewport_output
            .values()
            .flat_map(|v| v.commands.iter())
            .any(|c| matches!(c, egui::ViewportCommand::Close))
    }

    /// A windowed `Probe` with the given tabs. Its `updates`/`tab_hits` cells are already
    /// shared (`Rc`s inside the struct); a caller clones them out before boxing the probe
    /// away, rather than this returning a tuple of them alongside it.
    fn windowed_probe(tabs: Vec<(&'static str, &'static str)>) -> Probe {
        Probe {
            windowed: true,
            tabs,
            updates: Rc::new(Cell::new(0)),
            tab_hits: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// The bar is not a decision, it is paint: a windowed app on a host with no chrome of
    /// its own must show the mark lane and File/View/Help chips, and the wrapped app must
    /// still run underneath. The fleet switch alone decides whether the name joins it.
    #[test]
    fn a_windowed_app_really_gets_the_forced_bar_painted() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let probe = windowed_probe(Vec::new());
        let updates = Rc::clone(&probe.updates);
        let mut shelled = Shelled::new(&spec(), Box::new(probe), None);
        let clock = Cell::new(0.0);

        let output = settle(&ctx, &mut shelled, &clock, 3);

        assert_eq!(
            painted_text(&output, "Probe"),
            None,
            "app names are hidden by the fleet default"
        );
        assert!(
            painted_text(&output, "File").is_some(),
            "File must be painted"
        );
        assert!(
            painted_text(&output, "View").is_some(),
            "View must be painted"
        );
        assert!(
            painted_text(&output, "Help").is_some(),
            "Help must be painted"
        );
        assert!(
            updates.get() >= 3,
            "the wrapped app must still draw every frame under the bar, got {}",
            updates.get()
        );

        shelled
            .fleet
            .set_bool(crate::components::chrome::SHOW_APP_NAME_KEY, true);
        let output = settle(&ctx, &mut shelled, &clock, 1);
        assert!(
            painted_text(&output, "Probe").is_some(),
            "the fleet switch must restore the app name"
        );
    }

    /// A custom native host does not call `run`, but it must not have to reach into the
    /// private shell implementation or reproduce any chrome to get the same forced bar.
    #[test]
    fn the_public_shell_seam_gives_custom_hosts_the_forced_bar() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let probe = windowed_probe(Vec::new());
        let updates = Rc::clone(&probe.updates);
        let mut app = shell(&spec(), Box::new(probe), None);
        let mut frame = eframe::Frame::_new_kittest();
        let output = ctx.run(raw_input(Vec::new(), 1.0 / 60.0), |ctx| {
            app.update(ctx, &mut frame);
        });

        assert_eq!(
            painted_text(&output, "Probe"),
            None,
            "the public seam follows the hidden-name fleet default"
        );
        assert!(
            painted_text(&output, "File").is_some(),
            "the public seam must paint the kit menus"
        );
        assert_eq!(updates.get(), 1, "the wrapped app must still draw");
    }

    #[test]
    fn escape_dismisses_the_nonmodal_mark_panel_without_closing_the_app() {
        struct Dropdown;
        impl eframe::App for Dropdown {
            fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = ui.button("Page");
                });
            }
        }
        impl KitApp for Dropdown {
            fn mark_panel(&self) -> Option<(f32, String)> {
                Some((240., "Options".into()))
            }
            fn mark_panel_ui(&mut self, ui: &mut egui::Ui) -> bool {
                ui.button("Option").clicked()
            }
        }
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut shell = Shelled::new(&spec(), Box::new(Dropdown), None);
        let clock = Cell::new(0.);
        shell.mark_open = true;
        settle(&ctx, &mut shell, &clock, 3);
        assert!(shell.mark_open);
        let output = drive(
            &ctx,
            &mut shell,
            &clock,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!shell.mark_open);
        assert!(!closed_the_viewport(&output));
    }

    #[test]
    fn f10_in_the_real_shell_reaches_quit_once_and_escape_dismisses() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut shelled = Shelled::new(&spec(), Box::new(windowed_probe(Vec::new())), None);
        let clock = Cell::new(0.0);
        let key = |key| {
            [true, false]
                .into_iter()
                .map(|pressed| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .collect()
        };
        settle(&ctx, &mut shelled, &clock, 3);
        let opened = drive(&ctx, &mut shelled, &clock, key(egui::Key::F10));
        assert!(!closed_the_viewport(&opened));
        assert!(egui::Popup::is_any_open(&ctx));
        drive(&ctx, &mut shelled, &clock, key(egui::Key::Escape));
        assert!(!egui::Popup::is_any_open(&ctx));
        drive(&ctx, &mut shelled, &clock, key(egui::Key::F10));
        assert!(closed_the_viewport(&drive(
            &ctx,
            &mut shelled,
            &clock,
            key(egui::Key::Enter)
        )));
        assert!(!closed_the_viewport(&drive(
            &ctx,
            &mut shelled,
            &clock,
            Vec::new()
        )));
    }

    #[test]
    fn the_shell_forwards_every_eframe_lifecycle_and_render_policy() {
        let ctx = egui::Context::default();
        let probe = windowed_probe(Vec::new());
        let mut app = shell(&spec(), Box::new(probe), None);
        let visuals = egui::Visuals::dark();

        assert_eq!(app.auto_save_interval(), std::time::Duration::from_secs(7));
        assert_eq!(app.clear_color(&visuals), PROBE_CLEAR);
        assert!(!app.persist_egui_memory());

        let mut input = egui::RawInput::default();
        app.raw_input_hook(&ctx, &mut input);
        assert_eq!(input.time, Some(42.0));
    }

    /// The other half of the same boundary: a surface that says `windowed() == false` must
    /// paint NONE of the bar, while the app it wraps keeps running. This half cannot be
    /// satisfied by a specimen that always draws the bar regardless of `windowed` — unlike
    /// the rest of this module it does NOT convict K04 (K04 already drops the bar for every
    /// app, HUD included); it guards the opposite defect, a bar that never learns to switch
    /// off. `host::compact`'s half of the same boundary is `cfg!(any(wasm32, android))` —
    /// always `false` on this native test target — so it stays at the pure-predicate
    /// witness above (`a_narrow_page_on_a_host_with_chrome_wears_no_bar`); there is no way
    /// to drive it end-to-end from a native `cargo test`.
    #[test]
    fn a_hud_paints_no_bar_but_still_runs() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let updates = Rc::new(Cell::new(0));
        let probe = Probe {
            windowed: false,
            tabs: Vec::new(),
            updates: Rc::clone(&updates),
            tab_hits: Rc::new(RefCell::new(Vec::new())),
        };
        let mut shelled = Shelled::new(&spec(), Box::new(probe), None);
        let clock = Cell::new(0.0);

        let output = settle(&ctx, &mut shelled, &clock, 3);

        assert!(
            painted_text(&output, "Probe").is_none(),
            "a HUD must paint no wordmark"
        );
        assert!(
            painted_text(&output, "File").is_none(),
            "a HUD must paint no File chip"
        );
        assert!(
            painted_text(&output, "Help").is_none(),
            "a HUD must paint no Help chip"
        );
        assert!(
            updates.get() >= 3,
            "the HUD's own draw must still run every frame, got {}",
            updates.get()
        );
    }

    /// Ctrl+Q is the runner's, not the app's: consumed before the app ever sees the key,
    /// answered with a real `ViewportCommand::Close`. K04 deletes the branch this lives in
    /// entirely, so the key event falls through unconsumed to `self.inner.update` and no
    /// close command is ever sent.
    #[test]
    fn ctrl_q_is_consumed_and_sends_close() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let probe = windowed_probe(Vec::new());
        let mut shelled = Shelled::new(&spec(), Box::new(probe), None);
        let clock = Cell::new(0.0);
        settle(&ctx, &mut shelled, &clock, 2);

        let quit = egui::Event::Key {
            key: egui::Key::Q,
            physical_key: Some(egui::Key::Q),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        let output = drive(&ctx, &mut shelled, &clock, vec![quit]);

        assert!(
            closed_the_viewport(&output),
            "Ctrl+Q must send ViewportCommand::Close"
        );
    }

    /// The About sheet is reached only by clicking Help, then the "About" row it drops —
    /// driven here as two real clicks, not a shortcut past the UI — and once open it must
    /// show the SPEC's real version and app id, not a placeholder. K04 removes the whole
    /// `response.menu` match (`about_open` is never set) and removes Help itself (there is
    /// no bar to click at all), so this fails two ways over under the specimen.
    #[test]
    fn the_about_row_opens_the_sheet_with_the_real_version_and_id() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let probe = windowed_probe(Vec::new());
        let mut shelled = Shelled::new(&spec(), Box::new(probe), None);
        let clock = Cell::new(0.0);

        let output = settle(&ctx, &mut shelled, &clock, 3);
        let help_pos = painted_text(&output, "Help")
            .expect("the Help chip must be painted before it can be clicked")
            .center();

        click(&ctx, &mut shelled, &clock, help_pos);
        let opened = settle(&ctx, &mut shelled, &clock, 10);
        let about_pos = painted_text(&opened, "About")
            .expect("the About row must drop out of an opened Help menu")
            .center();

        click(&ctx, &mut shelled, &clock, about_pos);
        // A brand-new `egui::Area` (the sheet) needs one more pass before it reports its
        // own size and paints its body — the same one-frame lag `a11y::tree_of` notes for
        // the accessibility tree, met here on the paint side instead.
        let output = settle(&ctx, &mut shelled, &clock, 1);

        assert!(
            painted_text(&output, "Version").is_some(),
            "the sheet must label the version row"
        );
        assert!(
            painted_text(&output, "Id").is_some(),
            "the sheet must label the app id row"
        );
        assert!(
            painted_text(&output, "io.test.probe").is_some(),
            "the About sheet must show the SPEC's real app id, not a placeholder"
        );
        assert!(
            painted_text(&output, "a stand-in app, not a real one").is_some(),
            "the About sheet must show the SPEC's real about line"
        );
    }

    /// A tab click must reach `KitApp::on_tab` with the tab's OWN id — the runner's only
    /// job here is the wiring, and K04 deletes the wiring along with the row itself: there
    /// is no bar, so there is no tab drawn to click.
    #[test]
    fn clicking_a_tab_dispatches_its_id_to_on_tab() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let probe = windowed_probe(vec![("tab.one", "One"), ("tab.two", "Two")]);
        let tab_hits = Rc::clone(&probe.tab_hits);
        let mut shelled = Shelled::new(&spec(), Box::new(probe), None);
        let clock = Cell::new(0.0);

        let output = settle(&ctx, &mut shelled, &clock, 3);
        let two_pos = painted_text(&output, "Two")
            .expect("the second tab must be painted")
            .center();

        click(&ctx, &mut shelled, &clock, two_pos);

        assert_eq!(
            tab_hits.borrow().as_slice(),
            ["tab.two"],
            "clicking the Two tab must call on_tab(\"tab.two\") exactly once, got {:?}",
            tab_hits.borrow()
        );
    }
}

// --- the capture that was never called ---

/// A watch armed the way `run` arms it, with its clock already past the bound so a test
/// need not wait ten seconds for it.
#[cfg(feature = "egui")]
fn expired_watch() -> ShotWatch {
    let mut watch = ShotWatch::new(Some(&PathBuf::from("/tmp/never-written.png")))
        .expect("RASAT_SHOT given means an armed watch");
    watch.since = Instant::now().checked_sub(SETTLE_BOUND + Duration::from_secs(1));
    assert!(watch.since.is_some(), "the clock could not be wound back");
    watch
}

/// The silent hour, ended. An app that runs its frames under `RASAT_SHOT` and never
/// reaches a capture call exits cleanly, writes nothing and says nothing — which is how
/// the Launcher's compact branch hid an early `return` past the `harness.capture(ctx)` at
/// the end of its `update` for an hour on 2026-09-16.
#[cfg(feature = "egui")]
#[test]
fn a_run_that_never_reaches_a_capture_call_says_so_once() {
    let mut watch = expired_watch();
    let line = watch
        .complaint(false)
        .expect("past the bound with no capture reached, the watch must complain");
    assert!(
        line.contains("RASAT_SHOT") && line.contains("/tmp/never-written.png"),
        "the line must name the variable and the file nobody got: {line}"
    );
    assert!(
        line.contains("capture"),
        "and the call that was never reached: {line}"
    );
    for frame in 0..5 {
        assert!(
            watch.complaint(false).is_none(),
            "frame {frame} said it again — a complaint per frame is noise, and a sweep of \
             eighteen apps would drown in it"
        );
    }
}

/// Before the bound there is nothing to complain about: an app that has not called
/// capture yet is an app still deciding, which is exactly what `capture_when`'s own
/// settle wait is for.
#[cfg(feature = "egui")]
#[test]
fn the_watch_holds_its_tongue_until_the_settle_bound_has_run_out() {
    let mut watch = ShotWatch::new(Some(&PathBuf::from("/tmp/x.png"))).expect("an armed watch");
    for frame in 0..20 {
        assert!(
            watch.complaint(false).is_none(),
            "frame {frame} complained inside the bound"
        );
    }
}

/// An app that DOES call capture never hears from the watch, however long it takes to get
/// there — and the watch must not start complaining afterwards either.
#[cfg(feature = "egui")]
#[test]
fn an_app_that_reaches_its_capture_call_is_never_complained_about() {
    let mut watch = expired_watch();
    assert!(
        watch.complaint(true).is_none(),
        "the app reached a capture call; there is nothing to say"
    );
    assert!(
        watch.complaint(false).is_none(),
        "and a later frame that happens not to reach one must not reopen it"
    );
}

/// No `RASAT_SHOT`, no watch. An app running normally must not pay a clock, a branch or a
/// line of stderr for a harness seam nobody asked for.
#[cfg(feature = "egui")]
#[test]
fn a_run_with_no_shot_asked_for_is_not_watched_at_all() {
    assert!(
        ShotWatch::new(None).is_none(),
        "there is nothing to be silent about when no screenshot was requested"
    );
}

/// The half that closes the loop: `capture_when` is what disarms the watch, and it must
/// do so on the frame it is REACHED, not on the frame it succeeds. An app told to shoot
/// spends its settle frames inside `capture_when` returning `false`; a watch that only
/// counted a written PNG would complain about every one of them.
#[cfg(feature = "egui")]
#[test]
fn reaching_capture_when_marks_the_run_even_before_a_shot_is_taken() {
    assert!(
        !CAPTURE_REACHED.with(std::cell::Cell::get),
        "a fresh test thread starts unmarked"
    );
    let ctx = egui::Context::default();
    let dir = std::env::temp_dir().join(format!("kit-shotwatch-{}", std::process::id()));
    let png = dir.join("shot.png");
    let mut harness = env(&[("RASAT_SHOT", png.to_str().expect("utf-8 temp path"))]);
    assert!(
        !harness.capture_when(&ctx, false),
        "an unsettled first frame takes no picture"
    );
    assert!(
        CAPTURE_REACHED.with(std::cell::Cell::get),
        "and yet the call was reached, which is the whole question the watch asks"
    );
    let mut watch = expired_watch();
    assert!(
        watch
            .complaint(CAPTURE_REACHED.with(std::cell::Cell::get))
            .is_none(),
        "so the watch stays quiet on an app that is merely still settling"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

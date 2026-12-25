use crate::app::hosted::{App, Context, Guest, Host, Registration, Saved};
use crate::app::runtime::{AppSpec, Harness};
use crate::testing::bench::{Bench, Setup};

/// Fails where its words say to.
struct Inner(String);
impl Inner {
    fn at(&self, place: &str) {
        assert!(self.0 != place, "it had to, in {place}");
    }
}
impl App for Inner {
    fn frame(&mut self, ctx: &Context<'_>) {
        ctx.scroll("page", false, |ui| {
            ui.entry(100.0, &mut self.0, "Words", "");
            ui.row(|_| self.at("frame"));
            ui.label("the end");
        });
    }
    fn dirty(&self) -> bool {
        self.at("dirty");
        !self.0.is_empty()
    }
    fn background(&mut self, _: &Context<'_>) {
        self.at("background");
    }
    fn save(&self, saved: &mut Saved<'_>) {
        self.at("save");
        saved.set("words", self.0.clone());
    }
}

struct Outer {
    guests: Vec<Guest>,
    shown: usize,
}
impl App for Outer {
    fn frame(&mut self, ctx: &Context<'_>) {
        for (at, guest) in self.guests.iter_mut().enumerate() {
            if at == self.shown {
                guest.show(ctx);
            } else {
                guest.background();
            }
        }
    }
    fn guests(&mut self) -> Vec<&mut Guest> {
        self.guests.iter_mut().collect()
    }
}

fn admit(host: &Host<'_>, id: &'static str, args: &[&str]) -> Result<Guest, String> {
    let spec = AppSpec {
        name: id,
        app_id: id,
        ..AppSpec::default()
    };
    let registration = Registration::new(spec, |_, _, args| {
        assert!(args.is_empty(), "it had to, in start");
        Ok(Box::new(Inner(String::new())))
    });
    let args = args.iter().map(Into::into).collect();
    host.admit(registration, Harness::default(), args)
}

fn two() -> Bench<Outer> {
    Setup::new().start(|host| Outer {
        guests: vec![
            admit(host, "One", &[]).unwrap(),
            admit(host, "Two", &[]).unwrap(),
        ],
        shown: 0,
    })
}

fn show(bench: &mut Bench<Outer>, at: usize) {
    bench.app_mut().shown = at;
    bench.settle();
}

#[test]
fn a_guest_that_panics_drawing_leaves_the_others_as_they_were() {
    let mut bench = two();
    bench.fill("Words", "kept");
    show(&mut bench, 1);
    bench.fill("Words", "frame");
    bench.settle();
    assert!(bench.shows("This app stopped") && bench.shows("it had to, in frame"));
    assert!(!bench.has("Words") && !bench.shows("the end"));
    assert!(!bench.app().guests[1].dirty());

    show(&mut bench, 0);
    assert!(bench.has("Words") && bench.shows("the end"));
    assert!(bench.app().guests[0].dirty());
    bench.fill("Words", "more");
    let saved = bench.save();
    assert!(saved.values().any(|words| words == "more"));
    assert!(!saved.values().any(|words| words == "frame"));
    bench.exit();
}

#[test]
fn a_guest_that_panics_out_of_sight_ends_alone_too() {
    for place in ["dirty", "background", "save"] {
        let mut bench = two();
        bench.fill("Words", place);
        if place == "dirty" {
            assert!(!bench.app().guests[0].dirty());
        }
        show(&mut bench, 1);
        bench.fill("Words", "kept");
        assert!(bench.save().values().any(|words| words == "kept"));
        show(&mut bench, 0);
        assert!(bench.shows(&format!("it had to, in {place}")), "{place}");
        bench.exit();
    }
}

#[test]
fn a_guest_that_panics_as_it_starts_is_an_error() {
    let bench = Setup::new().start(|host| {
        let why = admit(host, "One", &["fail"]).err().expect("it failed");
        assert!(why.contains("One") && why.contains("it had to, in start"));
        Outer {
            guests: vec![admit(host, "Two", &[]).unwrap()],
            shown: 0,
        }
    });
    assert!(bench.has("Words"));
}

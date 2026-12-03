//! Passive observations of the native frame sent to egui's backend.
//! This seam reports paint, never application verdicts or supplied fixtures.
use egui::{epaint::Shape, FullOutput, Rect};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Clone, Default)]
pub struct Observation(Arc<Mutex<String>>);
impl Observation {
    /// No I/O unless explicitly armed. It does not turn on ephemeral harness state.
    pub fn install(ctx: &egui::Context) -> Self {
        let observation = Self::default();
        if let Some(path) = std::env::var_os("RASAT_OBSERVATION") {
            ctx.add_plugin(Recorder {
                path: path.into(),
                surface: observation.0.clone(),
                frame: 0,
                pixels_per_point: 1.0,
                screen: Rect::NOTHING,
            });
        }
        observation
    }
    pub fn surface(&self, id: &str) {
        if let Ok(mut current) = self.0.lock() {
            id.clone_into(&mut current);
        }
    }
}
struct Recorder {
    path: PathBuf,
    surface: Arc<Mutex<String>>,
    frame: u64,
    pixels_per_point: f32,
    screen: Rect,
}
fn inspect(shape: &Shape, clip: Rect, texts: &mut Vec<Value>, curves: &mut usize) {
    match shape {
        Shape::Text(text) => {
            let rect = text.visual_bounding_rect().intersect(clip);
            if rect.is_positive() && text.opacity_factor > 0.0 {
                texts.push(json!({"text":text.galley.text(),"rect":[rect.min.x,rect.min.y,rect.max.x,rect.max.y]}));
            }
        }
        Shape::Vec(shapes) => {
            for shape in shapes {
                inspect(shape, clip, texts, curves);
            }
        }
        Shape::CubicBezier(curve) if curve.visual_bounding_rect().intersects(clip) => *curves += 1,
        _ => {}
    }
}
impl egui::Plugin for Recorder {
    fn debug_name(&self) -> &'static str {
        "native acceptance observation"
    }
    fn setup(&mut self, ctx: &egui::Context) {
        #[cfg(feature = "accesskit")]
        ctx.enable_accesskit();
    }
    fn on_end_pass(&mut self, ctx: &egui::Context) {
        self.pixels_per_point = ctx.pixels_per_point();
        self.screen = ctx.content_rect();
    }
    fn output_hook(&mut self, output: &mut FullOutput) {
        let mut texts = Vec::new();
        let mut curves = 0;
        for item in &output.shapes {
            inspect(&item.shape, item.clip_rect, &mut texts, &mut curves);
        }
        #[cfg(feature = "accesskit")]
        if let Some(tree) = &output.platform_output.accesskit_update {
            for (_, node) in &tree.nodes {
                let Some(text) = node.value().or_else(|| node.label()) else {
                    continue;
                };
                let Some(bounds) = node.bounds() else {
                    continue;
                };
                let rect = Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                );
                if !text.trim().is_empty()
                    && rect.intersects(self.screen)
                    && !texts.iter().any(|row| row["text"] == text)
                {
                    texts.push(json!({"text":text,"rect":[rect.min.x,rect.min.y,rect.max.x,rect.max.y],"source":"accessibility"}));
                }
            }
        }
        self.frame += 1;
        let surface = self.surface.lock().map(|s| s.clone()).unwrap_or_default();
        let value = json!({"version":1,"pid":std::process::id(),"frame":self.frame,"surface":surface,"pixels_per_point":self.pixels_per_point,"texts":texts,"curves":curves});
        let pending = self.path.with_extension("pending");
        if let Err(error) = std::fs::write(&pending, value.to_string())
            .and_then(|()| std::fs::rename(&pending, &self.path))
        {
            eprintln!("Acceptance observation {}: {error}", self.path.display());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "accesskit")]
    #[test]
    fn observes_mesh_rendered_unicode_titles() {
        let ctx = egui::Context::default();
        crate::design::typography::ensure_fonts(&ctx);
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("build/acceptance-observer-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("frame.json");
        ctx.add_plugin(Recorder {
            path: path.clone(),
            surface: Arc::new(Mutex::new("content".into())),
            frame: 0,
            pixels_per_point: 1.0,
            screen: Rect::NOTHING,
        });
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                crate::design::typography::Token::CardTitle.paint_declared(
                    ui.painter(),
                    egui::pos2(40.0, 40.0),
                    egui::Align2::LEFT_TOP,
                    "Actual title",
                    egui::Color32::WHITE,
                );
            });
        });
        let value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert!(value["texts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["text"] == "Actual title"));
    }
    #[test]
    fn observes_painted_content_and_ignores_clipped_text() {
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.label("measured content");
            });
        });
        let mut texts = Vec::new();
        let mut curves = 0;
        for item in &output.shapes {
            inspect(&item.shape, item.clip_rect, &mut texts, &mut curves);
        }
        assert!(texts.iter().any(|t| t["text"] == "measured content"));
        texts.clear();
        for item in &output.shapes {
            inspect(
                &item.shape,
                Rect::from_min_max(egui::pos2(-100.0, -100.0), egui::pos2(-90.0, -90.0)),
                &mut texts,
                &mut curves,
            );
        }
        assert!(texts.is_empty());
    }
}

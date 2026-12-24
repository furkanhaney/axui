//! [`Canvas`] over egui's painter: what pictures are painted on in a hosted
//! page, and by the components that draw through the interface themselves.
use crate::design::icons::logical;
use crate::design::{palette, typography::Token};
use crate::surface::{Canvas, Ink, Letters, Point, Rect, Role, Side, Style};
use egui::Vec2;
use std::sync::Arc;

/// What a picture is painted on: the toolkit's painter.
pub(crate) struct Painting(pub(crate) egui::Painter);
pub(crate) fn native(r: Rect) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(r.x, r.y), egui::vec2(r.width, r.height))
}
pub(crate) fn color(ink: Ink) -> egui::Color32 {
    let pal = palette::current();
    let full = match ink.role {
        Role::Page => pal.bg,
        Role::Well => pal.well,
        Role::Panel => pal.panel,
        Role::Edge => pal.edge,
        Role::Strong => pal.fg,
        Role::Dim => pal.fg_dim,
        Role::Faint => pal.fg_faint,
        Role::Accent => pal.accent,
        Role::AccentSoft => pal.accent_soft,
        Role::OnAccent => pal.on_accent,
        Role::Warn => pal.warn,
        Role::Good => pal.ok,
        Role::Danger => pal.danger,
        Role::DangerSoft => pal.danger_wash,
        Role::Gold => pal.star,
        Role::HoverGround => pal.hover_ground(),
        Role::ChosenGround => pal.selected_ground(),
        Role::Own(r, g, b) => egui::Color32::from_rgb(r, g, b),
        Role::Series(place) => crate::components::chart::categorical(place.into()),
    };
    if ink.alpha == u8::MAX {
        full
    } else {
        palette::at_alpha(full, ink.alpha)
    }
}
pub(crate) fn token(style: Style) -> Token {
    match style {
        Style::Display => Token::Display,
        Style::Title => Token::ScreenTitle,
        Style::Section => Token::SectionTitle,
        Style::Heading => Token::CardTitle,
        Style::Overline => Token::Overline,
        Style::Control => Token::Control,
        Style::Body => Token::Body,
        Style::Code => Token::Mono,
        Style::Note => Token::Metadata,
        Style::Caption => Token::Caption,
    }
}
pub(crate) fn at(p: Point) -> egui::Pos2 {
    egui::pos2(p.x, p.y)
}
/// Paints an app's own mark in the title bar.
pub(crate) fn draw_mark(p: &egui::Painter, rect: egui::Rect, paint: fn(&mut dyn Canvas, Rect)) {
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    paint(&mut Painting(p), logical(rect));
}

/// A line of [`Letters`], ready to paint.
enum Lettered {
    /// A script whose letters join or stack.
    #[cfg(feature = "shaped-text")]
    Shaped(Arc<crate::design::typography::shaped::ShapedRun>),
    Plain(Arc<egui::Galley>),
}
impl Lettered {
    fn new(painter: &egui::Painter, letters: Letters<'_>, text: &str) -> Self {
        #[cfg(feature = "shaped-text")]
        if let Some(run) =
            crate::design::typography::shaped::layout(painter.ctx(), text, letters.size)
        {
            return Self::Shaped(run);
        }
        let own = egui::FontFamily::Name(letters.face.into());
        // Laying text out in a family the toolkit does not have panics.
        let there = !letters.face.is_empty()
            && painter
                .ctx()
                .fonts(|f| f.definitions().families.contains_key(&own));
        let family = if there {
            own
        } else {
            Token::Body.font_id().family
        };
        let font = egui::FontId::new(letters.size, family);
        let ink = egui::Color32::PLACEHOLDER;
        Self::Plain(painter.layout_no_wrap(text.to_owned(), font, ink))
    }
    fn size(&self) -> Vec2 {
        match self {
            #[cfg(feature = "shaped-text")]
            Self::Shaped(run) => run.size(),
            Self::Plain(galley) => galley.size(),
        }
    }
}
fn anchor((across, down): (Side, Side)) -> egui::Align2 {
    let align = |side| match side {
        Side::Start => egui::Align::Min,
        Side::Middle => egui::Align::Center,
        Side::End => egui::Align::Max,
    };
    egui::Align2([align(across), align(down)])
}
impl Canvas for Painting {
    fn bounds(&self) -> Rect {
        logical(self.0.clip_rect())
    }
    fn within(&mut self, rect: Rect, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        let part = self.0.clip_rect().intersect(native(rect));
        paint(&mut Painting(self.0.with_clip_rect(part)));
    }
    fn blend(&mut self, corners: &[(Point, Ink)], triangles: &[[u32; 3]]) {
        let mut mesh = egui::Mesh::default();
        for &(corner, ink) in corners {
            mesh.colored_vertex(at(corner), color(ink));
        }
        let there = |t: &&[u32; 3]| t.iter().all(|&i| (i as usize) < corners.len());
        for &[a, b, c] in triangles.iter().filter(there) {
            mesh.add_triangle(a, b, c);
        }
        self.0.add(egui::Shape::mesh(mesh));
    }
    fn letter(
        &mut self,
        point: Point,
        sides: (Side, Side),
        letters: Letters<'_>,
        text: &str,
        ink: Ink,
    ) -> Rect {
        let line = Lettered::new(&self.0, letters, text);
        let rect = anchor(sides).anchor_size(at(point), line.size());
        match line {
            #[cfg(feature = "shaped-text")]
            Lettered::Shaped(run) => run.paint(&self.0, rect.min, color(ink)),
            Lettered::Plain(galley) => _ = self.0.galley(rect.min, galley, color(ink)),
        }
        logical(rect)
    }
    fn measure_letters(&mut self, letters: Letters<'_>, text: &str) -> (f32, f32) {
        Lettered::new(&self.0, letters, text).size().into()
    }
    fn fill(&mut self, rect: Rect, radius: f32, ink: Ink) {
        self.0.rect_filled(native(rect), radius, color(ink));
    }
    fn outline(&mut self, rect: Rect, radius: f32, width: f32, ink: Ink) {
        self.0.rect_stroke(
            native(rect),
            radius,
            egui::Stroke::new(width, color(ink)),
            egui::StrokeKind::Inside,
        );
    }
    fn disc(&mut self, center: Point, radius: f32, ink: Ink) {
        self.0.circle_filled(at(center), radius, color(ink));
    }
    fn ring(&mut self, center: Point, radius: f32, width: f32, ink: Ink) {
        let stroke = egui::Stroke::new(width, color(ink));
        // egui draws the whole edge outside the radius it is given.
        let inner = (radius - width / 2.0).max(0.0);
        self.0.circle_stroke(at(center), inner, stroke);
    }
    fn line(&mut self, from: Point, to: Point, width: f32, ink: Ink) {
        let stroke = egui::Stroke::new(width, color(ink));
        self.0.line_segment([at(from), at(to)], stroke);
    }
    fn shape(&mut self, corners: &[Point], ink: Ink) {
        let corners = corners.iter().map(|&p| at(p)).collect();
        let fill = egui::Shape::convex_polygon(corners, color(ink), egui::Stroke::NONE);
        self.0.add(fill);
    }
    fn shape_edge(&mut self, corners: &[Point], width: f32, ink: Ink) {
        let corners = corners.iter().map(|&p| at(p)).collect();
        let stroke = egui::Stroke::new(width, color(ink));
        self.0.add(egui::Shape::closed_line(corners, stroke));
    }
    fn text(&mut self, center: Point, size: f32, text: &str, ink: Ink) {
        let font = egui::FontId::proportional(size);
        let middle = egui::Align2::CENTER_CENTER;
        self.0.text(at(center), middle, text, font, color(ink));
    }
    fn text_before(&mut self, end: Point, size: f32, text: &str, ink: Ink) {
        let font = egui::FontId::proportional(size);
        let before = egui::Align2::RIGHT_CENTER;
        self.0.text(at(end), before, text, font, color(ink));
    }
    fn text_after(&mut self, start: Point, size: f32, text: &str, ink: Ink) {
        let font = egui::FontId::proportional(size);
        let after = egui::Align2::LEFT_CENTER;
        self.0.text(at(start), after, text, font, color(ink));
    }
    fn styled(&mut self, center: Point, style: Style, scale: f32, text: &str, ink: Ink) {
        let middle = (Side::Middle, Side::Middle);
        self.write(center, middle, style, scale, text, ink);
    }
    fn write(
        &mut self,
        point: Point,
        sides: (Side, Side),
        style: Style,
        scale: f32,
        text: &str,
        ink: Ink,
    ) {
        token(style).paint_scaled(&self.0, at(point), anchor(sides), text, color(ink), scale);
    }
    fn write_cut(
        &mut self,
        point: Point,
        sides: (Side, Side),
        style: Style,
        width: f32,
        text: &str,
        ink: Ink,
    ) {
        let line = token(style).layout_wrapped(&self.0, text, color(ink), width, 1);
        let place = anchor(sides).anchor_size(at(point), line.size());
        self.0.galley(place.min, line, color(ink));
    }
    fn measure_scaled(&mut self, style: Style, scale: f32, text: &str) -> (f32, f32) {
        let ink = egui::Color32::PLACEHOLDER;
        let line = token(style).scaled_galley(&self.0, text, ink, scale);
        line.size().into()
    }
    fn path(&mut self, points: &[Point], width: f32, ink: Ink) {
        let points = points.iter().map(|&p| at(p)).collect();
        let stroke = egui::Stroke::new(width, color(ink));
        self.0.add(egui::Shape::line(points, stroke));
    }
    fn triangles(&mut self, corners: &[[Point; 3]], ink: Ink) {
        let mut mesh = egui::Mesh::default();
        mesh.reserve_vertices(3 * corners.len());
        mesh.reserve_triangles(corners.len());
        let ink = color(ink);
        for corners in corners {
            let first = mesh.vertices.len() as u32;
            for &corner in corners {
                mesh.colored_vertex(at(corner), ink);
            }
            mesh.add_triangle(first, first + 1, first + 2);
        }
        self.0.add(egui::Shape::mesh(mesh));
    }
    fn title(&mut self, center: Point, text: &str, ink: Ink) {
        self.styled(center, Style::Title, 1.0, text, ink);
    }
}

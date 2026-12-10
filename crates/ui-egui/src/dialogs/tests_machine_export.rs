//! The Machine File dialog (File › Export Machine File…), drawn headlessly: the format row, the
//! two 3 × 3 point locators (Start Point, End Point), Pick on Page and Export…, and Pick on Page
//! arming the canvas for that point.
use super::*;
use egui::{Event, PointerButton, Pos2, Rect, Vec2, pos2};
use vectorcraft_engine::Session;

fn app() -> VectorcraftApp {
    let mut app = VectorcraftApp::new(Session::new(), Default::default());
    app.run("file.new", json!({ "width": 60, "height": 40 })).unwrap();
    app.run("stitch.setDesign", json!({ "hoop": { "width": 100.0, "height": 100.0 } })).unwrap();
    app.run("shape.rectangle", json!({ "x": 5, "y": 5, "width": 20, "height": 10 })).unwrap();
    app.run("file.exportMachine", json!({})).unwrap();
    app
}

/// The dialog as one frame draws it: its context, and where each text landed.
struct Frame {
    app: VectorcraftApp,
    ctx: egui::Context,
    texts: Vec<(String, Rect)>,
}

impl Frame {
    fn new() -> Self {
        let app = app();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply(&ctx, crate::theme::Brightness::MediumDark);
        let mut f = Self { app, ctx, texts: vec![] };
        // A dialog sizes itself on its first frames; its body draws once it knows its width.
        for _ in 0..8 {
            f.run(vec![]);
        }
        f
    }

    fn run(&mut self, events: Vec<Event>) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 620.0))), events, ..Default::default() };
        let mut out = self.ctx.run_ui(input, |ui| super::show(&mut self.app, ui.ctx()));
        out.textures_delta.clear();
        self.texts.clear();
        for s in &out.shapes {
            collect(&s.shape, s.clip_rect, &mut self.texts);
        }
    }

    fn rect(&self, text: &str) -> Rect {
        self.texts.iter().find(|(s, _)| s == text).map(|(_, r)| *r).unwrap_or_else(|| panic!("missing text {text:?}: {:?}", self.texts))
    }

    /// A press and a lift at `p`, as a real click.
    fn click(&mut self, p: Pos2) {
        let button = |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        for events in [vec![Event::PointerMoved(p), button(true)], vec![button(false)], vec![]] {
            self.run(events);
        }
    }
}

fn collect(shape: &egui::Shape, clip: Rect, texts: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) if clip.intersects(t.visual_bounding_rect()) => texts.push((t.galley.text().to_string(), t.visual_bounding_rect())),
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, texts)),
        _ => {}
    }
}

#[test]
fn the_dialog_shows_a_grid_for_each_point_and_pick_on_page_arms_the_canvas() {
    let mut f = Frame::new();
    assert_eq!(f.app.ui.dialog.as_ref().map(|d| d.kind.clone()), Some(machine_export::KIND.to_string()));
    for label in ["Start Point", "End Point", "Pick on Page", "Export…", "Format:"] {
        let _ = f.rect(label);
    }
    // The two locators are nine squares each, a square apart, one row below the other.
    let start = f.rect("Start Point").center().y;
    let end = f.rect("End Point").center().y;
    assert!(end > start + 8.0, "the point rows stack: {start} then {end}");
    // Pick on Page closes the dialog and waits for a click on the page.
    let pick = f.rect("Pick on Page");
    f.click(pos2(pick.left() + 4.0, pick.center().y));
    assert!(f.app.ui.dialog.is_none(), "the dialog closes to let the page be clicked");
    assert_eq!(f.app.ui.pick_sew_point, Some(crate::state::SewPointPick::Start));
}

#[test]
fn a_grid_square_sets_that_point_and_export_sends_it() {
    let mut f = Frame::new();
    // The top-left square of the start point's locator, left of its Pick on Page button.
    let pick = f.rect("Pick on Page");
    f.click(pos2(pick.left() - 40.0, pick.center().y));
    let cell = f.app.ui.dialog.as_ref().unwrap().f64("startCell", -1.0);
    assert!((0.0..9.0).contains(&cell), "a locator square sets a cell, not {cell}");
    // The dialog's fields reach the document on Export…, which then asks for the file.
    let saved = f.app.ui.dialog.clone().unwrap();
    let points = machine_export::point(&saved, "startCell", "startX", "startY");
    assert_eq!(points["cell"].as_u64(), Some(cell.round() as u64));
}

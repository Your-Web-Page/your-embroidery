//! Your Embroidery: Export Machine File… (`file.exportMachine`). The design's sewing start and end points,
//! chosen before the file is written: a 3×3 grid of the design's nine points (top-left … bottom-
//! right) or a point picked on the page, for each of them, and the machine format.
//!
//! The start point is where the needle starts at the machine: the design is sewn from it (it is
//! the stitch plan's origin). The end point marks where the design should finish; the file's last
//! stitch is reported against it. Both are the document's (`stitch.setPoints`).
//!
//! Export… runs `file.exportMachine` with `__go` (one undo step for the points, then the save
//! panel). Pick on Page closes the dialog and arms the canvas; the click sets the point and
//! `machine_export::open` brings the dialog back.
//!
//! Fields: `format`, `startCell` (0-8 a point of the design, 9 picked, -1 none: the hoop's
//! centre), `startX`, `startY`, `endCell`, `endX`, `endY` (document units).

use serde_json::{Value, json};

use super::swatch_options::{grid, label};
use super::{DialogSpec, run_and_close};
use crate::machine_export::{FORMATS, known};
use crate::state::{Dialog, SewPointPick};
use crate::{VectorcraftApp, widgets};

/// The dialog kind of the machine file export.
pub const KIND: &str = "machineExport";

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Export Machine File…").into(),
    body,
    confirm,
    ok: Some("Export…"),
    min_width: 460.0,
    max_width: Some(480.0),
    ..DialogSpec::FORM
};

/// Each point's fields: the cell, its x and y (document units).
const POINTS: [(&str, &str, &str); 2] = [("startCell", "startX", "startY"), ("endCell", "endX", "endY")];

/// The dialog's field for the point `key`: `{cell}` for one of the design's nine points, `{x, y}`
/// for one picked on the page, null for none.
pub(super) fn point(d: &Dialog, key: &str, x: &str, y: &str) -> Value {
    let cell = d.f64(key, -1.0);
    match cell.round() as i64 {
        0..=8 => json!({ "cell": cell.round() as u8 }),
        9 => json!({ "x": d.f64(x, 0.0), "y": d.f64(y, 0.0) }),
        // No point (and a cell outside the grid is no point either).
        _ => Value::Null,
    }
}

fn confirm(app: &mut VectorcraftApp, d: &Dialog) -> super::DialogResult {
    let format = known(&d.str("format")).unwrap_or("dst");
    let params = json!({
        "__go": true,
        "format": format,
        "start": point(d, "startCell", "startX", "startY"),
        "end": point(d, "endCell", "endX", "endY"),
    });
    run_and_close(app, "file.exportMachine", params)
}

/// One row: the point's grid (nothing filled for none or a picked point), Pick on Page, and the
/// picked point's two fields. True when Pick on Page was clicked.
fn row(app: &VectorcraftApp, ui: &mut egui::Ui, d: &mut Dialog, i: usize, title: &str) -> bool {
    let (cell, x, y) = match POINTS.get(i) {
        Some(p) => *p,
        None => return false,
    };
    let unit = app.session.general_unit();
    let mut pick = false;
    widgets::label_row(ui, title, 80.0, |ui| {
        // Nothing filled for no point or a picked one (9 is no square of the grid).
        let now = d.f64(cell, -1.0) as i64;
        let shown = usize::try_from(now).unwrap_or(9).min(9);
        // A scope of its own: the locator ids come from `ui.id()`, so the two rows must not share
        // it, or the end point's squares would be the start point's.
        ui.push_id(("sewpoint", i), |ui| {
            ui.horizontal(|ui| {
                if let Some(k) = widgets::reference_point(ui, shown) {
                    d.fields.insert(cell.into(), json!(k));
                }
                if widgets::flat_button(ui, tl!("Pick on Page"), 96.0).clicked() {
                    pick = true;
                }
                if now >= 9 {
                    if let Some(v) = widgets::num_field(ui, (cell, "x"), Some(d.f64(x, 0.0)), unit, 64.0) {
                        d.fields.insert(x.into(), json!(v));
                    }
                    if let Some(v) = widgets::num_field(ui, (cell, "y"), Some(d.f64(y, 0.0)), unit, 64.0) {
                        d.fields.insert(y.into(), json!(v));
                    }
                }
            })
        });
    });
    pick
}

fn body(app: &mut VectorcraftApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    grid(ui, |ui| {
        label(ui, tl!("Format:"));
        let current = known(&d.str("format")).unwrap_or("dst");
        let shown = FORMATS.iter().find(|f| f.0 == current).map_or(current, |f| f.1);
        let names: Vec<&str> = FORMATS.iter().map(|f| f.1).collect();
        if let Some(i) = widgets::dropdown_names(ui, ("machineExport", "format"), shown, &names, 240.0)
            && let Some(f) = FORMATS.get(i)
        {
            d.fields.insert("format".into(), json!(f.0));
        }
        ui.end_row();
    });
    ui.add_space(10.0);
    // The start and the end of the sewing, each one of the design's nine points or a clicked one.
    for (i, title) in [tl!("Start Point"), tl!("End Point")].into_iter().enumerate() {
        let picking = row(app, ui, d, i, title);
        ui.add_space(6.0);
        if picking {
            app.ui.pick_sew_point = Some(if i == 0 { SewPointPick::Start } else { SewPointPick::End });
            // Cancel closes the dialog; the next click on the page sets the point and reopens it.
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn dialog(fields: Value) -> Dialog {
        Dialog::new(KIND, fields)
    }

    #[test]
    fn the_points_are_grid_cells_picked_points_or_none() {
        let d = dialog(json!({ "startCell": 0, "endCell": 9, "endX": 7.0, "endY": 8.0 }));
        assert_eq!(point(&d, "startCell", "startX", "startY"), json!({ "cell": 0 }));
        assert_eq!(point(&d, "endCell", "endX", "endY"), json!({ "x": 7.0, "y": 8.0 }));
        let d = dialog(json!({ "startCell": -1, "endCell": -1 }));
        assert!(point(&d, "startCell", "startX", "startY").is_null());
        assert!(point(&d, "endCell", "endX", "endY").is_null());
        // A cell outside the grid is no point at all.
        let d = dialog(json!({ "startCell": 12 }));
        assert!(point(&d, "startCell", "startX", "startY").is_null());
    }
}

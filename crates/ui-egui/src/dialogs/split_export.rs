//! Your Embroidery: Export Split Machine File… (`file.exportSplit`): how many pieces a design is
//! cut into (columns × rows), how much they overlap, whether they carry alignment crosses, and the
//! size of one piece next to the design's size and the hoop.
//!
//! Fields: `columns` and `rows` (1 to 12, and at least two pieces), `overlap` (mm), `crosses`
//! (true or false). Export… runs
//! `file.exportSplit` with `__go`, which asks for a zip and writes one DST per piece.

use serde_json::{Value, json};

use super::swatch_options::{grid, label};
use super::{DialogSpec, run_and_close};
use crate::state::Dialog;
use crate::{VectorcraftApp, widgets};

/// The dialog kind of the split machine file export.
pub const KIND: &str = "splitExport";

pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Export Split Machine File…").into(),
    body,
    confirm,
    ok: Some("Export…"),
    min_width: 460.0,
    max_width: Some(500.0),
    ..DialogSpec::FORM
};

/// How many pieces across or down: 1 to 12.
const COUNTS: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"];

/// The field's count, kept to 1 to 12.
fn count(d: &Dialog, key: &str) -> u32 {
    d.f64(key, 2.0).round().clamp(1.0, 12.0) as u32
}

/// The `stitch.exportSplit` params the fields ask for.
fn params(d: &Dialog) -> Value {
    json!({
        "__go": true,
        "columns": count(d, "columns"),
        "rows": count(d, "rows"),
        "overlap": d.f64("overlap", 3.0).clamp(0.0, 20.0),
        "crosses": d.fields.get("crosses").and_then(Value::as_bool).unwrap_or(true),
    })
}

fn confirm(app: &mut VectorcraftApp, d: &Dialog) -> super::DialogResult {
    run_and_close(app, "file.exportSplit", params(d))
}

/// A count dropdown (1 to 12) for `key`.
fn counts(ui: &mut egui::Ui, d: &mut Dialog, key: &str, text: &str) {
    label(ui, text);
    let now = count(d, key).to_string();
    if let Some(i) = widgets::dropdown_names(ui, ("splitExport", key), &now, &COUNTS, 70.0) {
        d.fields.insert(key.into(), json!(i + 1));
    }
    ui.end_row();
}

fn body(app: &mut VectorcraftApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    grid(ui, |ui| {
        counts(ui, d, "columns", tl!("Columns:"));
        counts(ui, d, "rows", tl!("Rows:"));
        label(ui, tl!("Overlap:"));
        let unit = app.session.general_unit();
        if let Some(v) = widgets::num_field(ui, ("splitExport", "overlap"), Some(d.f64("overlap", 3.0)), unit, 70.0) {
            d.fields.insert("overlap".into(), json!(v.clamp(0.0, 20.0)));
        }
        ui.end_row();
        label(ui, tl!("Crosses"));
        let on = d.fields.get("crosses").and_then(Value::as_bool).unwrap_or(true);
        if widgets::check(ui, "Crosses", on, true) {
            d.fields.insert("crosses".into(), json!(!on));
        }
        ui.end_row();
    });
    let info = app.session.execute("stitch.info", &json!({})).ok();
    let (Some(w), Some(h)) = (info.as_ref().and_then(|q| q["widthMm"].as_f64()), info.as_ref().and_then(|q| q["heightMm"].as_f64())) else {
        return false;
    };
    // One piece carries the overlap on both sides of it.
    let overlap = d.f64("overlap", 3.0).clamp(0.0, 20.0);
    let (columns, rows) = (f64::from(count(d, "columns")), f64::from(count(d, "rows")));
    let (pw, ph) = ((w + 2.0 * overlap) / columns, (h + 2.0 * overlap) / rows);
    ui.add_space(8.0);
    ui.label(format!("{}: {pw:.1} × {ph:.1} mm", tl!("Each Piece")));
    // Does one piece go in the design's hoop?
    if let Some(fits) = hoop_fit(app, pw, ph) {
        ui.label(fits);
    }
    false
}

/// `Fits the hoop` or `Too large for the hoop` for a `pw` × `ph` piece, when the design has a hoop.
fn hoop_fit(app: &mut VectorcraftApp, pw: f64, ph: f64) -> Option<String> {
    let q = app.session.execute("stitch.design", &json!({})).ok()?;
    let (hw, hh) = (q["hoop"]["widthMm"].as_f64()?, q["hoop"]["heightMm"].as_f64()?);
    let fits = (pw <= hw && ph <= hh) || (pw <= hh && ph <= hw);
    Some(if fits { tl!("Fits the hoop").to_string() } else { tl!("Too large for the hoop").to_string() })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_fields_become_the_export_params() {
        let d = Dialog::new(KIND, json!({ "columns": 3, "rows": 4, "overlap": 5, "crosses": false }));
        let p = params(&d);
        assert_eq!(p["__go"], true);
        assert_eq!((p["columns"].as_u64(), p["rows"].as_u64()), (Some(3), Some(4)));
        assert_eq!(p["overlap"].as_f64(), Some(5.0));
        assert_eq!(p["crosses"], false);
        // A count outside the grid is kept inside it.
        let d = Dialog::new(KIND, json!({ "columns": 40, "rows": 1 }));
        let p = params(&d);
        assert_eq!((p["columns"].as_u64(), p["rows"].as_u64()), (Some(12), Some(1)));
    }
}

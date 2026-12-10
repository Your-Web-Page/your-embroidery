//! Your Embroidery: `stitch.exportSplit`. A design too big for the hoop is cut into equal pieces
//! (columns × rows) that overlap a little, so it can be sewn piece by piece. One row makes a strip
//! cut across, one column a strip cut down; each piece is written
//! as its own DST file, and all the files go into one zip.
//!
//! Pieces sew in a snake: row 1 left to right, row 2 right to left, and so on, so each piece
//! shares a corner with the piece sewn before it. A piece sews a start cross with a small square
//! round it at its own origin first, so every file shows where the machine starts. Then its design,
//! then plain crosses along its four edges (to line the fabric up with the machine's laser), and
//! last the same start cross at the corner where the next piece begins. That cross's centre is the
//! next piece's origin, so the next piece starts on a point that is already sewn, and its own
//! anchor cross lands on top of it.

use serde_json::{Value, json};
use your_embroidery_formats::zip;
use your_embroidery_formats::{Format, Thread};
use your_embroidery_plan::{PlanObject, PlanSettings, plan};
use your_embroidery_stitch::{Stitch, StitchKind};

use super::{Sewn, all_objects, sewn_parts};
use crate::Session;
use crate::cmd::fileio;
use crate::cmd::{Result, bad, str_param};

/// The most pieces one split may make.
const MAX_PIECES: usize = 144;
/// A cross's stitches are at most this far apart, mm.
const CROSS_STEP_MM: f64 = 2.0;

/// One piece of the split, in the design's own millimetres (the grid's lines).
#[derive(Clone, Copy, Debug)]
struct Piece {
    row: usize,
    column: usize,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

/// The corner a piece starts at: the top-left in a left-to-right row, the top-right in a
/// right-to-left row. Either one is shared with the piece sewn before it (the first piece starts
/// at the design's top-left corner), so the next piece never starts where one already does.
fn start_corner(p: &Piece) -> (f64, f64) {
    if p.row.is_multiple_of(2) { (p.x0, p.y0) } else { (p.x1, p.y0) }
}

/// The four corners plus points every `spacing` mm along the four edges, in one lap of the piece
/// (top edge left to right, right edge down, bottom edge right to left, left edge up).
fn edge_points(p: &Piece, spacing: f64) -> Vec<(f64, f64)> {
    let step = spacing.max(CROSS_STEP_MM);
    let mut out = Vec::new();
    let mut x = p.x0;
    while x < p.x1 - 1e-9 {
        out.push((x, p.y0));
        x += step;
    }
    out.push((p.x1, p.y0));
    let mut y = p.y0 + step;
    while y < p.y1 - 1e-9 {
        out.push((p.x1, y));
        y += step;
    }
    out.push((p.x1, p.y1));
    let mut x = p.x1 - step;
    while x > p.x0 + 1e-9 {
        out.push((x, p.y1));
        x -= step;
    }
    out.push((p.x0, p.y1));
    let mut y = p.y1 - step;
    while y > p.y0 + 1e-9 {
        out.push((p.x0, y));
        y -= step;
    }
    out
}

/// A cross `size` mm across through `c`, sewn back and forth so it survives the machine.
fn cross(c: (f64, f64), size: f64, out: &mut Vec<Stitch>) {
    let l = size / 2.0;
    let steps = ((size / CROSS_STEP_MM).ceil()).max(1.0) as usize;
    for i in 0..=steps {
        let t = -l + size * i as f64 / steps as f64;
        out.push(Stitch { x: c.0 + t, y: c.1, kind: StitchKind::Top });
    }
    out.push(Stitch { x: c.0, y: c.1, kind: StitchKind::Top });
    for i in 0..=steps {
        let t = -l + size * i as f64 / steps as f64;
        out.push(Stitch { x: c.0, y: c.1 + t, kind: StitchKind::Top });
    }
}

/// A square `size` mm across, centred on `c`, round a start cross: the mark to find on the fabric.
fn square(c: (f64, f64), size: f64, out: &mut Vec<Stitch>) {
    let l = size / 2.0;
    let corners = [(c.0 - l, c.1 - l), (c.0 + l, c.1 - l), (c.0 + l, c.1 + l), (c.0 - l, c.1 + l)];
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let length = (b.0 - a.0).hypot(b.1 - a.1);
        let steps = (length / CROSS_STEP_MM).ceil().max(1.0) as usize;
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            out.push(Stitch { x: a.0 + (b.0 - a.0) * t, y: a.1 + (b.1 - a.1) * t, kind: StitchKind::Top });
        }
    }
    out.push(Stitch { x: corners[0].0, y: corners[0].1, kind: StitchKind::Top });
}

/// The bounds of everything that sews, mm: `(x0, y0, x1, y1)`.
fn bounds(sewn: &[Sewn]) -> Option<(f64, f64, f64, f64)> {
    let mut b: Option<(f64, f64, f64, f64)> = None;
    for o in sewn {
        for st in o.obj.stitches.iter().filter(|s| s.x.is_finite() && s.y.is_finite()) {
            b = Some(match b {
                None => (st.x, st.y, st.x, st.y),
                Some((x0, y0, x1, y1)) => (x0.min(st.x), y0.min(st.y), x1.max(st.x), y1.max(st.y)),
            });
        }
    }
    b
}

/// The pieces in sewing order (the snake), one row at a time.
fn pieces(columns: usize, rows: usize, b: (f64, f64, f64, f64)) -> Vec<Piece> {
    let (min_x, min_y, max_x, max_y) = b;
    let (pw, ph) = ((max_x - min_x) / columns as f64, (max_y - min_y) / rows as f64);
    let mut out = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        let mut columns_of_row: Vec<usize> = (0..columns).collect();
        if row % 2 == 1 {
            columns_of_row.reverse();
        }
        for column in columns_of_row {
            let x0 = min_x + column as f64 * pw;
            let y0 = min_y + row as f64 * ph;
            out.push(Piece { row, column, x0, y0, x1: x0 + pw, y1: y0 + ph });
        }
    }
    out
}

/// A number param: `lo` to `hi`, or `default` when it is missing or null.
fn number(p: &Value, key: &str, default: f64, lo: f64, hi: f64) -> Result<f64> {
    const C: &str = "stitch.exportSplit";
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_f64().filter(|x| x.is_finite() && (lo..=hi).contains(x)).ok_or_else(|| bad(C, format!("`{key}` must be {lo} to {hi}"))),
    }
}

/// `stitch.exportSplit`.
pub(super) fn split(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "stitch.exportSplit";
    let path = str_param(p, "path").map(str::to_string);
    let columns = number(p, "columns", 0.0, 1.0, 12.0)? as usize;
    let rows = number(p, "rows", 0.0, 1.0, 12.0)? as usize;
    if columns * rows < 2 {
        return Err(bad(C, "make at least two pieces"));
    }
    if columns * rows > MAX_PIECES {
        return Err(bad(C, format!("at most {MAX_PIECES} pieces")));
    }
    let overlap = number(p, "overlap", 3.0, 0.0, 20.0)?;
    let cross_size = number(p, "crossSize", 5.0, 2.0, 20.0)?;
    let spacing = number(p, "crossSpacing", 20.0, CROSS_STEP_MM, 200.0)?;
    let crosses = p.get("crosses").and_then(Value::as_bool).unwrap_or(true);
    if !Format::Dst.can_write() {
        return Err(bad(C, "DST files can't be written"));
    }
    let d = &s.doc()?.doc;
    let sewn = sewn_parts(d, &all_objects(d));
    let Some(b) = bounds(&sewn) else {
        return Err(bad(C, "the design has nothing to sew"));
    };
    let (w, h) = (b.2 - b.0, b.3 - b.1);
    let (pw, ph) = (w / columns as f64, h / rows as f64);
    if pw < 1.0 || ph < 1.0 {
        return Err(bad(C, "too many pieces for the design's size"));
    }
    // The design's first thread sews the crosses, so no colour change is needed for them.
    let thread = sewn.first().map_or_else(Thread::default, |o| o.obj.thread.clone());
    let pieces = pieces(columns, rows, b);
    let stem = str_param(p, "name")
        .map(str::to_string)
        .or_else(|| path.as_deref().and_then(|f| std::path::Path::new(f).file_stem()).map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Your Embroidery".into());
    let mut entries: Vec<(String, Vec<u8>)> = Vec::with_capacity(pieces.len());
    let mut files = Vec::with_capacity(pieces.len());
    let same = |a: (f64, f64), c: (f64, f64)| (a.0 - c.0).abs() < 1e-6 && (a.1 - c.1).abs() < 1e-6;
    for (k, piece) in pieces.iter().enumerate() {
        let next = pieces.get(k + 1);
        let start = start_corner(piece);
        let next_start = next.map(start_corner);
        // The stitches this piece keeps: inside the piece, plus the overlap on its inner edges.
        let (rx0, rx1) =
            (if piece.column > 0 { piece.x0 - overlap } else { piece.x0 }, if piece.column + 1 < columns { piece.x1 + overlap } else { piece.x1 });
        let (ry0, ry1) =
            (if piece.row > 0 { piece.y0 - overlap } else { piece.y0 }, if piece.row + 1 < rows { piece.y1 + overlap } else { piece.y1 });
        let inside = |st: &Stitch| st.x >= rx0 - 1e-9 && st.x <= rx1 + 1e-9 && st.y >= ry0 - 1e-9 && st.y <= ry1 + 1e-9;
        let mut objs: Vec<PlanObject> = Vec::new();
        for o in &sewn {
            let stitches: Vec<Stitch> = o.obj.stitches.iter().copied().filter(inside).collect();
            if stitches.is_empty() {
                continue;
            }
            objs.push(PlanObject { stitches, thread: o.obj.thread.clone(), cover: o.obj.cover.clone() });
        }
        if crosses {
            // The anchor at this piece's own start: the same cross with a square round it that the
            // piece before it sewed there, sewn first so every file shows where the machine starts.
            let mut anchor = Vec::new();
            cross(start, cross_size, &mut anchor);
            square(start, cross_size, &mut anchor);
            objs.insert(0, PlanObject { stitches: anchor, thread: thread.clone(), cover: vec![] });
            // Plain crosses along the edges; the corner this piece starts at (sewn above) and the
            // next piece's corner are left out.
            let mut plain = Vec::new();
            for point in edge_points(piece, spacing) {
                if same(point, start) || next_start.is_some_and(|n| same(point, n)) {
                    continue;
                }
                cross(point, cross_size, &mut plain);
            }
            if !plain.is_empty() {
                objs.push(PlanObject { stitches: plain, thread: thread.clone(), cover: vec![] });
            }
            // The start of the next piece, sewn last: a cross with a square round it.
            if let Some(at) = next_start {
                let mut mark = Vec::new();
                cross(at, cross_size, &mut mark);
                square(at, cross_size, &mut mark);
                objs.push(PlanObject { stitches: mark, thread: thread.clone(), cover: vec![] });
            }
        }
        // The piece's origin is its start corner: the machine starts at that cross.
        let ps = PlanSettings { origin: Some(start), center: false, ..PlanSettings::default() };
        let name = format!("{} r{}c{}", stem, piece.row + 1, piece.column + 1);
        let design = plan(&objs, &ps, &name);
        let bytes = Format::Dst.write(&design).map_err(|e| bad(C, e.to_string()))?;
        let file = format!("{stem}_r{}c{}.dst", piece.row + 1, piece.column + 1);
        files.push(json!({
            "name": file,
            "row": piece.row + 1,
            "column": piece.column + 1,
            "order": k,
            "stitches": design.stitch_count(),
            "widthMm": (pw * 10.0).round() / 10.0,
            "heightMm": (ph * 10.0).round() / 10.0,
            "start": [start.0, start.1],
            "next": next.map(|n| json!({ "row": n.row + 1, "column": n.column + 1 })),
        }));
        entries.push((file, bytes));
    }
    let zip = zip::stored(&entries);
    let mut out = json!({
        "files": files,
        "columns": columns,
        "rows": rows,
        "widthMm": (w * 10.0).round() / 10.0,
        "heightMm": (h * 10.0).round() / 10.0,
        "pieceWidthMm": ((pw + 2.0 * overlap) * 10.0).round() / 10.0,
        "pieceHeightMm": ((ph + 2.0 * overlap) * 10.0).round() / 10.0,
        "bytes": zip.len(),
    });
    match path {
        Some(path) => {
            fileio::write_file(&path, &zip)?;
            out["path"] = json!(path);
        }
        None => out["dataBase64"] = json!(vectorcraft_format::base64_encode(&zip)),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::cmd::{NodeId, Session};

    /// A square 51.2 mm across (72 pt plus the fill's pull compensation), stroked not at all.
    fn session() -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
        s.execute("paint.setStroke", &json!({"none": true})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 144, "height": 144})).unwrap();
        let _: Option<NodeId> = None;
        s
    }

    fn split(s: &mut Session, p: Value) -> Value {
        s.execute("stitch.exportSplit", &p).unwrap()
    }

    fn decoded(out: &Value) -> Vec<u8> {
        vectorcraft_format::base64_decode(out["dataBase64"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn a_two_by_two_split_writes_four_dst_files_in_a_snake() {
        let mut s = session();
        let out = split(&mut s, json!({"columns": 2, "rows": 2, "name": "Badge"}));
        let files = out["files"].as_array().unwrap();
        assert_eq!(files.len(), 4);
        let entries = zip::stored_entries(&decoded(&out)).unwrap();
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Badge_r1c1.dst", "Badge_r1c2.dst", "Badge_r2c2.dst", "Badge_r2c1.dst"]);
        for (name, bytes) in &entries {
            let d = Format::Dst.read(bytes).unwrap();
            assert!(d.stitch_count() > 100, "{name} sews the design");
        }
        // Every piece is a quarter of the design plus the overlap it keeps.
        let piece = files[0]["widthMm"].as_f64().unwrap();
        assert!((piece - 25.6).abs() < 0.3, "{piece}");
        assert_eq!(out["columns"], 2);
        assert!(out["pieceWidthMm"].as_f64().unwrap() > piece);
    }

    #[test]
    fn each_piece_starts_at_the_last_cross_of_the_piece_before_it() {
        let mut s = session();
        let out = split(&mut s, json!({"columns": 2, "rows": 2, "name": "Badge"}));
        let files = out["files"].as_array().unwrap();
        let start = |i: usize| (files[i]["start"][0].as_f64().unwrap(), files[i]["start"][1].as_f64().unwrap());
        // The snake: right, down, back left.
        assert!(start(1).0 > start(0).0 + 1.0 && (start(1).1 - start(0).1).abs() < 1e-6);
        // The next row starts at the far end, moving back to the left.
        assert!(start(2).0 > start(1).0 + 1.0 && start(2).1 > start(1).1 + 1.0);
        assert!(start(3).0 < start(2).0 - 1.0 && (start(3).1 - start(2).1).abs() < 1e-6);
        // The start cross of the next piece, in this piece's own coordinates, is the last thing
        // sewn (a 5 mm cross with a square round it).
        let (pw, ph) = (files[0]["widthMm"].as_f64().unwrap(), files[0]["heightMm"].as_f64().unwrap());
        let expected = [(pw, 0.0), (pw, ph), (-pw, 0.0)];
        let entries = zip::stored_entries(&decoded(&out)).unwrap();
        for (i, at) in expected.iter().enumerate() {
            let (name, bytes) = &entries[i];
            let d = Format::Dst.read(bytes).unwrap();
            let last = d.stitches.iter().rev().find(|s| s.command == your_embroidery_formats::Command::Stitch).unwrap();
            assert!((last.x - at.0).hypot(last.y - at.1) < 6.0, "{name} ends at {:?}, not at its start cross {at:?}", (last.x, last.y));
        }
        // The last piece has no next one, so it sews no start cross.
        assert!(files[3]["next"].is_null());
    }

    #[test]
    fn one_row_makes_a_strip_of_pieces() {
        let mut s = session();
        let out = split(&mut s, json!({"columns": 3, "rows": 1, "name": "Band"}));
        let entries = zip::stored_entries(&decoded(&out)).unwrap();
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        // One row sews left to right, so the columns keep their order.
        assert_eq!(names, ["Band_r1c1.dst", "Band_r1c2.dst", "Band_r1c3.dst"]);
        let files = out["files"].as_array().unwrap();
        // Each piece is a third of the design's width and all of its height.
        let (w, h) = (files[0]["widthMm"].as_f64().unwrap(), files[0]["heightMm"].as_f64().unwrap());
        assert!((w - 17.1).abs() < 0.5, "{w}");
        assert!((h - 51.2).abs() < 0.3, "{h}");
        assert!(files[2]["next"].is_null());
    }

    #[test]
    fn every_piece_sews_its_own_anchor_at_the_machine_origin() {
        let mut s = session();
        let out = split(&mut s, json!({"columns": 2, "rows": 2, "name": "Badge"}));
        let entries = zip::stored_entries(&decoded(&out)).unwrap();
        for (name, bytes) in &entries {
            let d = Format::Dst.read(bytes).unwrap();
            let sewn = |x: f64, y: f64| {
                d.stitches.iter().any(|s| s.command == your_embroidery_formats::Command::Stitch && (s.x - x).abs() < 0.3 && (s.y - y).abs() < 0.3)
            };
            // A cross through the origin: arms 2.5 mm out on both axes, and a square round them.
            assert!(sewn(-2.5, 0.0) && sewn(2.5, 0.0), "{name} sews the cross across the origin");
            assert!(sewn(0.0, -2.5) && sewn(0.0, 2.5), "{name} sews the cross down through the origin");
            assert!(sewn(-2.5, -2.5) && sewn(2.5, 2.5), "{name} sews the square round the anchor");
        }
    }

    #[test]
    fn crosses_are_at_the_corners_and_can_be_turned_off() {
        let mut s = session();
        let with = split(&mut s, json!({"columns": 2, "rows": 2, "name": "Badge"}));
        let without = split(&mut s, json!({"columns": 2, "rows": 2, "name": "Badge", "crosses": false}));
        let count = |out: &Value| -> usize { out["files"].as_array().unwrap().iter().map(|f| f["stitches"].as_u64().unwrap() as usize).sum() };
        assert!(count(&with) > count(&without), "the crosses add stitches");
        let entries = zip::stored_entries(&decoded(&with)).unwrap();
        let d = Format::Dst.read(&entries[0].1).unwrap();
        // The first piece starts at its top-left corner: a cross is sewn there.
        assert!(d.stitches.iter().any(|s| s.x.hypot(s.y) < 4.0), "a cross at the start corner");
    }

    #[test]
    fn bad_columns_rows_and_overlap_are_errors() {
        let mut s = session();
        for bad_params in [
            json!({"columns": 0, "rows": 2}),
            json!({"columns": 2, "rows": 13}),
            json!({"columns": 1, "rows": 1}),
            json!({"columns": 2, "rows": 2, "overlap": 30}),
        ] {
            assert!(s.execute("stitch.exportSplit", &bad_params).is_err(), "{bad_params}");
        }
    }
}

//! Your Embroidery: File → Export Split Machine File… (`file.exportSplit`). Opens the Split Machine
//! File dialog first (columns, rows, overlap, crosses): a design too big for the hoop is cut into
//! equal pieces, each written as a DST file, all in one zip. Every piece carries crosses along its
//! edges and, sewn last, the start cross of the next piece, so the next piece starts on a point
//! that is already sewn and the machine's laser can be lined up on it.

use serde_json::{Value, json};

use vectorcraft_engine::cmd::fileio;

use crate::{FilePick, VectorcraftApp, io};

/// The save panel's filter: one zip.
const ZIP: (&str, &[&str]) = ("Zip", &["zip"]);

/// The save panel's choice (the web: the suggested name).
fn pick(app: &mut VectorcraftApp, pick: FilePick) -> Result<String, String> {
    if io::is_web(app) {
        return Ok(pick.name);
    }
    crate::picks::save(app, &pick).ok_or_else(|| "cancelled".to_string())
}

/// Open the Split Machine File dialog on two by two pieces.
pub fn open(app: &mut VectorcraftApp) -> Result<Value, String> {
    app.session.active().ok_or("no document open")?;
    let fields = json!({ "columns": 2, "rows": 2, "overlap": 3, "crosses": true });
    app.ui.dialog = Some(crate::state::Dialog::new(crate::dialogs::split_export::KIND, fields));
    Ok(Value::Null)
}

/// `{path?, columns?, rows?, overlap?, crosses?, …stitch.exportSplit options}`. Without a path and
/// without `__go` the dialog opens. With `__go` (its Export button) a save panel asks for a zip,
/// then `stitch.exportSplit` writes the pieces into it → `{path, files, columns, rows, …}`.
pub fn export(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let mut params = p.as_object().cloned().unwrap_or_default();
    let go = params.remove("__go").and_then(|v| v.as_bool()).unwrap_or(false);
    let given = params.remove("path").and_then(|v| v.as_str().map(str::to_string));
    if given.is_none() && !go {
        return open(app);
    }
    let path = match given {
        Some(path) => path,
        None => {
            let (name, folder) = io::suggested(app, "zip");
            pick(app, FilePick { name, folder, filters: vec![ZIP] })?
        }
    };
    // The zip comes back as bytes (no path), so the services write it where the app is: the disk
    // on the desktop, a download in the browser.
    if !params.contains_key("name") {
        params.insert("name".into(), json!(fileio::file_stem(&path)));
    }
    let mut v = app.session.execute("stitch.exportSplit", &Value::Object(params)).map_err(|e| e.to_string())?;
    let o = v.as_object_mut().ok_or("no data")?;
    let bytes = o.remove("dataBase64").and_then(|b| b.as_str().and_then(vectorcraft_format::base64_decode)).ok_or("no data")?;
    io::write_to(&mut app.services, &path, &bytes)?;
    let pieces = o.get("files").and_then(Value::as_array).map_or(0, Vec::len);
    let done = tl!("Exported {path}: {n} pieces").replace("{path}", &path).replace("{n}", &pieces.to_string());
    app.status(done);
    o.insert("path".into(), json!(path));
    Ok(v)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use vectorcraft_engine::Session;

    use super::*;
    use crate::Services;

    type Written = Rc<RefCell<Vec<(String, Vec<u8>)>>>;

    fn app() -> (VectorcraftApp, Written) {
        let written = Written::default();
        let w = written.clone();
        let services = Services {
            write: Some(Box::new(move |p: &str, b: &[u8]| {
                w.borrow_mut().push((p.to_string(), b.to_vec()));
                Ok(())
            })),
            ..Default::default()
        };
        let mut app = VectorcraftApp::new(Session::new(), services);
        app.session.execute("file.new", &json!({ "width": 60, "height": 40 })).unwrap();
        app.session.execute("shape.rectangle", &json!({ "x": 5, "y": 5, "width": 20, "height": 10 })).unwrap();
        (app, written)
    }

    #[test]
    fn a_plain_call_opens_the_dialog_and_writes_nothing() {
        let (mut app, written) = app();
        app.run("file.exportSplit", json!({})).unwrap();
        let d = app.ui.dialog.clone().expect("the dialog opens");
        assert_eq!(d.kind, crate::dialogs::split_export::KIND);
        assert_eq!(d.f64("columns", 0.0), 2.0);
        assert_eq!(d.f64("rows", 0.0), 2.0);
        assert_eq!(d.f64("overlap", 0.0), 3.0);
        assert_eq!(d.fields.get("crosses"), Some(&json!(true)));
        assert!(written.borrow().is_empty(), "nothing is written before Export…");
    }

    #[test]
    fn export_go_writes_the_zip_of_pieces() {
        let (mut app, written) = app();
        app.services.pick_save = Some(Box::new(|_: &FilePick| Some("/tmp/pieces.zip".into())));
        let r = app.run("file.exportSplit", json!({ "__go": true, "columns": 2, "rows": 2 })).unwrap();
        assert_eq!(r["path"], "/tmp/pieces.zip");
        assert_eq!(r["files"].as_array().map(Vec::len), Some(4), "{r}");
        let w = written.borrow();
        assert_eq!(w[0].0, "/tmp/pieces.zip");
        assert!(w[0].1.starts_with(b"PK"), "a zip");
    }

    #[test]
    fn cancelling_the_panel_writes_nothing() {
        let (mut app, written) = app();
        app.services.pick_save = Some(Box::new(|_: &FilePick| None));
        assert!(app.run("file.exportSplit", json!({ "__go": true })).is_err());
        assert!(written.borrow().is_empty());
    }
}

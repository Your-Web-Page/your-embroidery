//! Your Embroidery: Digitize Text. Text in any installed computer font (a web font installed on the
//! machine, for example) becomes satin lettering: each glyph is outlined (Type → Create Outlines)
//! and every outline is turned into Satin Rails along its spine (Convert to Satin Rails), in the
//! text's colour. One undo step.

use serde_json::{Value, json};

use crate::Session;
use crate::cmd::Result;
use crate::cmd::menucmds::{run_raw, squash};
use crate::cmd::typecmd::text_targets;

const C: &str = "stitch.digitizeText";

pub(super) fn digitize_text(s: &mut Session, p: &Value) -> Result<Value> {
    let texts = text_targets(s, p, C)?;
    let text_ids: Vec<u64> = texts.iter().map(|i| i.0).collect();
    let from = s.doc()?.history.undo.len();
    let outlined = run_raw(s, "type.createOutlines", &json!({ "ids": text_ids }))?;
    let converted = match run_raw(s, "stitch.convertToSatin", &json!({})) {
        Ok(v) => v,
        Err(e) => {
            // The text is outlined but nothing could be sewn: keep the outlines as one step and
            // say why, instead of leaving the user with a half-done change and an error.
            squash(s, from, "Digitize Text");
            return Ok(json!({
                "ids": [],
                "outlined": outlined["ids"],
                "skipped": text_ids,
                "warning": format!("The text was outlined, but no letter could be digitized: {e}"),
            }));
        }
    };
    squash(s, from, "Digitize Text");
    let mut out = converted;
    out["outlined"] = outlined["ids"].clone();
    Ok(out)
}

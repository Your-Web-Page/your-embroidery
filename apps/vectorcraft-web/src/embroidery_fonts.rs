//! The embroidery font library in the browser: `embroidery-fonts/web.json` lists the fonts (a small
//! file, so the font list shows at once), and a font's glyph files are fetched the first time it is
//! chosen ([`your_embroidery_fonts::library::request`]). A font that fails is logged: the app runs without
//! it. Copied beside the site by the packaging job (`scripts/inkstitch-fonts.sh --out …`).

use std::cell::RefCell;

use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::JsFuture;
use your_embroidery_fonts::font::bytes_text;
use your_embroidery_fonts::{Font, FontInfo, library};

/// Where the packaged library sits, beside the page.
const ROOT: &str = "embroidery-fonts/";

thread_local! {
    /// The context to repaint when a font arrives.
    static CTX: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    /// Fonts being fetched now, so a frame by frame request starts one fetch.
    static FETCHING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// List the fonts the site has, and fetch one when the library asks for it.
pub fn init(ctx: egui::Context) {
    CTX.with(|c| *c.borrow_mut() = Some(ctx));
    library::set_fetcher(fetch);
    wasm_bindgen_futures::spawn_local(async {
        match get("web.json").await {
            Ok(bytes) => match serde_json::from_slice::<Listing>(&bytes) {
                Ok(list) => {
                    let n = list.fonts.len();
                    library::set_remote(list.fonts.into_iter().map(|f| library::Remote { id: f.id, info: f.info, summary: f.summary }).collect());
                    log::info!("embroidery fonts: {n} listed");
                }
                Err(e) => log::warn!("embroidery fonts: web.json: {e}"),
            },
            // A site built without the library: the lettering fonts are the built-in ones.
            Err(e) => log::info!("embroidery fonts: none beside the page ({e})"),
        }
    });
}

#[derive(serde::Deserialize)]
struct Listing {
    fonts: Vec<Row>,
}

#[derive(serde::Deserialize)]
struct Row {
    id: String,
    #[serde(default)]
    info: FontInfo,
    #[serde(default)]
    summary: Option<your_embroidery_fonts::Summary>,
}

/// Fetch font `id`'s files and add it to the library.
fn fetch(id: &str) {
    if library::is_loaded(id) || FETCHING.with(|f| f.borrow().iter().any(|x| x == id)) {
        return;
    }
    FETCHING.with(|f| f.borrow_mut().push(id.to_string()));
    let id = id.to_string();
    wasm_bindgen_futures::spawn_local(async move {
        let result = load(&id).await;
        FETCHING.with(|f| f.borrow_mut().retain(|x| x != &id));
        match result {
            Ok(font) => {
                library::insert(font);
                log::info!("embroidery font {id}: loaded");
                if let Some(ctx) = CTX.with(|c| c.borrow().clone()) {
                    ctx.request_repaint();
                }
            }
            Err(e) => log::warn!("embroidery font {id}: {e}"),
        }
    });
}

/// The font's `font.json` and its `ltr.svg`, from the packaged library (both may be gzipped).
async fn load(id: &str) -> Result<Font, String> {
    let dir = format!("{ROOT}{}/", encode(id));
    let info = match get(&format!("{dir}font.json.gz")).await {
        Ok(bytes) => bytes_text("font.json.gz", &bytes)?,
        Err(_) => bytes_text("font.json", &get(&format!("{dir}font.json")).await?)?,
    };
    let info = FontInfo::parse(&info)?;
    let svg = match get(&format!("{dir}ltr.svg.gz")).await {
        Ok(bytes) => bytes_text("ltr.svg.gz", &bytes)?,
        Err(_) => bytes_text("ltr.svg", &get(&format!("{dir}ltr.svg")).await?)?,
    };
    let mut font = Font::from_parts(id, info, &[svg])?;
    if font.info.name.is_empty() {
        font.info.name = id.to_string();
    }
    Ok(font)
}

/// GET a file beside the page.
async fn get(path: &str) -> Result<Vec<u8>, String> {
    let url = format!("{ROOT}{path}");
    let window = web_sys::window().ok_or("no window")?;
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str(&url)).await.map_err(js)?.dyn_into().map_err(js)?;
    if !response.ok() {
        return Err(format!("HTTP {} for {url}", response.status()));
    }
    let buffer = JsFuture::from(response.array_buffer().map_err(js)?).await.map_err(js)?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// A font folder's name as a URL path: the packaged ids are letters, digits and underscores.
fn encode(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

fn js(e: wasm_bindgen::JsValue) -> String {
    format!("{e:?}")
}

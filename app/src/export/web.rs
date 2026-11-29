//! Saving the game's files on the web page: the bricks as a world or a
//! prefab, handed to the browser to save where the user chooses.
//!
//! A web page can put no file on the clipboard, and the game takes a prefab
//! from the clipboard only as a file, so the page saves the prefab as a
//! file to take into the game, as the desktop does on macOS and Linux.
//!
//! The page never names a folder or a path. In Chrome and Edge the
//! browser's own save dialog asks where the file goes
//! (<https://developer.mozilla.org/en-US/docs/Web/API/Window/showSaveFilePicker>),
//! and elsewhere the browser downloads it as it downloads any file. The
//! file's name is made by [`save::file_stem`], as on the desktop, and the
//! bytes are the page's own: nothing from outside the page is read.

use super::save;
use crate::editor::Build;
use crate::text::words;
use std::cell::RefCell;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

// The save dialog and the file it writes. web-sys has these only behind
// `--cfg=web_sys_unstable_apis`, which every build would have to pass, and
// which a workflow's own RUSTFLAGS would drop; these four are all the page
// uses, declared as the browser defines them.
// https://developer.mozilla.org/en-US/docs/Web/API/File_System_API
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_name = showSaveFilePicker)]
    fn show_save_file_picker(options: &js_sys::Object) -> Result<js_sys::Promise, JsValue>;

    type FileHandle;
    #[wasm_bindgen(method, js_name = createWritable)]
    fn create_writable(this: &FileHandle) -> js_sys::Promise;

    type Writable;
    #[wasm_bindgen(method, catch)]
    fn write(this: &Writable, data: &js_sys::Uint8Array) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(method)]
    fn close(this: &Writable) -> js_sys::Promise;
}

/// The build as a world file called after `name`: the file's name and its
/// bytes. The world is written to a database in memory, the same way the
/// desktop writes one to a file (see [`save::world_entries`]), and its
/// bytes taken from there.
pub fn world(build: &Build, name: &str) -> Result<(String, Vec<u8>), String> {
    if build.is_empty() {
        return Err(words!("export", "nothing_to_save"));
    }
    let stem = save::file_stem(name);
    let file = format!("{stem}.brdb");
    let failed = |why: &dyn std::fmt::Display| words!("export", "write_failed", file = file, why = why);
    let entries = save::world_entries(build, &stem, |_| {})?;
    let mut world = brdb::Brdb::new_memory().map_err(|e| failed(&e))?;
    world.write_pending(save::REVISION, entries).map_err(|e| failed(&e))?;
    let bytes = world.conn.serialize("main").map_err(|e| failed(&e))?.to_vec();
    Ok((file, bytes))
}

/// The build as a prefab file: the file's name and its bytes.
pub fn prefab(build: &Build) -> Result<(String, Vec<u8>), String> {
    if build.is_empty() {
        return Err(words!("export", "nothing_to_save"));
    }
    Ok((super::PREFAB_FILE.to_string(), super::prefab_bytes(build)?))
}

/// Hands `bytes` to the browser to save as `file`. Once it is saved,
/// `done` is said in the panel's notices, or why it was not (see
/// [`said`]); nothing is said if the user closes the dialog.
pub fn offer(ctx: &egui::Context, file: String, bytes: Vec<u8>, done: String) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let said = match save_as(&file, &bytes).await {
            Ok(true) => Ok(done),
            Ok(false) => return,
            Err(why) => Err(words!("export", "unsaved", file = file, why = why)),
        };
        ctx.data_mut(|data| data.insert_temp(said_id(), Some(said)));
        ctx.request_repaint();
    });
}

/// What the last save that finished has to say, once.
pub fn said(ctx: &egui::Context) -> Option<Result<String, String>> {
    ctx.data_mut(|data| data.remove_temp::<Option<Result<String, String>>>(said_id())).flatten()
}

fn said_id() -> egui::Id {
    egui::Id::unique("web save said")
}

/// Saves `bytes` as `file` where the user chooses: through the save dialog
/// where the browser has one, and otherwise, or where the browser will not
/// open it now, as a download. `false` if the user closed the dialog.
async fn save_as(file: &str, bytes: &[u8]) -> Result<bool, String> {
    let window = web_sys::window().ok_or_else(|| words!("export", "no_window"))?;
    let has_dialog = js_sys::Reflect::has(&window, &"showSaveFilePicker".into()).unwrap_or(false);
    if has_dialog {
        let options = js_sys::Object::new();
        js_sys::Reflect::set(&options, &"suggestedName".into(), &file.into()).map_err(said_by)?;
        let chosen = match show_save_file_picker(&options) {
            Ok(promise) => JsFuture::from(promise).await,
            Err(refused) => Err(refused),
        };
        match chosen {
            Ok(handle) => return write(handle.unchecked_into(), bytes).await.map(|()| true),
            // The user closed the dialog.
            Err(why) if name_of(&why).as_deref() == Some("AbortError") => return Ok(false),
            // Refused for another reason, such as too long since the click
            // that asked for it: downloaded instead.
            Err(_) => {},
        }
    }
    download(&window, file, bytes)?;
    Ok(true)
}

/// Writes `bytes` to the file the save dialog chose, whole: the browser
/// puts the file in place only when it is closed.
async fn write(handle: FileHandle, bytes: &[u8]) -> Result<(), String> {
    let writable: Writable = JsFuture::from(handle.create_writable()).await.map_err(said_by)?.unchecked_into();
    let data = js_sys::Uint8Array::from(bytes);
    JsFuture::from(writable.write(&data).map_err(said_by)?).await.map_err(said_by)?;
    JsFuture::from(writable.close()).await.map_err(said_by)?;
    Ok(())
}

thread_local! {
    /// The address of the last file downloaded, let go when the next is
    /// made: the browser has the file once its download starts, and one
    /// file kept is cheaper than a timer to let each go.
    static DOWNLOADED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Downloads `bytes` as `file`, as a link to them with the `download`
/// attribute does when clicked. The link is never put in the page.
/// https://developer.mozilla.org/en-US/docs/Web/HTML/Element/a#download
fn download(window: &web_sys::Window, file: &str, bytes: &[u8]) -> Result<(), String> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let kind = web_sys::BlobPropertyBag::new();
    kind.set_type("application/octet-stream");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &kind).map_err(said_by)?;
    let address = web_sys::Url::create_object_url_with_blob(&blob).map_err(said_by)?;
    let document = window.document().ok_or_else(|| words!("export", "no_window"))?;
    let link: web_sys::HtmlAnchorElement = document.create_element("a").map_err(said_by)?.unchecked_into();
    link.set_href(&address);
    link.set_download(file);
    link.click();
    if let Some(last) = DOWNLOADED.with(|kept| kept.replace(Some(address))) {
        let _ = web_sys::Url::revoke_object_url(&last);
    }
    Ok(())
}

/// What a browser's error says: its message, or the error as written.
fn said_by(why: JsValue) -> String {
    let message = js_sys::Reflect::get(&why, &"message".into()).ok().and_then(|m| m.as_string());
    message.unwrap_or_else(|| format!("{why:?}"))
}

/// A browser error's name, such as `AbortError`.
fn name_of(why: &JsValue) -> Option<String> {
    js_sys::Reflect::get(why, &"name".into()).ok().and_then(|name| name.as_string())
}

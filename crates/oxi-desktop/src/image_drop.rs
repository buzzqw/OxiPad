//! Immagini trascinate sulla finestra, come `dropEvent` dell'upstream: in
//! LaTeX aprono l'assistente figura, in Markdown vengono copiate in `assets`
//! e collegate con un percorso relativo.

use std::path::Path;
use std::time::SystemTime;

use super::*;
use include_list::Lang;

const EXTS: [&str; 11] = [
    "png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "webp", "svg", "pdf", "eps",
];

/// `None` se il file va semplicemente aperto.
pub fn handle(state: &mut State, path: &Path) -> Option<Task<Msg>> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    if !EXTS.contains(&ext.as_str()) || !path.is_file() {
        return None;
    }
    let document = active_path(state);
    let mode = state.active_editor()?.highlight_mode();
    match include_list::lang_of(document.as_deref(), mode)? {
        Lang::Latex => {
            let file = include_list::relative(state, path);
            Some(bar_dialogs::open_latex_image(state, file))
        }
        Lang::Markdown => {
            if let Err(error) = copy_and_link(state, path, &ext) {
                state.status = format!("Impossibile copiare l'immagine: {error}");
            }
            Some(Task::none())
        }
    }
}

fn copy_and_link(state: &mut State, source: &Path, ext: &str) -> std::io::Result<()> {
    use std::hash::{Hash, Hasher};
    let base = match active_path(state).and_then(|path| path.parent().map(Path::to_path_buf)) {
        Some(dir) => dir,
        None => std::env::current_dir()?,
    };
    let stem = source
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (source, SystemTime::now()).hash(&mut hasher);
    let name = format!("{stem}-{:08x}.{ext}", hasher.finish() as u32);
    std::fs::create_dir_all(base.join("assets"))?;
    std::fs::copy(source, base.join("assets").join(&name))?;
    let relative = format!("assets/{name}");
    let snippet = format!("![{stem}]({relative})");
    state.edit_with(|text, sel| Some(textops::insert(text, sel, &snippet, None)));
    state.status = format!("Immagine copiata in {relative}");
    Ok(())
}

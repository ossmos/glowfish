//! The copy button: puts the current view on the system clipboard in the configured format.

use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::ClipboardFormat;
use crate::report::{ReportBusy, ViewerReport};

/// The connection to the system clipboard, opened on the first copy. It stays open: on Linux the
/// copied content is served by this process and would be lost when the connection closes, unless
/// a clipboard manager takes it over. Shared with the threads that render the copied images.
#[derive(Resource, Default, Clone)]
pub(crate) struct SystemClipboard(Arc<Mutex<Option<arboard::Clipboard>>>);

impl SystemClipboard {
    /// Copies `image` as an image without alpha, the same pixels as a saved PNG.
    fn set_image(&self, image: &Image) -> Result<String, String> {
        let image = image
            .clone()
            .try_into_dynamic()
            .map_err(|e| format!("cannot copy the image: {e}"))?;
        // drop the alpha channel like `save_png`, then give the clipboard opaque RGBA
        let image = image.to_rgb8();
        let (width, height) = image.dimensions();
        let data = arboard::ImageData {
            width: width as usize,
            height: height as usize,
            bytes: image
                .pixels()
                .flat_map(|p| [p[0], p[1], p[2], u8::MAX])
                .collect::<Vec<u8>>()
                .into(),
        };
        let mut clipboard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let result = match clipboard.as_mut() {
            Some(clipboard) => clipboard.set_image(data),
            None => arboard::Clipboard::new().and_then(|mut opened| {
                let result = opened.set_image(data);
                *clipboard = Some(opened);
                result
            }),
        };
        result
            .map(|()| format!("copied the view ({width} x {height}) to the clipboard"))
            .map_err(|e| format!("cannot copy to the clipboard: {e}"))
    }
}

/// Observer of the copy button.
pub(crate) fn copy(
    activate: On<Activate>,
    view: ViewerReport,
    clipboard: Res<SystemClipboard>,
    busy: Query<&ReportBusy>,
) {
    let Ok(busy) = busy.get(activate.entity) else {
        return;
    };
    let clipboard = clipboard.clone();
    match view.config.clipboard {
        ClipboardFormat::Png => view.spawn(busy, move |image| clipboard.set_image(&image)),
    }
}

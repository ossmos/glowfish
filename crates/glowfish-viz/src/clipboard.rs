//! The copy button: puts the window on the system clipboard in the configured format.

use std::sync::Mutex;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::ui_widgets::Activate;

use crate::{ClipboardFormat, VisualizationConfig};

/// The connection to the system clipboard, opened on the first copy. It stays open: on Linux the
/// copied content is served by this process and would be lost when the connection closes, unless
/// a clipboard manager takes it over.
#[derive(Resource, Default)]
pub(crate) struct SystemClipboard(Mutex<Option<arboard::Clipboard>>);

impl SystemClipboard {
    fn set_image(&self, image: arboard::ImageData) -> Result<(), arboard::Error> {
        let mut clipboard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if clipboard.is_none() {
            *clipboard = Some(arboard::Clipboard::new()?);
        }
        clipboard.as_mut().expect("opened above").set_image(image)
    }
}

/// Observer of the copy button.
pub(crate) fn copy(_: On<Activate>, mut commands: Commands, config: Res<VisualizationConfig>) {
    match config.clipboard {
        ClipboardFormat::Png => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(copy_image);
        }
    }
}

fn copy_image(captured: On<ScreenshotCaptured>, clipboard: Res<SystemClipboard>) {
    let image = match captured.image.clone().try_into_dynamic() {
        Ok(image) => image.to_rgba8(),
        Err(e) => {
            error!("cannot copy the screenshot: {e}");
            return;
        }
    };
    let (width, height) = image.dimensions();
    let data = arboard::ImageData {
        width: width as usize,
        height: height as usize,
        bytes: image.into_raw().into(),
    };
    match clipboard.set_image(data) {
        Ok(()) => info!("copied the window ({width} x {height}) to the clipboard"),
        Err(e) => error!("cannot copy to the clipboard: {e}"),
    }
}

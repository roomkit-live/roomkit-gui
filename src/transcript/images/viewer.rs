//! Inspect the selected conversation attachment and export its stored PNG.
use crate::{state::State, theme::primary, view::body};
use roomkit_tui::protocol::{ConversationId, ImageReference};
use rune::{El, FileDialogOptions, Image, SurfaceFit, Tx, el, row};
use rune_kit::{Dialog, Kit};
use std::{
    io::{self, Write},
    path::Path,
    sync::{Arc, OnceLock, atomic::Ordering},
};

/// Strings for opening, inspecting and saving an image in the transcript.
#[derive(Clone, Copy)]
pub struct ImagePreviewLabels {
    /// Help on a clickable thumbnail.
    pub open: &'static str,
    /// Accessible name for the dialog's close button.
    pub close: &'static str,
    /// Save button and native file dialog title.
    pub save: &'static str,
    /// Status while reading the attachment.
    pub loading: &'static str,
    /// The stored image could not be opened.
    pub unavailable: &'static str,
    /// The selected destination could not be written.
    pub save_error: &'static str,
}

impl Default for ImagePreviewLabels {
    fn default() -> Self {
        Self {
            open: "Enlarge image",
            close: "Close preview",
            save: "Save as…",
            loading: "Opening image…",
            unavailable: "This image could not be opened.",
            save_error: "Could not save the image. Choose another destination.",
        }
    }
}

struct Original {
    bytes: Arc<[u8]>,
    image: Image,
}

pub(crate) struct Viewer {
    name: String,
    original: Arc<OnceLock<Option<Original>>>,
    saved: Option<Arc<OnceLock<bool>>>,
}

pub(super) fn open(s: &mut State, room: &ConversationId, file: &ImageReference) {
    if s.modal()
        || !s
            .session
            .snapshot()
            .is_some_and(|snap| &snap.conversation == room)
    {
        return;
    }
    let Some(previews) = &mut s.previews else {
        return;
    };
    let original = Arc::new(OnceLock::new());
    previews.viewer = Some(Viewer {
        name: file.name.clone(),
        original: original.clone(),
        saved: None,
    });
    let (room, reference) = (room.clone(), file.reference.clone());
    let (reader, cache, updated) = (
        previews.reader.clone(),
        previews.cache.clone(),
        previews.updated.clone(),
    );
    let pending = Arc::downgrade(&original);
    if rune::task::spawn("open conversation image", move || {
        let value = reader.read(room.as_str(), &reference).and_then(|data| {
            let bytes: Arc<[u8]> = data.into();
            let image = cache.load_scaled(bytes.clone(), 1280., 2.);
            image.wait().ok()?;
            Some(Original { bytes, image })
        });
        if let Some(slot) = pending.upgrade() {
            let _ = slot.set(value);
            updated.store(true, Ordering::Release);
        }
    })
    .is_err()
    {
        let _ = original.set(None);
    }
}

pub(crate) fn overlay(s: &State, width: f32, height: f32, k: &Kit, layer: &mut Vec<El>) {
    let Some(v) = s.previews.as_ref().and_then(|p| p.viewer.as_ref()) else {
        return;
    };
    let labels = s.presentation.image_labels;
    let original = v.original.get();
    let content = match original {
        Some(Some(asset)) => el()
            .w_full()
            .min_h(0.)
            .grow(1.)
            .pixels_fit(asset.image.pixels(), SurfaceFit::Fit)
            .role("img")
            .label(&v.name),
        Some(None) => body(labels.unavailable),
        None => body(labels.loading),
    };
    let mut footer = row().w_full().gap(8.).center_y().justify_end();
    if v.saved.as_ref().and_then(|saved| saved.get()) == Some(&false) {
        footer = footer.child(body(labels.save_error).min_w(0.).grow(1.));
    }
    let saving = v.saved.as_ref().is_some_and(|saved| saved.get().is_none());
    footer = footer.child(
        primary(labels.save)
            .disabled(saving || !matches!(original, Some(Some(_))))
            .on_press_tx(choose_destination)
            .build(k)
            .key("save-conversation-image"),
    );
    Dialog::new("conversation-image-preview", &v.name)
        .open(true)
        .width((width - 32.).clamp(1., 1280.))
        .height((height - 48.).clamp(1., 960.))
        .layer_margin(12.)
        .body_scrollable(false)
        .close_label(labels.close)
        .click_outside(true)
        .child(content)
        .footer(footer)
        .on_close(|s: &mut State| {
            if let Some(p) = &mut s.previews {
                p.viewer = None;
            }
        })
        .build(k, layer);
}

fn choose_destination(s: &mut State, tx: &mut Tx) {
    let Some(v) = s.previews.as_ref().and_then(|p| p.viewer.as_ref()) else {
        return;
    };
    let Some(Some(asset)) = v.original.get() else {
        return;
    };
    let bytes = asset.bytes.clone();
    let selected = Arc::downgrade(&v.original);
    let name = Path::new(&v.name).file_name().unwrap_or("Image".as_ref());
    let options = FileDialogOptions {
        title: s.presentation.image_labels.save.into(),
        file_name: Some(
            Path::new(name)
                .with_extension("png")
                .to_string_lossy()
                .into_owned(),
        ),
        ..FileDialogOptions::new().filter("PNG", &["png"])
    };
    tx.save_file(options, move |s: &mut State, result, _| {
        let Some(p) = &mut s.previews else { return };
        let Some(v) = &mut p.viewer else { return };
        if !selected.ptr_eq(&Arc::downgrade(&v.original)) {
            return;
        }
        let path = match result {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(_) => {
                v.saved = Some(Arc::new(OnceLock::from(false)));
                return;
            }
        };
        let saved = Arc::new(OnceLock::new());
        v.saved = Some(saved.clone());
        let done = saved.clone();
        let updated = p.updated.clone();
        if rune::task::spawn("save conversation image", move || {
            let _ = done.set(write_png(&path, &bytes).is_ok());
            updated.store(true, Ordering::Release);
        })
        .is_err()
        {
            let _ = saved.set(false);
        }
    });
}

fn write_png(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.persist(path)?;
    Ok(())
}

//! Resolve visible thumbnails on a worker and release them when the user scrolls away.
pub(crate) mod viewer;
use crate::{state::State, theme::*};
use roomkit_tui::{
    ImageReader,
    protocol::{ConversationId, ImageReference, Message, MessageImages},
};
use rune::{El, Image, ImageCache, SurfaceFit, col, el, icon, row};
use rune_kit::glyphs;
use std::{
    collections::HashMap,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

pub(crate) struct Previews {
    reader: Arc<dyn ImageReader>,
    cache: Arc<ImageCache>,
    slots: HashMap<String, Arc<OnceLock<Option<Image>>>>,
    updated: Arc<AtomicBool>,
    pub(crate) viewer: Option<viewer::Viewer>,
}

impl Previews {
    pub fn new(reader: Arc<dyn ImageReader>, cache: Arc<ImageCache>) -> Self {
        Self {
            reader,
            cache,
            slots: HashMap::new(),
            updated: Arc::default(),
            viewer: None,
        }
    }

    pub fn changed(&self) -> bool {
        self.updated.swap(false, Ordering::AcqRel)
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.viewer = None;
    }

    fn visible(&mut self, key: &str, room: &ConversationId, reference: &str, on: bool) {
        if !on {
            self.slots.remove(key);
            return;
        }
        if self.slots.contains_key(key) {
            return;
        }
        let cell = Arc::new(OnceLock::new());
        let weak = Arc::downgrade(&cell);
        self.slots.insert(key.into(), cell);
        let (reader, cache, updated) = (
            self.reader.clone(),
            self.cache.clone(),
            self.updated.clone(),
        );
        let (room, reference) = (room.clone(), reference.to_owned());
        let _ = rune::task::spawn("conversation thumbnail", move || {
            if weak.strong_count() == 0 {
                return;
            }
            let image = reader.read(room.as_str(), &reference).and_then(|bytes| {
                let image = cache.load_scaled(bytes, 224., 2.);
                image.wait().ok().map(|_| image)
            });
            if let Some(cell) = weak.upgrade() {
                let _ = cell.set(image);
                updated.store(true, Ordering::Release);
            }
        });
    }
}

pub(super) fn gallery(
    s: &State,
    room: &ConversationId,
    message: &Message,
    images: &MessageImages,
) -> El {
    let mut tiles = row()
        .key("attachments")
        .w_full()
        .min_w(0.)
        .gap(6.)
        .flex_wrap();
    for (index, file) in images.files.iter().enumerate() {
        let key = format!(
            "attachment-{room}-{}-{index}-{}",
            message.id, file.reference
        );
        tiles = tiles.child(tile(s, room, file, key, images.files.len() == 1));
    }
    tiles
}

fn tile(s: &State, room: &ConversationId, file: &ImageReference, key: String, single: bool) -> El {
    let image = s
        .previews
        .as_ref()
        .and_then(|p| p.slots.get(&key))
        .and_then(|cell| cell.get())
        .and_then(Option::as_ref);
    let (max_w, max_h) = if single { (224., 180.) } else { (134., 112.) };
    let tile = el().key(key.clone()).min_w(0.).radius(8.);
    let tile = if let Some(image) = image {
        let [w, h] = image.intrinsic_size().unwrap_or([max_w, max_h]);
        let scale = (max_w / w.max(1.)).min(max_h / h.max(1.)).min(1.);
        let (room, file) = (room.clone(), file.clone());
        tile.size((w * scale).max(1.), (h * scale).max(1.))
            .pixels_fit(image.pixels(), SurfaceFit::Fit)
            .role("button")
            .cursor(rune::Cursor::ZoomIn)
            .focusable(true)
            .label(&file.name)
            .help(s.presentation.image_labels.open)
            .on_press(move |s: &mut State| viewer::open(s, &room, &file))
    } else {
        tile.size(max_w, max_h)
            .role("img")
            .label(&file.name)
            .center()
            .child(
                col()
                    .gap(5.)
                    .px(8.)
                    .items_center()
                    .a11y_hidden()
                    .child(icon(&glyphs::FILE_IMAGE, 20.).color(*MUTED))
                    .child(caption(&file.name).truncate()),
            )
    };
    let room = room.clone();
    let reference = file.reference.clone();
    tile.on_visible(move |s: &mut State, on, _| {
        if s.session
            .snapshot()
            .is_some_and(|snap| snap.conversation == room)
            && let Some(previews) = &mut s.previews
        {
            previews.visible(&key, &room, &reference, on);
        }
    })
}

#[cfg(test)]
mod tests;

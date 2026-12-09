//! Resolve visible thumbnails on a worker and release them when the user scrolls away.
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
}

impl Previews {
    pub fn new(reader: Arc<dyn ImageReader>, cache: Arc<ImageCache>) -> Self {
        Self {
            reader,
            cache,
            slots: HashMap::new(),
            updated: Arc::default(),
        }
    }

    pub fn changed(&self) -> bool {
        self.updated.swap(false, Ordering::AcqRel)
    }

    pub fn clear(&mut self) {
        self.slots.clear();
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
    let (width, height) = if single { (224., 146.) } else { (134., 96.) };
    let mut tile = el()
        .key(key.clone())
        .size(width, height)
        .min_w(0.)
        .radius(8.)
        .border(1., *LINE)
        .fill(*RAIL)
        .role("img")
        .label(&file.name)
        .help(&file.name);
    let image = s
        .previews
        .as_ref()
        .and_then(|p| p.slots.get(&key))
        .and_then(|cell| cell.get())
        .and_then(Option::as_ref);
    tile = if let Some(image) = image {
        tile.pixels_fit(image.pixels(), SurfaceFit::Fit)
    } else {
        tile.center().child(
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
mod tests {
    use super::*;
    use roomkit_tui::protocol::{Actor, Event, Item, Snapshot};
    use rune::{Env, Runtime};

    #[derive(Debug)]
    struct Reader;
    impl ImageReader for Reader {
        fn read(&self, room: &str, reference: &str) -> Option<Vec<u8>> {
            (room == "test" && reference == "attachment://photo")
                .then(|| include_bytes!("../../assets/roomkit-mark-512.png").to_vec())
        }
    }

    #[test]
    fn a_visible_thumbnail_keeps_the_typed_words_and_releases_pixels_on_switch() {
        let mut snapshot = Snapshot::new("test", "Photos", Actor::new("agent", "Assistant"));
        snapshot.local_actor = Some("me".into());
        let words = "Écrit : [Media: une citation]";
        let mut message =
            Message::new("item", "me", format!("{words}\n[Media: Image 1 · 512×512]"));
        message.images = Some(MessageImages {
            text_end: words.len(),
            files: vec![ImageReference {
                reference: "attachment://photo".into(),
                name: "photo.png".into(),
            }],
        });
        snapshot.items.push(Item::Message(message));
        let mut state = State::default();
        state.apply(Event::Snapshot(snapshot));
        state.previews = Some(Previews::new(
            Arc::new(Reader),
            Arc::new(ImageCache::new(Arc::new(|| {}))),
        ));
        let mut rt = Runtime::new(state, crate::view::window, (900., 600.), Env::new(true, 1.));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            rt.frame(0.);
            if rt
                .state
                .previews
                .as_ref()
                .unwrap()
                .slots
                .values()
                .any(|s| s.get().is_some_and(Option::is_some))
            {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        rt.invalidate();
        rt.frame(0.);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.role == "img" && e.label.as_deref() == Some("photo.png"))
        );
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some(words))
        );
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.text.as_deref().is_some_and(|t| t.contains("512×512")))
        );
        rt.state.apply(Event::Snapshot(Snapshot::new(
            "other",
            "Other",
            Actor::new("agent", "Assistant"),
        )));
        assert!(rt.state.previews.as_ref().unwrap().slots.is_empty());
    }
}

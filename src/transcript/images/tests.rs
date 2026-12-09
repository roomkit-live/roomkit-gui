use super::*;
use roomkit_tui::protocol::{Actor, Event, Item, Snapshot};
use rune::{Env, Runtime};

fn landscape() -> &'static [u8] {
    static PNG: OnceLock<Vec<u8>> = OnceLock::new();
    PNG.get_or_init(|| {
        let mut data = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(1280, 720)
            .write_to(&mut data, image::ImageFormat::Png)
            .unwrap();
        data.into_inner()
    })
}

#[derive(Debug)]
struct Reader;
impl ImageReader for Reader {
    fn read(&self, room: &str, reference: &str) -> Option<Vec<u8>> {
        (room == "test" && reference == "attachment://photo").then(|| landscape().to_vec())
    }
}

fn conversation() -> Runtime<State> {
    let mut snapshot = Snapshot::new("test", "Photos", Actor::new("agent", "Assistant"));
    snapshot.local_actor = Some("me".into());
    let words = "Écrit : [Media: une citation]";
    let mut message = Message::new("item", "me", format!("{words}\n[Media: Image 1 · 512×512]"));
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
        rt.frame(1. / 30.);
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
    rt.frame(1. / 30.);
    rt
}

#[test]
fn a_visible_thumbnail_keeps_the_typed_words_and_releases_pixels_on_switch() {
    let mut rt = conversation();
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.role == "button" && e.label.as_deref() == Some("photo.png"))
    );
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Écrit : [Media: une citation]"))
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

#[test]
fn a_photo_opens_at_its_aspect_ratio_and_saves_the_stored_png() {
    let mut rt = conversation();
    let tile = rt
        .elements()
        .into_iter()
        .find(|e| e.role == "button" && e.label.as_deref() == Some("photo.png"))
        .unwrap();
    assert_eq!(&tile.target[2..], &[224., 126.]);
    assert!(tile.border_color.is_none());
    let press = |rt: &mut Runtime<State>, key: &str| {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1. / 30.);
    };
    let key = tile.key.unwrap();
    press(&mut rt, &key);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        rt.invalidate();
        rt.frame(1. / 30.);
        if rt.elements().iter().any(|e| {
            e.role == "img"
                && e.label.as_deref() == Some("photo.png")
                && e.rect[2] > 224.
                && e.rect[3] > 126.
        }) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "enlarged photo missing"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let save = "save-conversation-image";
    press(&mut rt, save);
    let (kind, options) = rt.file_dialog().unwrap();
    assert_eq!(kind, rune::FileDialogKind::Save);
    assert_eq!(options.file_name.as_deref(), Some("photo.png"));
    rt.resolve_save_file_dialog(None).unwrap();
    rt.frame(1. / 30.);
    press(&mut rt, save);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("copie.png");
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(1. / 30.);
    while !path.exists() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(std::fs::read(&path).unwrap(), landscape());
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: Default::default(),
    });
    rt.frame(1. / 30.);
    assert!(rt.state.previews.as_ref().unwrap().viewer.is_none());
    assert!(rt.find(&key).is_some());
}

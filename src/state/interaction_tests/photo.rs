use super::*;
use crate::photo::{Review, Source};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

fn click(rt: &mut Runtime<State>, key: &str) {
    rt.invalidate();
    rt.frame(0.);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
}

#[test]
fn camera_menu_reviews_retakes_and_only_stages_an_explicit_choice() {
    let mut snap = Snapshot::new("first", "Project", Actor::new("agent", "Agent"));
    snap.can_attach_images = true;
    let (mut s, host) = state(snap);
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    s.presentation.photo = Some(Source {
        labels: crate::PhotoLabels {
            menu: "Attach",
            file: "File",
            take: "Take photo",
            waiting: "Camera",
            preview: "Preview",
            retake: "Retake",
            attach: "Use photo",
            cancel: "Cancel",
        },
        capture: Arc::new(move |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(include_bytes!("../../../assets/roomkit-mark-512.png").to_vec())
        }),
    });
    let mut rt = Runtime::new(s, crate::view::window, (1000., 740.), Env::new(true, 1.));
    click(&mut rt, "attach-image");
    assert!(rt.find("choose-image-file").is_some());
    click(&mut rt, "take-photo");
    let wait = |rt: &mut Runtime<State>| {
        let end = Instant::now() + Duration::from_secs(3);
        while !matches!(rt.state.photo, Some(Review::Ready(_))) {
            crate::photo::poll(&mut rt.state);
            assert!(Instant::now() < end);
            std::thread::yield_now();
        }
        assert!(rt.state.session.images().is_empty());
    };
    wait(&mut rt);
    click(&mut rt, "retake-photo");
    wait(&mut rt);
    click(&mut rt, "cancel-photo");
    assert!(rt.state.session.images().is_empty());
    click(&mut rt, "attach-image");
    click(&mut rt, "take-photo");
    wait(&mut rt);
    click(&mut rt, "use-photo");
    assert_eq!(rt.state.session.images()[0].name, "Photo.png");
    assert_eq!(count.load(Ordering::SeqCst), 3);
    assert!(host.try_recv().is_err());
}

#[test]
fn changing_room_cancels_the_camera_worker() {
    let mut snap = Snapshot::new("first", "Project", Actor::new("agent", "Agent"));
    snap.can_attach_images = true;
    let (mut s, _) = state(snap);
    let (finished, exited) = std::sync::mpsc::channel();
    s.presentation.photo = Some(Source {
        labels: crate::PhotoLabels::default(),
        capture: Arc::new(move |cancel| {
            assert!(
                cancel
                    .recv_timeout(Duration::from_secs(3))
                    .is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected)
            );
            finished.send(()).unwrap();
            Err("cancelled".into())
        }),
    });
    crate::photo::start(&mut s);
    s.apply(Event::Snapshot(Snapshot::new(
        "second",
        "Project",
        Actor::new("agent", "Agent"),
    )));
    exited.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(s.photo.is_none() && s.session.images().is_empty() && s.session.error().is_none());
}

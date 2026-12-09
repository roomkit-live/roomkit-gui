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
        kind: crate::photo::SourceKind::Still(Arc::new(move |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(include_bytes!("../../../assets/roomkit-mark-512.png").to_vec())
        })),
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
        kind: crate::photo::SourceKind::Still(Arc::new(move |cancel| {
            assert!(
                cancel
                    .recv_timeout(Duration::from_secs(3))
                    .is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected)
            );
            finished.send(()).unwrap();
            Err("cancelled".into())
        })),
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

#[test]
fn camera_stream_waits_for_shutter_and_freezes_the_frame_chosen_by_the_user() {
    use crate::photo::{SourceKind, viewfinder};
    use base64::Engine;
    use std::sync::mpsc;

    let mut snap = Snapshot::new("camera", "Project", Actor::new("agent", "Agent"));
    snap.can_attach_images = true;
    let (mut s, _host) = state(snap);
    let (opened, sink) = mpsc::channel();
    let (stopped, released) = mpsc::channel();
    s.presentation.photo = Some(Source {
        labels: crate::PhotoLabels::default(),
        kind: SourceKind::Viewfinder {
            shutter_label: "Shutter",
            hint: "Draft",
            stream: Arc::new(move |stop, pixels| {
                opened.send(pixels).unwrap();
                let _ = stop.recv();
                stopped.send(()).unwrap();
                Ok(())
            }),
        },
    });
    crate::photo::start(&mut s);
    let pixels = sink.recv_timeout(Duration::from_secs(2)).unwrap();
    let mut rt = Runtime::new(s, viewfinder::window, (560., 450.), Env::new(true, 1.));
    // A changing source must keep the camera active until the shutter is pressed.
    for rgba in [[4, 5, 6, 255], [127, 22, 49, 255]] {
        pixels.set(1, 1, rgba.to_vec());
        crate::photo::poll(&mut rt.state);
        rt.frame(0.);
        assert!(matches!(rt.state.photo, Some(Review::Live(_))));
        assert!(rt.state.session.images().is_empty());
    }
    click(&mut rt, "camera-shutter");
    released.recv_timeout(Duration::from_secs(2)).unwrap();
    pixels.set(1, 1, vec![0, 0, 0, 255]);
    let deadline = Instant::now() + Duration::from_secs(2);
    while !matches!(rt.state.photo, Some(Review::Ready(_))) {
        crate::photo::poll(&mut rt.state);
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert!(rt.state.session.images().is_empty());
    click(&mut rt, "use-photo");
    let png = base64::engine::general_purpose::STANDARD
        .decode(&rt.state.session.images()[0].data)
        .unwrap();
    let rgba = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(rgba.as_raw(), &[127, 22, 49, 255]);
}

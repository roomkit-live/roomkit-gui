//! Stage one host-captured still in its original conversation after a local preview.
pub(crate) mod viewfinder;
use crate::{image_picker, state::State, view};
use roomkit_tui::protocol::ImageUpload;
use rune::{El, Pixels, SurfaceFit, el, row};
use rune_kit::Kit;
use std::sync::{Arc, mpsc};

/// Labels for the attachment menu and the still-photo preview.
#[derive(Clone, Copy)]
pub struct PhotoLabels {
    /// Accessible name for the attachment menu.
    pub menu: &'static str,
    /// Choose an image from disk.
    pub file: &'static str,
    /// Capture one still from the camera.
    pub take: &'static str,
    /// Status while permission or a camera frame is pending.
    pub waiting: &'static str,
    /// Title and accessible label of the local preview.
    pub preview: &'static str,
    /// Discard this still and take another.
    pub retake: &'static str,
    /// Add the reviewed still to the current draft.
    pub attach: &'static str,
    /// Discard the capture and return to the draft.
    pub cancel: &'static str,
}

impl Default for PhotoLabels {
    fn default() -> Self {
        Self {
            menu: "Attach image",
            file: "Choose an image…",
            take: "Take a photo",
            waiting: "Opening camera…",
            preview: "Photo preview",
            retake: "Retake",
            attach: "Attach to message",
            cancel: "Cancel",
        }
    }
}

type Capture = dyn Fn(&mpsc::Receiver<()>) -> Result<Vec<u8>, String> + Send + Sync;
pub(crate) struct Source {
    pub labels: PhotoLabels,
    pub kind: SourceKind,
}
pub(crate) enum SourceKind {
    Still(Arc<Capture>),
    Viewfinder {
        stream: Arc<viewfinder::Stream>,
        shutter_label: &'static str,
        hint: &'static str,
    },
}
pub(crate) enum Review {
    Taking {
        _cancel: mpsc::Sender<()>,
        result: mpsc::Receiver<Result<Photo, String>>,
    },
    Live(viewfinder::Live),
    Preparing {
        preview: Pixels,
        result: mpsc::Receiver<Result<Photo, String>>,
    },
    Ready(Photo),
}
pub(crate) struct Photo {
    upload: ImageUpload,
    preview: Pixels,
}

pub(crate) fn start(s: &mut State) {
    let Some(source) = &s.presentation.photo else {
        return;
    };
    let capture = match &source.kind {
        SourceKind::Viewfinder { stream, .. } => {
            s.photo = Some(Review::Live(viewfinder::Live::new(stream.clone())));
            return;
        }
        SourceKind::Still(capture) => capture.clone(),
    };
    let (cancel, cancelled) = mpsc::channel();
    let (done, result) = mpsc::channel();
    let words = s.labels.attachments;
    s.photo = Some(Review::Taking {
        _cancel: cancel,
        result,
    });
    std::thread::spawn(move || {
        let result = capture(&cancelled).and_then(|bytes| {
            let upload = image_picker::read("Photo.png", bytes.as_slice(), &words)?;
            let thumbnail = image::load_from_memory(&bytes)
                .map_err(|_| words.preview_failed)?
                .thumbnail(640, 480)
                .into_rgba8();
            let preview =
                Pixels::from_rgba(thumbnail.width(), thumbnail.height(), thumbnail.into_raw());
            Ok(Photo { upload, preview })
        });
        let _ = done.send(result);
    });
}

pub(crate) fn poll(s: &mut State) -> bool {
    if s.photo.is_some()
        && !s
            .session
            .snapshot()
            .is_some_and(|snap| snap.can_attach_images)
    {
        s.photo = None;
        return true;
    }
    let words = s.labels.attachments;
    let result = match &mut s.photo {
        Some(Review::Live(live)) => match live.poll(words.camera_stopped) {
            Ok(changed) => return changed,
            Err(error) => {
                s.session.report_error(error);
                s.photo = None;
                return true;
            }
        },
        Some(Review::Preparing { result, .. } | Review::Taking { result, .. }) => result,
        _ => return false,
    };
    let outcome = match result.try_recv() {
        Ok(outcome) => outcome,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => Err(words.capture_stopped.into()),
    };
    s.photo = match outcome {
        Ok(photo) => Some(Review::Ready(photo)),
        Err(message) => {
            s.session.report_error(message);
            None
        }
    };
    true
}

fn attach(s: &mut State) {
    if let Some(Review::Ready(photo)) = s.photo.take() {
        s.session.set_draft(&s.edit.text);
        if let Err(error) = s.session.add_image(photo.upload) {
            s.session.report_error(error.to_string());
        }
    }
}

pub(crate) fn sheet(s: &State, k: &Kit) -> Option<El> {
    if s.camera_window.is_some() {
        return None;
    }
    let labels = s.presentation.photo.as_ref()?.labels;
    let mut actions = row()
        .gap(8.)
        .flex_wrap()
        .child(view::button(labels.cancel, |s| s.photo = None, k).key("cancel-photo"));
    let (title, content) = match s.photo.as_ref()? {
        Review::Live(_) | Review::Preparing { .. } => return None,
        Review::Taking { .. } => (labels.take, view::body(labels.waiting)),
        Review::Ready(photo) => {
            actions = actions
                .child(view::button(labels.retake, start, k).key("retake-photo"))
                .child(
                    crate::theme::primary(labels.attach)
                        .on_press(attach)
                        .build(k)
                        .key("use-photo"),
                );
            (
                labels.preview,
                el().w_full()
                    .max_w(640.)
                    .h(265.)
                    .pixels_fit(&photo.preview, SurfaceFit::Fit)
                    .role("img")
                    .label(labels.preview),
            )
        }
    };
    Some(view::sheet(title, None, content, actions))
}

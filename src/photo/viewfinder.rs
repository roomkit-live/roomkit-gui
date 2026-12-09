//! The native camera window shares only its active capture with the conversation.
use super::{Photo, Review, SourceKind, start};
use crate::{state::State, theme, view};
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use rune::{Chrome, Color, ColorScheme, Cx, El, Pixels, SharedWindowSpec, Tx, col, el, row};
use std::sync::{Arc, mpsc};
use std::time::Duration;

pub(super) type Stream = dyn Fn(&mpsc::Receiver<()>, Pixels) -> Result<(), String> + Send + Sync;

pub(crate) struct Live {
    _cancel: mpsc::Sender<()>,
    pub(super) preview: Pixels,
    ready: bool,
    stopped: mpsc::Receiver<Result<(), String>>,
}

impl Live {
    pub(super) fn new(stream: Arc<Stream>) -> Self {
        let (cancel, stop) = mpsc::channel();
        let (exit, stopped) = mpsc::channel();
        let preview = Pixels::new();
        let frames = preview.clone();
        std::thread::spawn(move || {
            let _ = exit.send(stream(&stop, frames));
        });
        Self {
            _cancel: cancel,
            preview,
            ready: false,
            stopped,
        }
    }

    /// Whether the preview changed; `stopped` tells why it ended otherwise.
    pub(super) fn poll(&mut self, stopped: &str) -> Result<bool, String> {
        match self.stopped.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {}
            Ok(Err(error)) => return Err(error),
            _ => return Err(stopped.into()),
        }
        let ready = self.preview.size().0 > 0;
        Ok(std::mem::replace(&mut self.ready, ready) != ready)
    }
}

fn shutter(s: &mut State) {
    let Some(Review::Live(live)) = &s.photo else {
        return;
    };
    let Some((width, height, bytes)) = live.preview.to_rgba() else {
        return;
    };
    let preview = Pixels::from_rgba(width, height, bytes);
    let (done, result) = mpsc::channel();
    let words = s.labels.attachments;
    // Replacing Live drops its cancellation sender and releases the camera.
    s.photo = Some(Review::Preparing {
        preview: preview.clone(),
        result,
    });
    std::thread::spawn(move || {
        let make_photo = || -> Result<Photo, String> {
            let mut png = Vec::new();
            preview
                .with_rgba(|w, h, rgba| {
                    PngEncoder::new(&mut png).write_image(rgba, w, h, ExtendedColorType::Rgba8)
                })
                .ok_or(words.photo_failed)?
                .map_err(|_| words.photo_failed)?;
            let upload = crate::image_picker::read("Photo.png", png.as_slice(), &words)?;
            Ok(Photo { upload, preview })
        };
        let _ = done.send(make_photo());
    });
}

pub(crate) fn open(s: &mut State, tx: &mut Tx) {
    if let Some(window) = &s.camera_window {
        window.focus();
        return;
    }
    let Some(source) = &s.presentation.photo else {
        return;
    };
    let title = source.labels.take;
    let live = matches!(source.kind, SourceKind::Viewfinder { .. });
    start(s);
    if !live {
        return;
    }
    let spec = SharedWindowSpec::new("roomkit-camera", title, (560., 450.), window)
        .chrome(Chrome {
            full_size_content: false,
            ..Chrome::DEFAULT
        })
        .centered()
        .min_size((340., 290.))
        .color_scheme(if s.presentation.light {
            ColorScheme::Light
        } else {
            ColorScheme::Dark
        })
        .on_close(|s, _| {
            s.photo = None;
            s.camera_window = None;
        })
        .on_key_capture(|s, key, tx| {
            if key.key == rune::Key::Escape {
                s.photo = None;
                tx.close_window();
                true
            } else {
                false
            }
        })
        .poll(|s, _, tx| {
            let changed = super::poll(s);
            if s.photo.is_none() {
                tx.close_window();
            } else {
                tx.wake_after(Duration::from_millis(80));
            }
            changed
        });
    s.camera_window = Some(tx.open_shared_window(spec));
}

pub(crate) fn window(s: &State, _: &mut Cx<State>) -> El {
    theme::with_theme(s.presentation.light, s.presentation.typography, || {
        let Some(source) = &s.presentation.photo else {
            return el();
        };
        let SourceKind::Viewfinder {
            shutter_label,
            hint,
            ..
        } = &source.kind
        else {
            return el();
        };
        let labels = source.labels;
        let mut footer = row()
            .w_full()
            .center_y()
            .gap(8.)
            .child(view::button(labels.cancel, |s| s.photo = None, &s.kit).key("cancel-photo"))
            .child(el().grow(1.));
        let mut image = el()
            .key("camera-frame")
            .grow(1.)
            .min_h(0.)
            .w_full()
            .fill(Color::BLACK)
            .center();
        match &s.photo {
            Some(Review::Live(live)) => {
                if live.ready {
                    image = image
                        .pixels_fit(&live.preview, rune::SurfaceFit::Fit)
                        .role("img")
                        .label(labels.preview);
                } else {
                    image = image.child(view::body(labels.waiting).color(Color::WHITE));
                }
                footer = footer.child(
                    theme::primary(shutter_label)
                        .disabled(!live.ready)
                        .on_press(shutter)
                        .build(&s.kit)
                        .key("camera-shutter"),
                );
            }
            Some(Review::Preparing { preview, .. }) => {
                image = image
                    .pixels_fit(preview, rune::SurfaceFit::Fit)
                    .role("img")
                    .label(labels.preview);
            }
            Some(Review::Ready(photo)) => {
                image = image
                    .pixels_fit(&photo.preview, rune::SurfaceFit::Fit)
                    .role("img")
                    .label(labels.preview);
                footer = footer
                    .child(view::button(labels.retake, start, &s.kit).key("retake-photo"))
                    .child(
                        theme::primary(labels.attach)
                            .on_press(super::attach)
                            .build(&s.kit)
                            .key("use-photo"),
                    );
            }
            _ => {}
        }
        col()
            .w_full()
            .h_full()
            .padding(16.)
            .gap(10.)
            .fill(*theme::NAVY)
            .child(image)
            .child(theme::caption(*hint))
            .child(footer.key("camera-actions"))
    })
}

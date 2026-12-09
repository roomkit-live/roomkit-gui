//! Read and normalize a user-selected image off the UI thread. A pending read belongs to one room.
use crate::state::State;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader};
use roomkit_tui::protocol::{ImageUpload, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, Snapshot};
use rune::{El, FileDialogOptions};
use rune_kit::{IconButton, IconButtonVariant, Kit, glyphs};
use std::{
    io::{Cursor, Read},
    path::Path,
    sync::mpsc,
};

pub(crate) type Pending = mpsc::Receiver<Result<ImageUpload, &'static str>>;

pub(crate) fn button(s: &State, snap: &Snapshot, k: &Kit) -> Option<El> {
    if !snap.can_attach_images {
        return None;
    }
    let room = snap.conversation.clone();
    let labels = s.presentation.photo.as_ref().map(|source| source.labels);
    let button = IconButton::new(&glyphs::PLUS)
        .variant(IconButtonVariant::GhostMuted)
        .label(labels.map_or("Attach image", |l| l.menu))
        .help(labels.map_or("Attach a PNG or JPEG image", |l| l.menu))
        .disabled(!available(s, &room))
        .on_press_tx(move |s: &mut State, tx| {
            if !available(s, &room) {
                return;
            }
            if s.presentation.photo.is_some() {
                s.image_menu = !s.image_menu;
            } else {
                pick_file(tx, room.clone());
            }
        })
        .build(k)
        .key("attach-image");
    Some(if let Some(labels) = labels {
        attachment_menu(s, labels.menu)
            .trigger(button)
            .build_trigger(k)
    } else {
        button
    })
}

fn attachment_menu(s: &State, label: &str) -> rune_kit::Menu {
    rune_kit::Menu::new("attachment-source")
        .label(label)
        .open(s.image_menu)
        .placement(rune_kit::Placement::TopStart)
        .on_close(|s: &mut State| s.image_menu = false)
}

pub(crate) fn overlay(s: &State, snap: &Snapshot, k: &Kit, layer: &mut Vec<El>) {
    let Some(source) = &s.presentation.photo else {
        return;
    };
    if !s.image_menu || !available(s, &snap.conversation) {
        return;
    }
    let room = snap.conversation.clone();
    let camera_room = room.clone();
    let labels = source.labels;
    attachment_menu(s, labels.menu)
        .item(
            rune_kit::MenuItem::new(labels.file)
                .key("choose-image-file")
                .on_select_tx(move |s: &mut State, tx| {
                    s.image_menu = false;
                    if available(s, &room) {
                        pick_file(tx, room.clone());
                    }
                }),
        )
        .item(
            rune_kit::MenuItem::new(labels.take)
                .key("take-photo")
                .on_select_tx(move |s: &mut State, tx| {
                    s.image_menu = false;
                    if available(s, &camera_room) {
                        crate::photo::viewfinder::open(s, tx);
                    }
                }),
        )
        .build_overlay(k, layer);
}

fn available(s: &State, room: &roomkit_tui::protocol::ConversationId) -> bool {
    !s.navigation_locked()
        && s.image_pick.is_none()
        && !s.session.images_pending()
        && s.session
            .snapshot()
            .is_some_and(|v| &v.conversation == room && v.can_attach_images)
}

fn pick_file(tx: &mut rune::Tx, room: roomkit_tui::protocol::ConversationId) {
    tx.pick_file(
        FileDialogOptions::new()
            .filter("PNG / JPEG", &["png", "jpg", "jpeg"])
            .add_to_recent(false),
        move |s: &mut State, answer, _| {
            if !s
                .session
                .snapshot()
                .is_some_and(|v| v.conversation == room && v.can_attach_images)
            {
                return;
            }
            let file = match answer {
                Ok(Some(file)) => file,
                Ok(None) => return,
                Err(_) => {
                    s.session.report_error("Cannot open the image picker.");
                    return;
                }
            };
            let (tx, rx) = mpsc::channel();
            s.image_pick = Some(rx);
            std::thread::spawn(move || {
                let result = file
                    .reader()
                    .map_err(|_| "Cannot open the selected image.")
                    .and_then(|reader| read(file.name(), reader));
                let _ = tx.send(result);
            });
        },
    );
}

pub(super) fn read(name: &str, reader: impl Read) -> Result<ImageUpload, &'static str> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_IMAGE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read the image.")?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("The image exceeds the attachment limit.");
    }
    let decoder = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|_| "Invalid image.")?;
    let format = decoder
        .format()
        .filter(|f| matches!(f, ImageFormat::Png | ImageFormat::Jpeg))
        .ok_or("Choose a PNG or JPEG image.")?;
    let (width, height) = decoder
        .into_dimensions()
        .map_err(|_| "Invalid image dimensions.")?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        return Err("The image exceeds the pixel limit.");
    }
    let name = if format == ImageFormat::Jpeg {
        let image = image::load_from_memory_with_format(&bytes, format)
            .map_err(|_| "Invalid JPEG image.")?;
        let mut png = Cursor::new(Vec::new());
        image
            .write_to(&mut png, ImageFormat::Png)
            .map_err(|_| "Cannot convert the JPEG image.")?;
        bytes = png.into_inner();
        Path::new(name)
            .with_extension("png")
            .to_string_lossy()
            .into_owned()
    } else {
        name.to_owned()
    };
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("The normalized image exceeds the attachment limit.");
    }
    Ok(ImageUpload::png(
        name,
        STANDARD.encode(bytes),
        width,
        height,
    ))
}

pub(crate) fn poll(s: &mut State) -> bool {
    let Some(rx) = &s.image_pick else {
        return false;
    };
    let result = match rx.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => Err("Image loading stopped."),
    };
    s.image_pick = None;
    s.session.set_draft(&s.edit.text);
    match result {
        Ok(image) => {
            if let Err(e) = s.session.add_image(image) {
                s.session.report_error(e.to_string());
            }
        }
        Err(error) => s.session.report_error(error),
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jpeg_becomes_a_bounded_png_and_invalid_images_are_rejected() {
        let mut jpg = Cursor::new(Vec::new());
        image::RgbImage::new(3, 2)
            .write_to(&mut jpg, ImageFormat::Jpeg)
            .unwrap();
        let upload = read("photo.jpeg", jpg.into_inner().as_slice()).unwrap();
        assert_eq!((upload.width, upload.height), (3, 2));
        assert_eq!(upload.name, "photo.png");
        let png = STANDARD.decode(&upload.data).unwrap();
        assert_eq!(read("again.png", png.as_slice()).unwrap().data, upload.data);
        assert!(read("broken.png", &b"invalid"[..]).is_err());
        assert!(
            read(
                "large.png",
                std::io::repeat(1).take(MAX_IMAGE_BYTES as u64 + 1)
            )
            .is_err()
        );
    }
}

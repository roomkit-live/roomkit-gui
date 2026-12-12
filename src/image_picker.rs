//! Read and normalize a user-selected image off the UI thread. A pending read belongs to one room.
use crate::{AttachmentLabels, state::State};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{
    DynamicImage, GenericImageView, ImageDecoder, ImageFormat, ImageReader, imageops::FilterType,
    metadata::Orientation,
};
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
        .label(labels.map_or(s.labels.attachments.attach, |l| l.menu))
        .help(labels.map_or(s.labels.attachments.attach_help, |l| l.menu))
        .disabled(!available(s, &room))
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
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
                    s.session.report_error(s.labels.attachments.picker_failed);
                    return;
                }
            };
            let (tx, rx) = mpsc::channel();
            s.image_pick = Some(rx);
            let words = s.labels.attachments;
            std::thread::spawn(move || {
                let result = file
                    .reader()
                    .map_err(|_| words.unopenable)
                    .and_then(|reader| read(file.name(), reader, &words));
                let _ = tx.send(result);
            });
        },
    );
}

/// What a chosen file may hold. A phone's photo is usually larger than a
/// message carries, and is reduced to fit.
const SOURCE_BYTES: usize = 32 * 1024 * 1024;
const SOURCE_PIXELS: u64 = 64_000_000;
/// The square a decoded image larger than it is first reduced to fit.
const REDUCED_SIDE: u32 = 1600;

pub(super) fn read(
    name: &str,
    reader: impl Read,
    words: &AttachmentLabels,
) -> Result<ImageUpload, &'static str> {
    let mut bytes = Vec::new();
    reader
        .take(SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| words.unreadable)?;
    if bytes.len() > SOURCE_BYTES {
        return Err(words.too_large);
    }
    let decoder = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|_| words.invalid)?;
    let format = decoder
        .format()
        .filter(|f| matches!(f, ImageFormat::Png | ImageFormat::Jpeg))
        .ok_or(words.unsupported)?;
    let (width, height) = decoder.into_dimensions().map_err(|_| words.invalid)?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > SOURCE_PIXELS {
        return Err(words.too_many_pixels);
    }
    if format == ImageFormat::Png && bytes.len() <= MAX_IMAGE_BYTES && pixels <= MAX_IMAGE_PIXELS {
        return Ok(ImageUpload::png(
            name,
            STANDARD.encode(bytes),
            width,
            height,
        ));
    }
    let image = upright(&bytes, format).ok_or(words.invalid)?;
    let (png, width, height) = fit(image, words)?;
    let name = Path::new(name).with_extension("png");
    Ok(ImageUpload::png(
        name.to_string_lossy(),
        STANDARD.encode(png),
        width,
        height,
    ))
}

/// The image `bytes` hold, turned as the camera's orientation tag says.
pub(crate) fn upright(bytes: &[u8], format: ImageFormat) -> Option<DynamicImage> {
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    Some(image)
}

/// `image` as a PNG within the attachment limits, and its size: reduced
/// until it fits.
fn fit(
    mut image: DynamicImage,
    words: &AttachmentLabels,
) -> Result<(Vec<u8>, u32, u32), &'static str> {
    let mut side = image.width().max(image.height()).min(REDUCED_SIDE);
    loop {
        if image.width().max(image.height()) > side {
            image = image.resize(side, side, FilterType::Triangle);
        }
        let (width, height) = image.dimensions();
        let mut png = Cursor::new(Vec::new());
        image
            .write_to(&mut png, ImageFormat::Png)
            .map_err(|_| words.unconvertible)?;
        let png = png.into_inner();
        if png.len() <= MAX_IMAGE_BYTES && u64::from(width) * u64::from(height) <= MAX_IMAGE_PIXELS
        {
            return Ok((png, width, height));
        }
        side = side * 3 / 4;
        if side < 64 {
            return Err(words.too_large);
        }
    }
}

pub(crate) fn poll(s: &mut State) -> bool {
    let Some(rx) = &s.image_pick else {
        return false;
    };
    let result = match rx.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => Err(s.labels.attachments.stopped),
    };
    s.image_pick = None;
    s.session.set_draft(&s.edit.text);
    match result {
        Ok(image) => {
            if let Err(e) = s.session.add_image(image) {
                s.report_session_error(&e);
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
        let upload = read(
            "photo.jpeg",
            jpg.into_inner().as_slice(),
            &AttachmentLabels::default(),
        )
        .unwrap();
        assert_eq!((upload.width, upload.height), (3, 2));
        assert_eq!(upload.name, "photo.png");
        let png = STANDARD.decode(&upload.data).unwrap();
        assert_eq!(
            read("again.png", png.as_slice(), &AttachmentLabels::default())
                .unwrap()
                .data,
            upload.data
        );
        assert!(read("broken.png", &b"invalid"[..], &AttachmentLabels::default()).is_err());
        assert!(
            read(
                "large.png",
                std::io::repeat(1).take(SOURCE_BYTES as u64 + 1),
                &AttachmentLabels::default()
            )
            .is_err()
        );
    }

    /// A 12 MB PNG once converted: noise, which compresses as badly as a photo.
    fn photo(width: u32, height: u32) -> image::RgbImage {
        let mut seed = 7_u32;
        image::RgbImage::from_fn(width, height, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [r, g, b, _] = seed.to_le_bytes();
            image::Rgb([r, g, b])
        })
    }

    /// `jpeg` with an Exif block naming `orientation`, as a camera writes it.
    fn oriented(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let tiff = [
            b"II*\0".as_slice(),
            &8_u32.to_le_bytes(),
            &1_u16.to_le_bytes(),
            &0x0112_u16.to_le_bytes(),
            &3_u16.to_le_bytes(),
            &1_u32.to_le_bytes(),
            &[orientation, 0, 0, 0],
            &0_u32.to_le_bytes(),
        ]
        .concat();
        let length = u16::try_from(2 + 6 + tiff.len()).unwrap();
        let app1 = [&[0xFF, 0xE1][..], &length.to_be_bytes(), b"Exif\0\0", &tiff].concat();
        [&jpeg[..2], &app1, &jpeg[2..]].concat()
    }

    #[test]
    fn a_phone_photo_is_turned_upright_and_reduced_to_fit() {
        let mut jpg = Cursor::new(Vec::new());
        photo(3000, 2000)
            .write_to(&mut jpg, ImageFormat::Jpeg)
            .unwrap();
        // Taken holding the phone upright: stored sideways, turned when shown.
        let upload = read(
            "IMG_0001.JPG",
            oriented(jpg.get_ref(), 6).as_slice(),
            &AttachmentLabels::default(),
        )
        .unwrap();
        assert_eq!(upload.name, "IMG_0001.png");
        assert!(
            upload.height > upload.width,
            "{}×{}",
            upload.width,
            upload.height
        );
        let png = STANDARD.decode(&upload.data).unwrap();
        assert!(png.len() <= MAX_IMAGE_BYTES, "{} bytes", png.len());
        let decoded = image::load_from_memory(&png).unwrap();
        assert_eq!(decoded.dimensions(), (upload.width, upload.height));
    }
}

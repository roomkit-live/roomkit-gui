//! Copy the source of a rendered block with the native clipboard.
use crate::{state::State, theme::*};
use rune::{El, LiveRegion, col, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit, Markdown};
use std::time::{Duration, Instant};

pub(crate) fn button(label: &'static str, source: String, k: &Kit) -> El {
    IconButton::new(k.glyph.copy)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .label(label)
        .help(label)
        .on_press_tx(move |_: &mut State, tx| {
            tx.copy_then(&source, |s: &mut State, result, tx| match result {
                Ok(()) => {
                    s.copied_until = Some(Instant::now() + Duration::from_secs(2));
                    tx.announce("Copied to clipboard", LiveRegion::Polite);
                }
                Err(_) => s.session.report_error("Could not copy to the clipboard."),
            });
        })
        .build(k)
}

pub(crate) fn markdown(md: Markdown, k: &Kit) -> Markdown {
    let code_kit = k.clone();
    let diff_kit = k.clone();
    md.code_frame(move |card, frame| {
        let lang = frame.language.unwrap_or("");
        let action = match lang {
            "bash" | "sh" | "shell" | "zsh" | "fish" | "powershell" | "pwsh" => "Copy command",
            _ => "Copy code",
        };
        frame_view(card, lang, action, frame.source, &code_kit)
    })
    // All windows use the same RoomKit kit. The button depends only on the fence's source
    // and language, which Rune tracks when memoizing a settled code block.
    .code_frame_key("roomkit-code-frame")
    .diff_frame(move |card, frame| frame_view(card, "diff", "Copy patch", frame.source, &diff_kit))
}

fn frame_view(card: El, lang: &str, action: &'static str, source: &str, k: &Kit) -> El {
    let mut header = row().w_full().px(8.).center_y().justify_end();
    if !lang.is_empty() {
        header = header.child(
            text(lang)
                .font(k.ty.text_xsmall)
                .color(*MUTED)
                .min_w(0.)
                .grow(1.)
                .truncate(),
        );
    }
    col()
        .w_full()
        .min_w(0.)
        .radius(8.)
        .fill(*RAIL)
        .border(1., *LINE)
        .child(header.child(button(action, source.to_owned(), k)))
        .child(card)
}

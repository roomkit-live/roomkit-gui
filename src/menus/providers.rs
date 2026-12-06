//! Connection options stay above the saved directory, inside the page's scroll area.
use super::{ChoiceRole, Entry};
use crate::{cards::activate, settings, theme::*};
use rune::{El, col, row};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, glyphs};

pub(super) fn setup(entries: &[Entry<'_>], columns: usize, generation: u64, k: &Kit) -> El {
    let has_local = entries.iter().any(|e| e.role == ChoiceRole::LocalRuntime);
    let mut groups = choice_grid(if has_local { columns.min(2) } else { 1 });
    for local in [true, false] {
        let (title, description) = if local {
            (
                "Run locally",
                "Download a model and run it on this computer. Uzu uses Mirai models and llama.cpp uses GGUF files.",
            )
        } else {
            (
                "Hosted services & APIs",
                "Use a frontier model with an account or API key, or connect your own API server.",
            )
        };
        let mut buttons = row().w_full().min_w(0.).flex_wrap().gap(8.);
        let mut has_options = false;
        for e in entries.iter().filter(|e| {
            !matches!(
                e.role,
                ChoiceRole::Configured { .. } | ChoiceRole::DeviceHardware
            ) && (e.role == ChoiceRole::LocalRuntime) == local
        }) {
            let c = e.choice;
            let mut b = Button::new(c.label.trim_start_matches("+ "))
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Large)
                .help(&c.description)
                .on_press(activate("providers", &c.value, generation));
            if let Some(mark) = e.logo(18.) {
                b = b.leading(mark);
            } else if e.role == ChoiceRole::Create {
                b = b.icon(&glyphs::PLUS);
            }
            buttons = buttons.child(b.build(k).key(format!("provider-option-{}", c.value)));
            has_options = true;
        }
        if has_options {
            let mut content = col()
                .w_full()
                .min_w(0.)
                .gap(12.)
                .child(caption(description))
                .child(buttons);
            if local
                && let Some(hw) = entries
                    .iter()
                    .find(|e| e.role == ChoiceRole::DeviceHardware)
            {
                let c = hw.choice;
                content = content.child(
                    col()
                        .w_full()
                        .min_w(0.)
                        .gap(4.)
                        .pt(8.)
                        .border_sides([1., 0., 0., 0.], *LINE)
                        .child(
                            row().child(
                                Button::new(&c.label)
                                    .variant(ButtonVariant::Ghost)
                                    .icon(&glyphs::INFO)
                                    .on_press(activate("providers", &c.value, generation))
                                    .build(k),
                            ),
                        )
                        .child(caption(&c.description).wrap_anywhere()),
                );
            }
            groups = groups.child(settings::group(title, content));
        }
    }
    groups
}

//! Empty conversation layout, with the host's caption and the regular message editor.
use crate::{composer, state::State, theme::*};
use roomkit_tui::protocol::Snapshot;
use rune::{Align, El, ScrollSpec, TextStyle, col, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, TextArea, glyphs};

pub(super) fn screen(s: &State, snap: &Snapshot, width: f32, height: f32) -> El {
    let mut intro = col().w_full().items_center().gap(4.0);
    if let Some(brand) = &s.brand {
        let logo_width = (width * 0.53).clamp(0.0, if height < 500.0 { 192.0 } else { 340.0 });
        intro = intro
            .child(brand.image(false, logo_width))
            .child(el().h(8.0));
    }
    intro = intro.child(
        text(format!("{} · Start a conversation", s.app_title))
            .font(TextStyle::new(15.0, 500.0))
            .color(*INK)
            .align(Align::Center)
            .wrap(),
    );
    if let Some(info) = s.session.application_info() {
        intro = intro.child(caption(info).align(Align::Center));
    }
    let content = col()
        .w_full()
        .max_w(740.0)
        .min_w(0.0)
        .px(18.0)
        .py(12.0)
        .gap(if height < 500.0 { 15.0 } else { 24.0 })
        .child(intro)
        .child(prompt(s, snap));
    col()
        .key("welcome")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .items_center()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(el().grow(1.0))
        .child(content)
        .child(el().grow(1.0))
}

fn prompt(s: &State, snap: &Snapshot) -> El {
    let k = &s.kit;
    let send = IconButton::new(&glyphs::ARROW_RIGHT)
        .label("Send")
        .help("Send message")
        .variant(IconButtonVariant::Ghost)
        .disabled(!composer::can_send(s))
        .on_press(State::submit)
        .build(k);
    let trailing = match crate::voice::controls(s, snap, k, false) {
        Some(voice) => row().center_y().gap(4.0).child(voice).child(send),
        None => send,
    };
    let field = TextArea::new(&s.edit)
        .plain()
        .auto_grow(1, 4)
        .placeholder("Ask about this project…")
        .trailing(trailing);
    let input = row()
        .w_full()
        .min_w(0.0)
        .center_y()
        .gap(4.0)
        .px(10.0)
        .py(7.0)
        .radius(9.0)
        .fill(*SLATE)
        .border(1.0, *LINE)
        .child(text("›").color(*CYAN).a11y_hidden())
        .child(composer::editor(s, field, k).grow(1.0).min_w(0.0));
    let mut footer = composer::actions(s, snap, k, composer::Toolbar::Welcome);
    if !snap.commands.is_empty() {
        footer = footer.child(
            Button::new("Commands")
                .variant(ButtonVariant::GhostMuted)
                .icon(&crate::navigation::COMMAND)
                .on_press_tx(crate::navigation::toggle_commands)
                .build(k),
        );
    }
    composer::input::with_choices(col().w_full().gap(4.0).child(input), s, k).child(footer)
}

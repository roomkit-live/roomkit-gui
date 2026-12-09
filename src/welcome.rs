//! Empty conversation layout for first-time setup and the regular message editor.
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
        text(if snap.setup_action().is_some() {
            format!("Welcome to {}", s.app_title)
        } else {
            format!("{} · Start a conversation", s.app_title)
        })
        .font(FontRole::Body.or(TextStyle::new(15.0, 500.0)))
        .color(*INK)
        .align(Align::Center)
        .wrap(),
    );
    let content = col()
        .w_full()
        .max_w(740.0)
        .items_center()
        .min_w(0.0)
        .px(18.0)
        .py(12.0)
        .gap(if height < 500.0 { 15.0 } else { 24.0 })
        .child(intro)
        .child(if let Some((action, label)) = snap.setup_action() {
            let room = snap.conversation.clone();
            let command = action.name.clone();
            col()
                .w_full()
                .max_w(520.)
                .items_center()
                .gap(16.)
                .child(
                    text(&action.description)
                        .font(FontRole::Body.or(TextStyle::new(15., 450.)))
                        .color(*INK)
                        .align(Align::Center)
                        .wrap(),
                )
                .child(
                    primary(label)
                        .on_press(move |s: &mut State| {
                            crate::navigation::open_host_page(s, &room, &command)
                        })
                        .build(&s.kit)
                        .key("start-setup"),
                )
        } else {
            prompt(s, snap, width)
        });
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

pub(super) fn connected_composer(s: &State, snap: &Snapshot, width: f32) -> El {
    let editor = composer::composer(s, snap, &s.kit, width);
    if s.session.images().is_empty() {
        editor
    } else {
        col()
            .w_full()
            .child(composer::work_actions(row(), s, snap, &s.kit))
            .child(editor)
    }
}

fn prompt(s: &State, snap: &Snapshot, width: f32) -> El {
    if s.presentation.composer.is_some() {
        return connected_composer(s, snap, width);
    }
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
    if s.presentation.photo.is_some()
        && let Some(attach) = crate::image_picker::button(s, snap, k)
    {
        footer = footer.child(attach);
    }
    if s.presentation.navigation.commands && !snap.commands.is_empty() {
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

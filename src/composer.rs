use crate::{
    state::{Page, State},
    theme::*,
    view::{button, invoke, sheet},
};
use roomkit_tui::protocol::{Command, ModeState, Snapshot};
use rune::{El, Key, col, el, row};
use rune_kit::{Kit, TextArea};

pub(crate) fn composer(s: &State, snap: &Snapshot, k: &Kit) -> El {
    let input = TextArea::new(&s.edit)
        .width(None)
        .label("Message")
        .placeholder("Write a message…")
        .rows(2)
        .on_edit(|s: &mut State| &mut s.edit)
        .on_input_paste(paste_image)
        .on_key(|s: &mut State, key, _| {
            if key.key == Key::Enter && !key.mods.shift {
                s.submit();
                true
            } else {
                false
            }
        })
        .build(k)
        .key("composer");
    let mut actions = model_controls(s, snap, k);
    if let Some(mode) = &snap.mode {
        let label = mode
            .choices
            .iter()
            .find(|c| c.value == mode.selected)
            .map_or(mode.selected.as_str(), |c| c.label.as_str());
        actions = actions.child(button(
            format!("Mode · {label}"),
            |s| {
                if !s.modal() && !s.closing {
                    s.page = Page::Modes;
                }
            },
            k,
        ));
    }
    actions = actions.child(el().grow(1.0));
    if let Some(run) = s
        .session
        .active_run()
        .cloned()
        .filter(|_| snap.can_interrupt)
    {
        actions = actions.child(
            button(
                "Interrupt",
                move |s| {
                    s.send(Command::Interrupt { run: run.clone() });
                },
                k,
            )
            .disabled(s.session.interrupting()),
        );
    }
    if !s.session.images().is_empty() {
        actions = actions.child(
            button(
                format!("Remove image ({})", s.session.images().len()),
                |s| s.session.remove_last_image(),
                k,
            )
            .disabled(s.session.images_pending()),
        );
    }
    actions = actions.child(
        primary("Send")
            .icon(&rune_kit::glyphs::ARROW_RIGHT)
            .on_press(State::submit)
            .disabled(s.edit.text.trim().is_empty() && s.session.images().is_empty())
            .build(k)
            .key("send"),
    );
    panel().child(input).child(actions)
}

fn model_controls(s: &State, snap: &Snapshot, k: &Kit) -> El {
    let mut actions = row().w_full().center_y().gap(8.0).flex_wrap();
    let model = snap.model.as_ref();
    for (command, title, value) in [
        (
            "model",
            "Model",
            model.map(|m| m.display_name.as_deref().unwrap_or(&m.model)),
        ),
        ("effort", "Effort", model.and_then(|m| m.effort.as_deref())),
    ] {
        if snap.commands.iter().any(|c| c.name == command) {
            let label = value.map_or_else(|| title.to_owned(), |v| format!("{title} · {v}"));
            let room = snap.conversation.clone();
            let control = button(
                label.clone(),
                move |s| {
                    if !s.modal()
                        && !s.closing
                        && !s.working()
                        && s.session.snapshot().is_some_and(|snap| {
                            snap.conversation == room
                                && snap.commands.iter().any(|c| c.name == command)
                        })
                    {
                        s.send(invoke(command, ""));
                    }
                },
                k,
            )
            .help(label)
            .disabled(s.working());
            actions = actions.child(control);
        } else if command == "model"
            && let Some(value) = value
        {
            actions = actions.child(caption(value));
        }
    }
    actions
}

pub(crate) fn mode_menu(s: &State, snap: &Snapshot, mode: &ModeState, k: &Kit) -> El {
    let mut options = col().gap(5.0);
    for choice in &mode.choices {
        let (room, command, value) = (
            snap.conversation.clone(),
            mode.command.clone(),
            choice.value.clone(),
        );
        options = options.child(
            list_row(
                &choice.label,
                &choice.description,
                choice.value == mode.selected,
                k,
                move |s, tx| {
                    if s.page != Page::Modes || s.modal() || s.closing {
                        return;
                    }
                    let Some(current) = s
                        .session
                        .snapshot()
                        .filter(|snap| snap.conversation == room)
                        .and_then(|snap| snap.mode.as_ref())
                    else {
                        return;
                    };
                    if current.command == command
                        && current.choices.iter().any(|c| c.value == value)
                        && (current.selected == value || s.send(invoke(&command, &value)).is_some())
                    {
                        s.page = Page::Conversation;
                        tx.focus_when_shown("composer", false);
                    }
                },
            )
            .disabled(s.session.cycle_mode().is_none() && choice.value != mode.selected),
        );
    }
    let close = |s: &mut State, tx: &mut rune::Tx| {
        if s.page == Page::Modes && !s.modal() && !s.closing {
            s.page = Page::Conversation;
            tx.focus_when_shown("composer", false);
        }
    };
    sheet(
        "Interaction mode",
        None,
        options,
        rune_kit::Button::new("Close")
            .variant(rune_kit::ButtonVariant::Outline)
            .on_press_tx(close)
            .build(k),
    )
    .on_escape(close)
}

fn paste_image(s: &mut State, pasted: &rune::ClipboardContent, _: &mut rune::Tx) -> bool {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use roomkit_tui::protocol::{ImageUpload, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS};
    let Some(image) = pasted.image() else {
        return false;
    };
    let (width, height) = image.size();
    if image.png().len() > MAX_IMAGE_BYTES
        || u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS
    {
        s.error = "The clipboard image exceeds the attachment limit.".into();
        return true;
    }
    s.session.set_draft(&s.edit.text);
    let upload = ImageUpload::png(
        format!("clipboard-{}.png", s.session.images().len() + 1),
        STANDARD.encode(image.png()),
        width,
        height,
    );
    match s.session.add_image(upload) {
        Ok(()) => s.error.clear(),
        Err(error) => s.error = error.to_string(),
    }
    true
}

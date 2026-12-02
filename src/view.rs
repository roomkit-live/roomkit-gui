use crate::{cards, state::State};
use roomkit_tui::protocol::{Command, Snapshot};
use rune::{Cx, El, Key, ScrollSpec, TextEdit, TextStyle, col, row, text, tok};
use rune_kit::{Button, ButtonVariant, Kit, Markdown, TextArea, TextInput};

pub(crate) fn button(
    label: impl Into<String>,
    action: impl Fn(&mut State) + 'static,
    k: &Kit,
) -> El {
    Button::new(label).on_press(action).build(k)
}

pub(crate) fn body(content: impl Into<String>) -> El {
    text(content)
        .font(TextStyle::new(15.0, 400.0))
        .color(tok::theme(false).text)
        .wrap()
        .selectable(true)
}

pub(crate) fn heading(content: impl Into<String>) -> El {
    text(content)
        .font(TextStyle::new(21.0, 600.0))
        .color(tok::theme(false).text)
        .wrap()
}

pub(crate) fn invoke(name: &str, arg: &str) -> Command {
    Command::Invoke {
        name: name.into(),
        arguments: arg.into(),
    }
}

pub(crate) fn markdown(content: &str, k: &Kit) -> El {
    Markdown::new(content)
        .selectable(true)
        .tasks_read_only()
        .link_menu(false)
        .wrap_anywhere(true)
        .wrap_code(true)
        .build(k)
}

pub(crate) fn window(s: &State, _: &mut Cx<State>) -> El {
    let k = Kit::neutral(false);
    let t = tok::theme(false);
    let mut root = col().w_full().h_full().fill(t.bg).color(t.text);
    let Some(snap) = s.session.snapshot() else {
        return root
            .padding(28.0)
            .child(body(if s.session.notice().is_empty() {
                "Opening conversation…"
            } else {
                s.session.notice()
            }));
    };
    let mut top = row()
        .w_full()
        .center_y()
        .gap(12.0)
        .px(22.0)
        .py(12.0)
        .fill(t.card)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(heading(&snap.title))
                .child(
                    text(snap.conversation.as_str())
                        .font(tok::type_::LABEL)
                        .color(t.text_secondary)
                        .selectable(true),
                ),
        );
    if let Some(mode) = &snap.mode {
        top = top.child(
            button(
                format!("Mode · {}", mode.selected),
                |s| {
                    if !s.modal()
                        && let Some(cmd) = s.session.cycle_mode()
                    {
                        s.send(cmd);
                    }
                },
                &k,
            )
            .disabled(s.modal()),
        );
    }
    if s.session.sidebar().is_some() {
        top = top.child(
            button("Details", |s| s.details = !s.details, &k).disabled(s.modal() || s.closing),
        );
    }
    top = top.child(
        Button::new("Commands")
            .on_press_tx(|s: &mut State, tx| {
                if s.modal() || s.closing {
                    return;
                }
                s.commands = !s.commands;
                s.command_filter = TextEdit::default();
                tx.focus_when_shown(
                    if s.commands {
                        "command-filter"
                    } else {
                        "composer"
                    },
                    false,
                );
            })
            .build(&k)
            .disabled(s.modal() || s.closing),
    );
    root = root.child(top);
    let content = if s.closing {
        col()
            .gap(12.0)
            .child(heading("Close this conversation?"))
            .child(body(s.session.exit_warning().unwrap_or(
                "Closing stops active work and discards unsent input.",
            )))
            .child(
                row()
                    .gap(8.0)
                    .child(button("Keep open", |s| s.closing = false, &k))
                    .child(
                        Button::new("Close window")
                            .on_press_tx(|_: &mut State, tx| tx.quit())
                            .build(&k),
                    ),
            )
    } else if let Some(card) = cards::current(s, &k) {
        card
    } else if s.commands {
        catalogue(s, snap, &k)
    } else {
        crate::transcript::transcript(s, snap, &k)
    };
    let modal = s.modal() || s.closing || s.commands;
    let transcript = content
        .key(if modal { "controls" } else { "timeline" })
        .padding(22.0)
        .gap(14.0)
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: !modal,
        });
    let mut middle = row().w_full().grow(1.0).min_h(0.0).child(transcript);
    if !modal
        && s.details
        && let Some(pane) = crate::sidebar::details(s, snap, &k)
    {
        middle = middle.child(pane);
    }
    root = root.child(middle);
    let notice = if s.error.is_empty() {
        s.session.notice()
    } else {
        &s.error
    };
    if !notice.is_empty() {
        root = root.child(body(notice).px(22.0).py(6.0));
    }
    if !modal {
        root = root.child(composer(s, snap, &k));
    }
    root
}

fn catalogue(s: &State, snap: &Snapshot, k: &Kit) -> El {
    let filter = TextInput::new(&s.command_filter)
        .label("Find a command")
        .placeholder("Find a command")
        .on_edit(|s: &mut State| &mut s.command_filter)
        .build(k)
        .key("command-filter");
    let query = s
        .command_filter
        .text
        .trim()
        .trim_start_matches('/')
        .to_lowercase();
    let mut list = col().child(heading("Commands")).child(filter);
    for command in snap
        .commands
        .iter()
        .filter(|cmd| cmd.name.contains(&query) || cmd.description.to_lowercase().contains(&query))
    {
        let name = command.name.clone();
        let label = format!("/{}", name);
        let description = command.description.clone();
        let room = snap.conversation.clone();
        let entry = Button::new(label)
            .on_press_tx(move |s: &mut State, tx| {
                if s.modal() || !s.session.snapshot().is_some_and(|v| v.conversation == room) {
                    return;
                }
                s.edit = TextEdit::new(format!("/{name} "));
                s.commands = false;
                tx.focus_when_shown("composer", false);
            })
            .build(k);
        list = list.child(
            row()
                .center_y()
                .gap(12.0)
                .child(entry)
                .child(body(description)),
        );
    }
    list
}

fn composer(s: &State, snap: &Snapshot, k: &Kit) -> El {
    let input = TextArea::new(&s.edit)
        .width(None)
        .label("Message")
        .placeholder("Message or /command")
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
    let model = snap
        .model
        .as_ref()
        .map_or("", |m| m.display_name.as_deref().unwrap_or(&m.model));
    let status = if s.session.is_executing() {
        "Working"
    } else {
        "Ready"
    };
    let mut actions = row().center_y().gap(9.0).child(
        text(format!("{status}   {model}"))
            .color(tok::theme(false).text_secondary)
            .grow(1.0)
            .font(tok::type_::LABEL),
    );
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
        Button::new("Send")
            .variant(ButtonVariant::Submit)
            .on_press(State::submit)
            .build(k)
            .key("send")
            .disabled(s.edit.text.trim().is_empty() && s.session.images().is_empty()),
    );
    col()
        .w_full()
        .px(22.0)
        .py(14.0)
        .gap(8.0)
        .fill(tok::theme(false).card)
        .child(input)
        .child(actions)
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

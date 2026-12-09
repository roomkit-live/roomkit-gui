pub(crate) mod input;

use crate::{
    state::{Page, State},
    theme::*,
    view::{button, invoke, sheet},
};
use roomkit_tui::protocol::{Command, ModeState, Snapshot};
use rune::{Align, Color, El, Icon, Key, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextArea};

static RETURN: Icon = Icon {
    name: "roomkit-reply-send",
    view: 20.0,
    body: r#"<path d="M17 5v3a3 3 0 0 1-3 3H4m4-4-4 4 4 4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

static SETTINGS: Icon = Icon {
    name: "roomkit-conversation-settings",
    view: 20.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M3 6h4m4 0h6M3 14h8m4 0h2"/><circle cx="9" cy="6" r="2"/><circle cx="13" cy="14" r="2"/></g>"#,
};

static EFFORT: Icon = Icon {
    name: "roomkit-reasoning-effort",
    view: 20.0,
    body: r#"<path d="M3 14a7 7 0 1 1 14 0M10 13l3.5-5" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round"/>"#,
};

pub(crate) fn composer(s: &State, snap: &Snapshot, k: &Kit, width: f32) -> El {
    let layout = s.presentation.composer;
    let placeholder = layout.map_or("Reply…", |layout| layout.placeholder);
    let (glyph, variant) = if layout.is_some() {
        (&rune_kit::glyphs::ARROW_RIGHT, IconButtonVariant::Contrast)
    } else {
        (&RETURN, IconButtonVariant::GhostMuted)
    };
    let has_input = can_send(s);
    let send = IconButton::new(glyph)
        .label("Send")
        .help("Send message (Enter)")
        .variant(variant)
        .on_press(State::submit)
        .disabled(!has_input || s.session.sends_after_interruption())
        .build(k)
        .key("send");
    let field = TextArea::new(&s.edit)
        .plain()
        .auto_grow(1, 6)
        .wrap_anywhere()
        .scroll_bar(true)
        .placeholder(placeholder);
    let field = editor(s, field, k);
    let mut composer = col().w_full().min_w(0.0).gap(4.0);
    if s.session.sends_after_interruption() {
        composer = composer.child(caption(
            "Waiting for the current work to stop · Esc to cancel",
        ));
    } else if s.can_send_now()
        && snap.can_steer
        && !s.edit.text.trim().is_empty()
        && s.session.images().is_empty()
    {
        composer = composer.child(caption("Enter sends to the running turn at its next step."));
    }
    let composer = input::with_choices(composer, s, k);
    if let Some(layout) = layout {
        return composer.child((layout.render)(crate::ComposerView {
            editor: field,
            send,
            has_input,
            attach_image: crate::image_picker::button(s, snap, k),
            voice: crate::voice::controls(s, snap, k, width < 680.),
        }));
    }
    let input = row()
        .w_full()
        .min_w(0.)
        .center_y()
        .gap(6.)
        .px(6.)
        .py(2.)
        .radius(14.)
        .fill(*SLATE)
        .border(1., *LINE)
        .child(field.grow(1.).min_w(0.))
        .child(send);
    composer
        .child(input)
        .child(reply_toolbar(s, snap, k, width))
}

fn reply_toolbar(s: &State, snap: &Snapshot, k: &Kit, width: f32) -> El {
    let compact = width < 680.0;
    let mut settings = row().min_w(0.0).w(0.0).grow(1.0).center_y();
    if compact && s.presentation.navigation.settings {
        let room = snap.conversation.clone();
        settings = settings.child(
            IconButton::new(&SETTINGS)
                .label("Conversation settings")
                .help("Mode, agent, model and reasoning effort")
                .variant(IconButtonVariant::GhostMuted)
                .on_press_tx(move |s: &mut State, tx| {
                    if !s.navigation_locked()
                        && s.session.snapshot().is_some_and(|v| v.conversation == room)
                    {
                        s.page = Page::ReplySettings;
                        tx.focus_when_shown("close-reply-settings", false);
                    }
                })
                .build(k)
                .key("reply-settings"),
        );
    } else if s.presentation.navigation.settings {
        settings = settings.child(actions(s, snap, k, Toolbar::Conversation));
    }
    if s.presentation.photo.is_some()
        && let Some(attach) = crate::image_picker::button(s, snap, k)
    {
        settings = settings.child(attach);
    }
    let mut call = row().w(0.0).min_w(0.0).grow(1.0).center_y().justify_end();
    if let Some(voice) = crate::voice::controls(s, snap, k, compact) {
        call = call.child(voice);
    }
    const NOTE: &str = "AI can make mistakes.";
    row()
        .w_full()
        .min_w(0.0)
        .center_y()
        .gap(6.0)
        .child(settings)
        .child(
            caption(NOTE)
                .font(FontRole::Caption.or(rune::TextStyle::new(11.0, 400.0)))
                .align(Align::Center)
                .max_w((width - 144.0).max(0.0))
                .truncate()
                .help(NOTE),
        )
        .child(call)
}

pub(crate) fn settings_sheet(s: &State, snap: &Snapshot, k: &Kit) -> El {
    let close = |s: &mut State, tx: &mut Tx| {
        if s.page == Page::ReplySettings && !s.modal() && !s.closing {
            s.page = Page::Conversation;
            tx.focus_when_shown("composer", false);
        }
    };
    crate::settings::page(
        crate::settings::Header::from_title("Conversation settings", &SETTINGS),
        crate::settings::close_button(k)
            .on_press_tx(close)
            .build(k)
            .key("close-reply-settings"),
        None,
        actions(s, snap, k, Toolbar::Settings).padding(16.),
        "conversation-settings".into(),
        k,
    )
    .on_escape(close)
}

pub(super) fn can_send(s: &State) -> bool {
    !s.edit.text.trim().is_empty() || !s.session.images().is_empty()
}

pub(super) fn editor(s: &State, field: TextArea, k: &Kit) -> El {
    let partial = crate::voice::partial(s);
    let mut editor_kit = k.clone();
    let mut metrics = k
        .metrics
        .text_area
        .unwrap_or_else(|| rune_kit::TextAreaMetrics::kit(k));
    let draft_font = FontRole::Body.or(TextStyle::new(15., 400.).lh(k.ty.text_xsmall.line_height));
    metrics.style = draft_font;
    let mut field = field;
    if let Some(words) = partial
        && s.edit.text.is_empty()
    {
        // The live placeholder keeps the draft's selection and undo history intact.
        field = field.placeholder(words).description(words);
        metrics.style = metrics.style.italic();
        editor_kit.c.text_faint = *CYAN;
    }
    editor_kit.metrics.text_area = Some(metrics);
    let mut area = col()
        .w_full()
        .min_w(0.0)
        .child(editor_field(field, &editor_kit));
    if let Some(words) = partial
        && !s.edit.text.is_empty()
    {
        area = area.child(
            text(words)
                .font(draft_font.italic())
                .color(*CYAN)
                .wrap_anywhere(),
        );
    }
    area
}

fn editor_field(field: TextArea, k: &Kit) -> El {
    field
        .width(None)
        .label("Message")
        .on_edit(|s: &mut State| &mut s.edit)
        .on_input_paste(paste_image)
        .on_key(|s: &mut State, key, _| {
            let shortcut = key.is_command('s')
                || (key.mods.ctrl
                    && (key.key == Key::Enter
                        || matches!(&key.key, Key::Command('s'))
                        || matches!(&key.key, Key::Text(t) if t.eq_ignore_ascii_case("s"))));
            if shortcut && !key.mods.shift && !key.mods.alt {
                if s.can_send_now() {
                    s.send_now();
                } else {
                    s.submit();
                }
                true
            } else if key.key == Key::Escape && s.session.sends_after_interruption() {
                s.session.keep_draft();
                true
            } else if key.key == Key::Escape {
                if let Some(run) = s.session.active_run().cloned()
                    && s.session.snapshot().is_some_and(|snap| snap.can_interrupt)
                    && !s.session.interrupting()
                {
                    s.send(Command::Interrupt { run });
                    return true;
                }
                false
            } else if key.key == Key::Enter && !key.mods.shift {
                s.submit();
                true
            } else {
                false
            }
        })
        .build(k)
        .on_key_preview(input::key)
        .key("composer")
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Toolbar {
    Welcome,
    Conversation,
    Settings,
}

impl Toolbar {
    fn field(self, title: &str, display: String, font: TextStyle, accent: Color) -> El {
        if self != Self::Settings && title == "Effort" {
            return icon(&EFFORT, 15.0).color(accent);
        }
        text(display)
            .min_w(0.0)
            .shrink()
            .font(font)
            .color(accent)
            .max_w(if self == Self::Settings { 440.0 } else { 180.0 })
            .truncate_middle()
    }

    fn setting(self, title: &'static str, value: &str, display: String, accent: Color) -> Button {
        let label = if value.is_empty() {
            title.to_owned()
        } else {
            format!("{title} · {value}")
        };
        let display = if self == Self::Settings {
            label.clone()
        } else {
            display
        };
        let button = Button::new(&label).help(label);
        let button = match self {
            Self::Welcome | Self::Settings => button.variant(ButtonVariant::Ghost),
            Self::Conversation => button
                .variant(ButtonVariant::GhostMuted)
                .control_size(ControlSize::Small),
        };
        button.label_with(move |font, _| self.field(title, display, font, accent))
    }
}

pub(super) fn actions(s: &State, snap: &Snapshot, k: &Kit, style: Toolbar) -> El {
    let mut actions = match style {
        Toolbar::Welcome => row().center_y().flex_wrap(),
        Toolbar::Conversation => row().center_y(),
        Toolbar::Settings => col().items_start(),
    }
    .w_full()
    .min_w(0.0)
    .gap(3.0);
    if !s.presentation.navigation.settings {
        return if style == Toolbar::Welcome {
            work_actions(actions, s, snap, k)
        } else {
            actions
        };
    }
    if let Some(mode) = &snap.mode {
        let label = mode
            .choices
            .iter()
            .find(|c| c.value == mode.selected)
            .map_or(mode.selected.as_str(), |c| c.label.as_str());
        actions = actions.child(
            style
                .setting("Mode", label, format!("[{label}]"), k.c.warning.fg)
                .on_press(|s: &mut State| {
                    if !s.modal() && !s.closing {
                        s.page = Page::Modes;
                    }
                })
                .build(k),
        );
    }
    let actions = host_settings(actions, s, snap, k, style);
    if style == Toolbar::Welcome {
        work_actions(actions.child(el().grow(1.0)), s, snap, k)
    } else {
        actions
    }
}

fn host_settings(mut actions: El, s: &State, snap: &Snapshot, k: &Kit, style: Toolbar) -> El {
    let agent = s.session.actor_name(&snap.selected_agent);
    let model = snap.model.as_ref().map(|m| m.label()).unwrap_or("");
    let effort = snap
        .model
        .as_ref()
        .and_then(|m| m.effort.as_deref())
        .unwrap_or("");
    for (command, title, value, color) in [
        ("agents", "Agent", agent, *LIGHT),
        ("model", "Model", model, *CYAN),
        ("effort", "Effort", effort, *MUTED),
    ] {
        let display = if value.is_empty() { title } else { value }.to_owned();
        if snap.commands.iter().any(|c| c.name == command) {
            let room = snap.conversation.clone();
            let control = style
                .setting(title, value, display, color)
                .on_press(move |s: &mut State| {
                    if !s.working() && !s.modal() {
                        crate::navigation::open_host_page(s, &room, command);
                    }
                })
                .build(k)
                .min_w(0.0)
                .shrink()
                .disabled(s.working());
            actions = actions.child(control);
        } else if !value.is_empty() {
            let label = format!("{title} · {value}");
            let display = if style == Toolbar::Settings {
                label.clone()
            } else {
                display
            };
            let mut field = style.field(
                title,
                display,
                FontRole::Caption.or(TextStyle::new(12.0, 450.0)),
                color,
            );
            if style != Toolbar::Settings && command == "effort" {
                field = field.role("img").label(&label);
            }
            actions = actions.child(field.help(label));
        }
    }
    actions
}

pub(super) fn work_actions(mut actions: El, s: &State, snap: &Snapshot, k: &Kit) -> El {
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
    if !s.session.sends_after_interruption() && s.can_send_now() {
        let label = if can_send(s) {
            "Send now"
        } else {
            "Answer now"
        };
        actions = actions.child(
            Button::new(label)
                .variant(ButtonVariant::Outline)
                .help("Interrupt the current work and answer now (Ctrl+Enter or Ctrl+S)")
                .on_press(State::send_now)
                .build(k),
        );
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
        s.session
            .report_error("The clipboard image exceeds the attachment limit.");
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
        Ok(()) => {}
        Err(error) => s.session.report_error(error.to_string()),
    }
    true
}

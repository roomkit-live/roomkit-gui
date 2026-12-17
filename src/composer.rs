mod activity;
pub(crate) mod input;
mod modes;

pub(crate) use modes::mode_menu;

use crate::{
    state::{Page, State},
    theme::*,
    view::button,
};
use roomkit_tui::protocol::{Command, Snapshot};
use rune::{Align, Color, El, Icon, Key, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextArea};

static SEND: Icon = Icon {
    name: "roomkit-reply-send",
    view: 20.0,
    body: r#"<path d="M10 16V4m-5 5 5-5 5 5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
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

pub(crate) fn footer(s: &State, snap: &Snapshot, k: &Kit, width: f32) -> El {
    let mut footer = col().key("conversation-footer").w_full().min_w(0.);
    let mut available = width;
    if s.presentation.composer.is_none() {
        const INSET: f32 = 10.;
        footer = footer
            .px(INSET)
            .py(7.)
            .radius(15.)
            .fill(*RAIL)
            .border(1., *LINE);
        available -= 2. * (INSET + 1.);
    }
    footer
        .child(activity::status(s, snap, k, available))
        .child(composer(s, snap, k, available))
}

pub(crate) fn composer(s: &State, snap: &Snapshot, k: &Kit, width: f32) -> El {
    let layout = s.presentation.composer;
    let placeholder = layout.map_or("Reply…", |layout| layout.placeholder);
    let has_input = can_send(s);
    let glyph = if layout.is_some() {
        &rune_kit::glyphs::ARROW_RIGHT
    } else {
        &SEND
    };
    let variant = if layout.is_some() || has_input {
        IconButtonVariant::Contrast
    } else {
        IconButtonVariant::GhostMuted
    };
    let send = IconButton::new(glyph)
        .label(s.labels.composer.send)
        .help(s.labels.composer.send_help)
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
        composer = composer.child(caption(s.labels.composer.waiting_to_send));
    } else if s.can_send_now()
        && snap.can_steer
        && !s.edit.text.trim().is_empty()
        && s.session.images().is_empty()
    {
        composer = composer.child(caption(s.labels.composer.steer_hint).pt(6.).px(6.));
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
    // Hints and completions come and go above the focused editor.
    let input = row()
        .key("composer-input")
        .w_full()
        .min_w(0.)
        .center_y()
        .gap(6.)
        .py(4.)
        .child(field.grow(1.).min_w(0.))
        .child(send);
    composer.child(input).child(
        reply_toolbar(s, snap, k, width)
            .key("composer-toolbar")
            .pt(6.)
            .border_sides([1., 0., 0., 0.], *LINE),
    )
}

fn reply_toolbar(s: &State, snap: &Snapshot, k: &Kit, width: f32) -> El {
    let compact = width < 680.0;
    let mut settings = row().min_w(0.0).w(0.0).grow(1.0).center_y();
    if compact && s.presentation.navigation.settings {
        if width >= 430.
            && let Some(mode) = &snap.mode
        {
            settings = settings.child(modes::button(mode, Toolbar::Conversation, k));
        }
        let room = snap.conversation.clone();
        settings = settings.child(
            IconButton::new(&SETTINGS)
                .label("Conversation settings")
                .help("Mode, agent, model and reasoning effort")
                .variant(IconButtonVariant::GhostMuted)
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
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
    let note = s.labels.composer.note;
    row()
        .w_full()
        .min_w(0.0)
        .center_y()
        .gap(6.0)
        .child(settings)
        .child(
            caption(note)
                .font(FontRole::Caption.or(rune::TextStyle::new(11.0, 400.0)))
                .align(Align::Center)
                .max_w((width - 144.0).max(0.0))
                .truncate()
                .help(note),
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
            .on_press(close)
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
    let mut area = col().w_full().min_w(0.0).child(editor_field(
        field,
        s.labels.composer.message,
        &editor_kit,
    ));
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

fn editor_field(field: TextArea, label: &str, k: &Kit) -> El {
    field
        .width(None)
        .label(label)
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
            actions.children(work_actions(s, snap, k))
        } else {
            actions
        };
    }
    if let Some(mode) = &snap.mode {
        actions = actions.child(modes::button(mode, style, k));
    }
    let actions = host_settings(actions, s, snap, k, style);
    if style == Toolbar::Welcome {
        actions
            .child(el().grow(1.0))
            .children(work_actions(s, snap, k))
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

pub(super) fn work_actions(s: &State, snap: &Snapshot, k: &Kit) -> Option<El> {
    let mut actions = Vec::new();
    if !s.session.images().is_empty() {
        actions.push(
            button(
                (s.labels.composer.remove_image)(s.session.images().len()),
                |s| s.session.remove_last_image(),
                k,
            )
            .disabled(s.session.images_pending()),
        );
    }
    if !s.session.sends_after_interruption() && s.can_send_now() {
        let words = &s.labels.composer;
        let label = if can_send(s) {
            words.send_now
        } else {
            words.answer_now
        };
        actions.push(
            Button::new(label)
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Large)
                .help(words.send_now_help)
                .on_press(State::send_now)
                .build(k),
        );
    }
    if let Some(run) = s
        .session
        .active_run()
        .cloned()
        .filter(|_| snap.can_interrupt)
    {
        actions.push(
            Button::new(s.labels.composer.interrupt)
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Large)
                .skin_with(|skin| {
                    skin.fill(ROSE.alpha(0.08))
                        .ring(Some((1., ROSE.alpha(0.32))))
                        .ink(*ROSE)
                })
                .leading(el().size(9., 9.).radius(2.).fill(*ROSE))
                .disabled(s.session.interrupting())
                .on_press(move |s: &mut State| {
                    if s.session.active_run() == Some(&run)
                        && s.session.snapshot().is_some_and(|snap| snap.can_interrupt)
                        && !s.session.interrupting()
                    {
                        s.send(Command::Interrupt { run: run.clone() });
                    }
                })
                .build(k)
                .key("interrupt"),
        );
    }
    (!actions.is_empty()).then(|| {
        row()
            .min_w(0.)
            .center_y()
            .gap(8.)
            .flex_wrap()
            .justify_end()
            .children(actions)
    })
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
            .report_error(s.labels.attachments.clipboard_too_large);
        return true;
    }
    s.session.set_draft(&s.edit.text);
    let upload = ImageUpload::png(
        format!("clipboard-{}.png", s.session.images().len() + 1),
        STANDARD.encode(image.png()),
        width,
        height,
    );
    if let Err(error) = s.session.add_image(upload) {
        s.report_session_error(&error);
    }
    true
}

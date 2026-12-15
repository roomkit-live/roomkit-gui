//! Keep the conversation's mode recognizable in the toolbar and in the chooser.
use super::{SETTINGS, Toolbar};
use crate::{
    decisions,
    state::{Page, State},
    theme::*,
    view::{heading, invoke},
};
use roomkit_tui::protocol::{Choice, ModeState, Snapshot};
use rune::{Color, El, Icon, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, glyphs};

static APPROVAL: Icon = Icon {
    name: "roomkit-mode-approval",
    view: 24.,
    body: r#"<path d="M12 2 3.5 5.5v5c0 5.2 3.4 9.2 8.5 11.5 5.1-2.3 8.5-6.3 8.5-11.5v-5L12 2Zm-4 9.7 2.7 2.7 5.3-5.3" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static PLAN: Icon = Icon {
    name: "roomkit-mode-plan",
    view: 24.,
    body: r#"<g stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"><rect x="4" y="4" width="16" height="18" rx="3"/><rect x="8.5" y="2" width="7" height="4" rx="1.5"/><path d="M8 11h.2m3.3 0H16m-8 5h.2m3.3 0H16"/></g>"#,
};
static BOLT: Icon = Icon {
    name: "roomkit-mode-bolt",
    view: 24.,
    body: r#"<path d="M14 2 4 14h7l-1 8 10-12h-7l1-8Z" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

// Only decorate known mode values. The host supplies all labels, behavior and policy.
fn appearance(command: &str, value: &str) -> (&'static Icon, Color) {
    match (command, value) {
        ("mode", "ask") => (&APPROVAL, *LIGHT),
        ("mode", "plan") => (&PLAN, *CYAN),
        ("mode", "yolo") => (&BOLT, *AMBER),
        _ => (&SETTINGS, *LIGHT),
    }
}

pub(super) fn button(mode: &ModeState, style: Toolbar, k: &Kit) -> El {
    let current = mode.choices.iter().find(|c| c.value == mode.selected);
    let name = current.map_or(mode.selected.as_str(), |c| c.label.as_str());
    let label = format!("Mode · {name}");
    let (glyph, ink) = appearance(&mode.command, &mode.selected);
    let display = if style == Toolbar::Settings {
        label.clone()
    } else {
        name.to_owned()
    };
    let size = if style == Toolbar::Conversation {
        ControlSize::Small
    } else {
        ControlSize::Large
    };
    Button::new(&label)
        .help(
            current
                .filter(|c| !c.description.is_empty())
                .map_or(label, |c| c.description.clone()),
        )
        .variant(ButtonVariant::Ghost)
        .control_size(size)
        .skin_with(move |skin| skin.fill(ink.alpha(0.09)).ink(ink).icon(ink))
        .icon(glyph)
        .label_with(move |font, _| style.field("Mode", display, font, ink))
        .trailing(icon(&glyphs::CHEVRON_DOWN, 12.).color(ink))
        .on_press(|s: &mut State| {
            if !s.modal() && !s.closing {
                s.page = Page::Modes;
            }
        })
        .build(k)
        .key("interaction-mode")
        .min_w(0.)
        .shrink()
}

fn option(mode: &ModeState, choice: &Choice, k: &Kit) -> El {
    let selected = choice.value == mode.selected;
    let (glyph, ink) = appearance(&mode.command, &choice.value);
    let mut title = row().min_w(0.).center_y().flex_wrap().gap(8.).child(
        text(&choice.label)
            .font(FontRole::Emphasis.or(TextStyle::new(16., 600.)))
            .color(*INK)
            .wrap_anywhere(),
    );
    if selected {
        title = title.child(
            row()
                .center_y()
                .gap(3.)
                .child(icon(&glyphs::CHECK, 15.).color(ink))
                .child(caption("Current").color(ink)),
        );
    }
    let mut copy = col().grow(1.).min_w(0.).gap(4.).child(title);
    if !choice.description.is_empty() {
        copy = copy.child(
            caption(&choice.description)
                .font(FontRole::Label.or(TextStyle::new(14., 400.).lh(20.)))
                .wrap_anywhere(),
        );
    }
    k.interactive(
        row()
            .w_full()
            .min_w(0.)
            .gap(14.)
            .center_y()
            .padding(15.)
            .radius(11.)
            .fill(if selected { ink.alpha(0.065) } else { *RAIL })
            .border(1., if selected { ink.alpha(0.8) } else { *LINE }),
    )
    .role("button")
    .focusable(true)
    .label(&choice.label)
    .description(&choice.description)
    .a11y_selected(selected)
    .child(
        el().size(38., 38.)
            .shrink_by(0.)
            .center()
            .radius(10.)
            .fill(ink.alpha(0.12))
            .child(icon(glyph, 21.).color(ink))
            .a11y_hidden(),
    )
    .child(copy.a11y_hidden())
}

fn close(s: &mut State, tx: &mut Tx) {
    if s.page == Page::Modes && !s.modal() && !s.closing {
        s.page = Page::Conversation;
        tx.focus_when_shown("composer", false);
    }
}

pub(crate) fn mode_menu(s: &State, snap: &Snapshot, mode: &ModeState, k: &Kit) -> El {
    let mut options = col().w_full().min_w(0.).gap(10.);
    let can_switch = s.session.cycle_mode().is_some();
    for choice in &mode.choices {
        let room = snap.conversation.clone();
        let command = mode.command.clone();
        let value = choice.value.clone();
        options = options.child(
            option(mode, choice, k)
                .disabled(!can_switch && value != mode.selected)
                .on_press(move |s: &mut State, tx: &mut Tx| {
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
                        && (current.selected == value
                            || (s.session.cycle_mode().is_some()
                                && s.send(invoke(&command, &value)).is_some()))
                    {
                        close(s, tx);
                    }
                }),
        );
    }
    let content = col()
        .gap(17.)
        .child(decisions::header(&SETTINGS, "Interaction mode", None))
        .child(heading("How should the agent work?").wrap_anywhere())
        .child(options);
    let footer = row()
        .gap(12.)
        .center_y()
        .child(
            caption("Select a mode to switch immediately in this conversation.")
                .grow(1.)
                .min_w(0.)
                .wrap_anywhere(),
        )
        .child(
            decisions::action("Close", false)
                .on_press(close)
                .build(k)
                .key("close-modes"),
        );
    decisions::prompt(
        format!("modes-{}", snap.conversation.as_str()),
        content,
        footer,
        k,
    )
    .on_escape(close)
}

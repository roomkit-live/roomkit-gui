mod context;

use crate::{
    navigation::{AGENT, DETAILS},
    state::State,
    theme::*,
    view::{heading, invoke},
};
use roomkit_tui::protocol::{
    SidebarAction, SidebarContent, SidebarEntry, SidebarSection, SidebarTone, Snapshot,
};
use rune::{Color, El, ScrollSpec, TextStyle, col, icon, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit};

pub(crate) const WIDTH: f32 = 312.0;

/// The host offers this action only in a delegated room.
pub(crate) fn back_button(s: &State, snap: &Snapshot, k: &Kit) -> Option<El> {
    let action = s
        .session
        .sidebar()?
        .spec()
        .sections
        .iter()
        .find_map(|section| {
            let SidebarContent::Entries { entries } = &section.content else {
                return None;
            };
            entries
                .iter()
                .filter_map(|e| e.action.as_ref())
                .find(|a| a.command == "back" && a.arguments.is_empty())
        })?
        .clone();
    let room = snap.conversation.clone();
    Some(
        rune_kit::Button::new("Back to conversation")
            .variant(rune_kit::ButtonVariant::Ghost)
            .control_size(rune_kit::ControlSize::Small)
            .on_press(move |s: &mut State| invoke_offered(s, &room, &action))
            .build(k)
            .key("back-to-conversation"),
    )
}

pub(crate) fn details(s: &State, snap: &Snapshot, k: &Kit) -> Option<El> {
    let sidebar = s.session.sidebar()?.spec();
    let close = IconButton::new(k.glyph.close)
        .variant(IconButtonVariant::GhostMuted)
        .label("Close details")
        .help("Close details")
        .on_press(|s: &mut State, tx: &mut rune::Tx| {
            s.details = Some(false);
            tx.focus_when_shown("composer", false);
        })
        .build(k);
    let header = row()
        .w_full()
        .center_y()
        .px(16.0)
        .py(12.0)
        .gap(9.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], *LINE)
        .child(icon(&DETAILS, 18.0).color(*LIGHT).a11y_hidden())
        .child(
            heading(&sidebar.title)
                .font(FontRole::Title.or(TextStyle::new(18.0, 650.0)))
                .min_w(0.0)
                .grow(1.0),
        )
        .child(close);
    let mut body = col().w_full().max_w(680.0).padding(12.0).gap(10.0);
    let mut version = None;
    for section in &sidebar.sections {
        if let Some(action) = &section.action
            && action.command == "update"
            && action.arguments.is_empty()
            && matches!(&section.content, SidebarContent::Entries { entries } if entries.is_empty())
        {
            let room = snap.conversation.clone();
            let action = action.clone();
            let button = rune_kit::Button::new(&section.title)
                .variant(rune_kit::ButtonVariant::Ghost)
                .control_size(rune_kit::ControlSize::Small)
                .on_press(move |s: &mut State| invoke_offered(s, &room, &action))
                .build(k)
                .key("application-version")
                .description("Open application updates")
                .help(
                    s.session
                        .application_info()
                        .unwrap_or("Open application updates"),
                );
            version = Some(row().w_full().justify_end().px(12.).py(4.).child(button));
        } else if let Some(card) = section_view(s, snap, section, k) {
            body = body.child(card);
        }
    }
    let scroll = col()
        .key(format!("details-scroll-{}", snap.conversation.as_str()))
        .w_full()
        .min_h(0.0)
        .grow(1.0)
        .items_center()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body);
    let mut pane = col()
        .key("details")
        .w(WIDTH)
        .h_full()
        .min_h(0.0)
        .fill(*RAIL)
        .border_sides([0.0, 0.0, 0.0, 1.0], *LINE)
        .child(header)
        .child(scroll);
    if let Some(version) = version {
        pane = pane.child(version);
    }
    Some(pane)
}

fn section_view(s: &State, snap: &Snapshot, section: &SidebarSection, k: &Kit) -> Option<El> {
    let mut card = col().w_full().min_w(0.0).gap(8.0).padding(12.0).radius(9.0);
    if matches!(
        section.content,
        SidebarContent::Agent
            | SidebarContent::Context
            | SidebarContent::ContextBreakdown { .. }
            | SidebarContent::Meter { .. }
    ) {
        card = card.fill(*SLATE);
    } else {
        card = card.border(1.0, *LINE);
    }
    let title = row()
        .w_full()
        .center_y()
        .child(section_label(&section.title).min_w(0.0).grow(1.0));
    if let Some(action) = section
        .action
        .as_ref()
        .filter(|a| a.command == "downloads" && a.arguments.starts_with("dismiss "))
    {
        let action = action.clone();
        let room = snap.conversation.clone();
        let dismiss = IconButton::new(k.glyph.close)
            .variant(IconButtonVariant::GhostMuted)
            .label("Dismiss completed downloads")
            .help("Dismiss completed downloads")
            .on_press(move |s: &mut State| invoke_offered(s, &room, &action))
            .build(k)
            .key("dismiss-downloads");
        card = card.child(title.child(dismiss));
    } else {
        card = card.child(action_row(
            title,
            &section.title,
            "",
            section.action.as_ref(),
            snap,
            k,
        ));
    }
    match &section.content {
        SidebarContent::Agent => card = card.child(agent(s, snap)),
        SidebarContent::Context => card = card.child(context::usage(s, &[], None, k)),
        SidebarContent::ContextBreakdown { parts, remainder } => {
            card = card.child(context::usage(s, parts, Some(remainder), k))
        }
        SidebarContent::Meter { segments, capacity } => {
            card = card.child(context::meter(segments, *capacity, k))
        }
        SidebarContent::Entries { entries } => {
            for entry in entries {
                if s.task_rooms
                    && entry
                        .action
                        .as_ref()
                        .is_some_and(|a| a.command == "back" && a.arguments.is_empty())
                {
                    continue;
                }
                card = card.child(entry_view(entry, snap, s.task_rooms, k));
            }
        }
        _ => return None,
    }
    Some(card)
}

fn agent(s: &State, snap: &Snapshot) -> El {
    let mut card = col().w_full().gap(8.0).child(
        row()
            .w_full()
            .gap(9.0)
            .center_y()
            .child(tile(&AGENT))
            .child(
                text(s.session.actor_name(&snap.selected_agent))
                    .color(*INK)
                    .font(FontRole::Emphasis.or(TextStyle::new(17.0, 650.0)))
                    .min_w(0.0)
                    .grow(1.0)
                    .wrap_anywhere(),
            ),
    );
    if let Some(model) = &snap.model {
        card = card.child(metric("Model", model.label(), *INK));
        if let Some(effort) = &model.effort {
            card = card.child(metric("Effort", effort, *INK));
        }
    }
    card
}

fn metric(label: &str, value: &str, ink: Color) -> El {
    row()
        .w_full()
        .gap(8.0)
        .justify_between()
        .child(caption(label))
        .child(
            text(value)
                .min_w(0.0)
                .wrap_anywhere()
                .color(ink)
                .font(FontRole::Caption.or(TextStyle::new(12.0, 550.0))),
        )
}

fn entry_view(e: &SidebarEntry, snap: &Snapshot, task_rooms: bool, k: &Kit) -> El {
    let ink = match e.tone {
        SidebarTone::Muted => *MUTED,
        SidebarTone::Accent => *LIGHT,
        SidebarTone::Success => k.c.success.fg,
        SidebarTone::Warning => k.c.warning.fg,
        SidebarTone::Error => k.c.danger.fg,
        _ => *INK,
    };
    let mut copy = col().grow(1.0).min_w(0.0).gap(2.0).child(
        text(&e.label)
            .wrap_anywhere()
            .font(FontRole::Label.or(TextStyle::new(13.0, 500.0)))
            .color(ink),
    );
    if !e.detail.is_empty() {
        copy = copy.child(caption(&e.detail).wrap_anywhere());
    }
    let mut line = row().w_full().gap(6.0).center_y();
    let task = e
        .action
        .as_ref()
        .filter(|a| task_rooms && a.command == "tasks" && !a.arguments.is_empty());
    if task.is_some() {
        line = line.child(icon(&AGENT, 15.).color(ink).a11y_hidden());
    }
    let line = action_row(
        line.child(copy),
        &e.label,
        &e.detail,
        e.action.as_ref(),
        snap,
        k,
    );
    match task {
        Some(action) => line
            .key(format!("task-room-{}", action.arguments))
            .help("Open task conversation"),
        None => line,
    }
}

fn action_row(
    line: El,
    label: &str,
    description: &str,
    action: Option<&SidebarAction>,
    snap: &Snapshot,
    k: &Kit,
) -> El {
    let Some(action) = action.cloned() else {
        return line;
    };
    let room = snap.conversation.clone();
    k.interactive(
        line.py(2.0)
            .radius(4.0)
            .child(icon(k.glyph.caret_right, 14.0).color(*LIGHT).a11y_hidden()),
    )
    .role("button")
    .label(label)
    .description(description)
    .focusable(true)
    .on_press(move |s: &mut State| {
        if s.details != Some(false) {
            invoke_offered(s, &room, &action);
        }
    })
}

fn invoke_offered(
    s: &mut State,
    room: &roomkit_tui::protocol::ConversationId,
    action: &SidebarAction,
) {
    if s.modal()
        || s.closing
        || !s
            .session
            .snapshot()
            .is_some_and(|v| &v.conversation == room)
    {
        return;
    }
    let offered = s.session.sidebar().is_some_and(|bar| bar.spec().sections.iter().any(|sec| {
        sec.action.as_ref() == Some(action) || matches!(&sec.content,
            SidebarContent::Entries { entries } if entries.iter().any(|e| e.action.as_ref() == Some(action)))
    }));
    if offered
        && s.files
            .as_mut()
            .is_some_and(|files| files.request_link(&action.command, &action.arguments))
    {
        s.details = Some(false);
        return;
    }
    if offered
        && s.send(invoke(&action.command, &action.arguments)).is_some()
        && s.task_rooms
        && matches!(action.command.as_str(), "tasks" | "back")
    {
        // On narrow windows Details fills the workspace. Reveal the room on navigation.
        s.details = None;
    }
}

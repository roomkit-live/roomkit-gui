use super::History;
use crate::{
    state::{Page, State},
    theme::*,
    view::invoke,
};
use roomkit_tui::protocol::{Item, Snapshot};
use rune::{El, Icon, ScrollSpec, TextStyle, col, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, TextInput};

static REFRESH: Icon = Icon {
    name: "roomkit-refresh",
    view: 24.0,
    body: r#"<path d="M19 9a7.5 7.5 0 1 0 .3 5M19 4v5h-5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub fn offered(s: &State, snap: &Snapshot) -> bool {
    s.history.is_some() && snap.commands.iter().any(|c| c.name == "resume")
}

pub fn list(s: &State, snap: &Snapshot, k: &Kit) -> El {
    let Some(history) = &s.history else {
        return col();
    };
    let refresh = IconButton::new(&REFRESH)
        .variant(IconButtonVariant::GhostMuted)
        .label("Refresh conversations")
        .help("Refresh conversations")
        .disabled(history.pending.is_some() || s.navigation_locked())
        .on_press(|s: &mut State| {
            if let Some(history) = &mut s.history {
                history.refresh();
            }
        })
        .build(k);
    let header = row()
        .w_full()
        .center_y()
        .child(
            text("Conversations")
                .color(*INK)
                .font(TextStyle::new(13.0, 600.0))
                .grow(1.0),
        )
        .child(refresh);
    let search = TextInput::new(&s.history_filter)
        .width(None)
        .label("Search conversations")
        .placeholder("Search conversations")
        .on_edit(|s: &mut State| &mut s.history_filter)
        .build(k)
        .key("history-search")
        .disabled(s.navigation_locked());
    let rows = matching_rows(s, snap, history, k);
    col()
        .w_full()
        .min_h(0.0)
        .grow(1.0)
        .gap(6.0)
        .child(header)
        .child(search)
        .child(
            rows.key("history-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                }),
        )
}

fn matching_rows(s: &State, snap: &Snapshot, history: &History, k: &Kit) -> El {
    let query = s.history_filter.text.trim().to_lowercase();
    let matches = |v: &str| v.to_lowercase().contains(&query);
    let mut rows = col().gap(2.0).w_full();
    let current = snap.conversation.as_str();
    let mut count = 0;
    for c in &history.entries {
        let active = c.value == current;
        let preview_matches = active
            && !query.is_empty()
            && snap
                .items
                .iter()
                .find_map(|item| match item {
                    Item::Message(m) if Some(&m.actor) == snap.local_actor.as_ref() => {
                        Some(&m.text)
                    }
                    _ => None,
                })
                .is_some_and(|value| matches(value));
        if matches(&c.label) || matches(&c.value) || matches(&c.description) || preview_matches {
            rows = rows.child(entry(
                s,
                snap,
                &c.value,
                &c.label,
                &c.description,
                active,
                k,
            ));
            count += 1;
        }
    }
    if let Some(reason) = &history.error {
        rows = rows.child(caption(reason));
    } else if history.pending.is_some() && history.entries.is_empty() {
        rows = rows.child(caption("Loading conversations…"));
    } else if count == 0 {
        rows = rows.child(if query.is_empty() {
            empty_state(
                &crate::navigation::HISTORY,
                "No conversations yet",
                "Start a conversation and send a message. You can return to it here.",
            )
        } else {
            no_matches("No matching conversations", k)
        });
    }
    rows
}

fn entry(
    s: &State,
    snap: &Snapshot,
    id: &str,
    label: &str,
    detail: &str,
    current: bool,
    k: &Kit,
) -> El {
    let room = snap.conversation.clone();
    let target = id.to_owned();
    let disabled = s.navigation_locked() || (!current && !s.can_switch());
    let line = row()
        .w_full()
        .min_w(0.0)
        .h(32.0)
        .px(9.0)
        .radius(6.0)
        .center_y()
        .child(
            text(label)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .font(TextStyle::new(13.0, if current { 600.0 } else { 450.0 }))
                .color(if current { *LIGHT } else { *INK })
                .a11y_hidden(),
        );
    let select = k
        .interactive(if current {
            line.fill(*ACTIVE).current(rune::Current::Page)
        } else {
            line
        })
        .key(format!("history-{id}"))
        .role("button")
        .label(label)
        .description(if current {
            format!("Current conversation · {detail}")
        } else {
            detail.to_owned()
        })
        .help(if detail.is_empty() {
            label.to_owned()
        } else {
            format!("{label}\n{detail}")
        })
        .focusable(true)
        .disabled(disabled)
        .on_press_tx(move |s: &mut State, tx| {
            if s.navigation_locked()
                || !s
                    .session
                    .snapshot()
                    .is_some_and(|snap| snap.conversation == room && offered(s, snap))
            {
                return;
            }
            if target == room.as_str() {
                s.leave_dialog();
                s.page = Page::Conversation;
                s.details = s.details.map(|_| false);
                tx.focus_when_shown("composer", false);
            } else if s
                .history
                .as_ref()
                .is_some_and(|h| h.entries.iter().any(|c| c.value == target))
            {
                s.switch(invoke("resume", &target));
            }
        });
    if s.prepare_removal.is_none() {
        return select;
    }
    row()
        .key(format!("conversation-{id}"))
        .w_full()
        .center_y()
        .gap(2.0)
        .child(select.grow(1.0).min_w(0.0))
        .child(crate::removal::trigger(s, &snap.conversation, id, label, k))
}

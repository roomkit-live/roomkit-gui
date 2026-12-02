//! Project-owned history with a read-only catalogue and host-confirmed navigation.
use crate::{
    state::{Page, State},
    theme::*,
    view::invoke,
};
use roomkit_tui::protocol::{Choice, ConversationId, Item, RequestId, Snapshot};
use rune::{El, Icon, ScrollSpec, TextStyle, col, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, TextInput};
use std::sync::mpsc::{Receiver, TryRecvError};

type Response = Receiver<Result<Vec<Choice>, String>>;

/// Nonblocking project catalogue read. The argument is the current conversation ID.
/// Entries are in display order, and their opaque values are the host's resume arguments.
pub type HistoryLoader = Box<dyn Fn(&str) -> Response + Send>;

pub(crate) struct History {
    load: HistoryLoader,
    room: Option<ConversationId>,
    pending: Option<(ConversationId, Response)>,
    entries: Vec<Choice>,
    error: Option<String>,
    pub switching: Option<RequestId>,
}

impl History {
    pub fn new(load: HistoryLoader) -> Self {
        Self {
            load,
            room: None,
            pending: None,
            entries: Vec::new(),
            error: None,
            switching: None,
        }
    }

    pub fn poll(&mut self, room: Option<&ConversationId>) -> bool {
        let moved = self.room.as_ref() != room;
        if moved {
            self.room = room.cloned();
            self.entries.clear();
            self.error = None;
            self.switching = None;
            self.refresh();
        }
        let Some((requested, rx)) = &self.pending else {
            return moved;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return moved,
            Err(TryRecvError::Disconnected) => Err("Conversation history is unavailable.".into()),
        };
        let stale = self.room.as_ref() != Some(requested);
        self.pending = None;
        if stale {
            self.refresh();
        } else {
            match result {
                Ok(entries) => self.entries = entries,
                Err(error) => {
                    self.entries.clear();
                    self.error = Some(error);
                }
            }
        }
        true
    }

    fn refresh(&mut self) {
        if self.pending.is_none()
            && let Some(room) = &self.room
        {
            self.error = None;
            self.pending = Some((room.clone(), (self.load)(room.as_str())));
        }
    }
}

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
        .disabled(history.pending.is_some())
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
        .key("history-search");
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
    let name = snap
        .title
        .split_once(" · ")
        .map_or(snap.title.as_str(), |(title, _)| title);
    let current = snap.conversation.as_str();
    let mut count = 0;
    let preview = snap
        .items
        .iter()
        .find_map(|item| match item {
            Item::Message(m) if Some(&m.actor) == snap.local_actor.as_ref() => {
                Some(m.text.as_str())
            }
            _ => None,
        })
        .unwrap_or("");
    if matches(name) || matches(current) || (!query.is_empty() && matches(preview)) {
        rows = rows.child(entry(s, snap, current, name, current, true, k));
        count += 1;
    }
    for c in &history.entries {
        if c.value != current && (matches(&c.label) || matches(&c.value) || matches(&c.description))
        {
            rows = rows.child(entry(s, snap, &c.value, &c.label, &c.description, false, k));
            count += 1;
        }
    }
    if let Some(reason) = &history.error {
        rows = rows.child(caption(reason));
    } else if history.pending.is_some() && history.entries.is_empty() {
        rows = rows.child(caption("Loading conversations…"));
    } else if count == 0 {
        rows = rows.child(caption("No matching conversations."));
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
    let disabled = s.modal() || s.closing || (!current && !s.can_switch());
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
    k.interactive(if current {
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
    .help(format!("{label}\n{detail}"))
    .focusable(true)
    .disabled(disabled)
    .on_press_tx(move |s: &mut State, tx| {
        if s.modal()
            || s.closing
            || !s
                .session
                .snapshot()
                .is_some_and(|snap| snap.conversation == room && offered(s, snap))
        {
            return;
        }
        if target == room.as_str() {
            s.page = Page::Conversation;
            s.details = false;
            tx.focus_when_shown("composer", false);
        } else if s
            .history
            .as_ref()
            .is_some_and(|h| h.entries.iter().any(|c| c.value == target))
        {
            s.switch(invoke("resume", &target));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn a_stale_catalogue_is_discarded_and_a_failed_read_can_be_retried() {
        let (requests, calls) = mpsc::channel();
        let mut history = History::new(Box::new(move |room| {
            let (tx, rx) = mpsc::channel();
            requests.send((room.to_owned(), tx)).unwrap();
            rx
        }));
        let first = ConversationId::from("first");
        let second = ConversationId::from("second");
        assert!(history.poll(Some(&first)));
        let (room, stale) = calls.try_recv().unwrap();
        assert_eq!(room, "first");
        assert!(history.poll(Some(&second)));
        assert!(calls.try_recv().is_err());
        stale
            .send(Ok(vec![Choice::new("stale", "Old result")]))
            .unwrap();
        assert!(history.poll(Some(&second)));
        assert!(history.entries.is_empty());
        let (room, failed) = calls.try_recv().unwrap();
        assert_eq!(room, "second");
        drop(failed);
        assert!(history.poll(Some(&second)));
        assert!(history.error.is_some());
        history.refresh();
        let (_, retry) = calls.try_recv().unwrap();
        retry
            .send(Ok(vec![Choice::new("first", "First chat")]))
            .unwrap();
        assert!(history.poll(Some(&second)));
        assert!(history.error.is_none());
        assert_eq!(history.entries[0].value, "first");
    }
}

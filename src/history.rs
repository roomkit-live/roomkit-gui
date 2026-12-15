//! Project-owned history with a read-only catalogue and host-confirmed navigation.
mod list;
pub(crate) mod rename;
pub(crate) mod tabs;
pub(crate) use list::{list, offered};
pub use rename::HistoryRename;

/// Labels for catalogue editing controls, including keyboard and accessible names.
#[derive(Clone, Copy)]
pub struct HistoryActionLabels {
    /// Rename action on a row.
    pub rename: &'static str,
    /// Delete action on a row.
    pub delete: &'static str,
    /// Editable title field.
    pub title: &'static str,
    /// Accept the edited title.
    pub save: &'static str,
    /// Dismiss an edit or confirmation.
    pub cancel: &'static str,
    /// Heading asking for deletion confirmation.
    pub confirm: &'static str,
    /// Commit permanent deletion.
    pub delete_permanently: &'static str,
    /// Progress while deletion completes.
    pub deleting: &'static str,
    /// Confirmation naming the target and explaining what will be removed.
    pub warning: fn(&str) -> String,
}

impl Default for HistoryActionLabels {
    fn default() -> Self {
        Self {
            rename: "Rename",
            delete: "Delete",
            title: "Conversation title",
            save: "Save",
            cancel: "Cancel",
            confirm: "Delete conversation?",
            delete_permanently: "Delete permanently",
            deleting: "Deleting conversation…",
            warning: |title| {
                format!("“{title}” and its local message history will be permanently deleted.")
            },
        }
    }
}

use roomkit_tui::protocol::{Choice, ConversationId, RequestId, Snapshot};
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, TryRecvError},
};

type Response = Receiver<Result<Vec<Choice>, String>>;

/// Nonblocking project catalogue read. The argument is the current conversation ID.
/// Entries may include the current room. Dated entries sort by last activity;
/// others retain host order. Opaque values are the host's resume arguments.
pub type HistoryLoader = Box<dyn Fn(&str) -> Response + Send>;

pub(crate) struct History {
    // The empty room the host created to safely detach from a deleted conversation.
    pub replacement_draft: Option<ConversationId>,
    load: HistoryLoader,
    room: Option<ConversationId>,
    pending: Option<(ConversationId, Response)>,
    entries: Vec<Choice>,
    error: Option<String>,
    title: String,
    pub switching: Option<RequestId>,
    pub tabs: Option<tabs::Tabs>,
    /// What the list says when the host stops answering.
    pub unavailable: &'static str,
}

impl History {
    pub fn new(load: HistoryLoader) -> Self {
        Self {
            load,
            replacement_draft: None,
            room: None,
            pending: None,
            entries: Vec::new(),
            error: None,
            title: String::new(),
            switching: None,
            tabs: None,
            unavailable: crate::HistoryListLabels::default().unavailable,
        }
    }

    pub fn poll(&mut self, snapshot: Option<&Snapshot>) -> bool {
        let room = snapshot.map(|snap| &snap.conversation);
        let mut changed = false;
        let moved = self.room.as_ref() != room;
        if moved {
            self.room = room.cloned();
            if room.is_none() {
                self.entries.clear();
            }
            self.title.clear();
            self.error = None;
            self.switching = None;
            self.refresh();
        }
        if let Some(snap) = snapshot
            && (moved || self.title != snap.title)
        {
            let id = snap.conversation.as_str();
            let name = snap
                .title
                .split_once(" · ")
                .map_or(snap.title.as_str(), |(name, _)| name);
            if let Some(entry) = self.entries.iter_mut().find(|c| c.value == id) {
                if !moved {
                    entry.label = name.to_owned();
                }
            } else {
                self.entries.insert(0, Choice::new(id, name));
            }
            self.title.clone_from(&snap.title);
            if let Some(tabs) = &mut self.tabs {
                tabs.visit(&snap.conversation);
            }
            changed = true;
        }
        let Some((requested, rx)) = &self.pending else {
            return moved || changed;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return moved || changed,
            Err(TryRecvError::Disconnected) => Err(self.unavailable.into()),
        };
        let stale = self.room.as_ref() != Some(requested);
        self.pending = None;
        if stale {
            self.refresh();
        } else {
            match result {
                Ok(entries) => self.merge(entries),
                Err(error) => {
                    self.error = Some(error);
                }
            }
        }
        true
    }

    // Selecting a row must keep its position and all visible neighbours. Only new
    // conversations enter the list in the host's order, and missing ones leave it.
    fn merge(&mut self, incoming: Vec<Choice>) {
        let mut known: HashMap<_, _> = incoming.iter().map(|c| (c.value.as_str(), c)).collect();
        let current = self.room.as_ref().map(ConversationId::as_str);
        self.entries.retain_mut(|entry| {
            if let Some(updated) = known.remove(entry.value.as_str()) {
                entry.clone_from(updated);
                true
            } else {
                Some(entry.value.as_str()) == current
            }
        });
        self.entries.extend(
            incoming
                .iter()
                .filter(|c| known.contains_key(c.value.as_str()))
                .cloned(),
        );
        if let Some(tabs) = &mut self.tabs {
            tabs.retain(&self.entries);
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.entries.iter().any(|c| c.value == id)
    }

    pub fn removed(&mut self, id: &str) {
        self.entries.retain(|c| c.value != id);
        if let Some(tabs) = &mut self.tabs {
            tabs.remove(id);
        }
        self.pending = None;
        self.refresh();
    }

    pub(crate) fn refresh(&mut self) {
        if self.pending.is_none()
            && let Some(room) = &self.room
        {
            self.error = None;
            self.pending = Some((room.clone(), (self.load)(room.as_str())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn selection_keeps_rows_visible_in_order_during_and_after_a_refresh() {
        let (queries, loads) = mpsc::channel();
        let mut history = History::new(Box::new(move |_| {
            let (tx, rx) = mpsc::channel();
            queries.send(tx).unwrap();
            rx
        }));
        let snap =
            |id: &str| Snapshot::new(id, id, roomkit_tui::protocol::Actor::new("code", "Code"));
        let row = |id: &str| Choice::new(id, id);
        let ids = |history: &History| {
            history
                .entries
                .iter()
                .map(|c| c.value.clone())
                .collect::<Vec<_>>()
        };
        history.poll(Some(&snap("a")));
        loads
            .recv()
            .unwrap()
            .send(Ok(vec![row("b"), row("c")]))
            .unwrap();
        history.poll(Some(&snap("a")));
        let initial = ids(&history);
        history.poll(Some(&snap("c")));
        assert_eq!(ids(&history), initial);
        loads
            .recv()
            .unwrap()
            .send(Ok(vec![row("b"), row("a")]))
            .unwrap();
        history.poll(Some(&snap("c")));
        assert_eq!(ids(&history), initial);
        history.refresh();
        loads
            .recv()
            .unwrap()
            .send(Err("Store busy".into()))
            .unwrap();
        history.poll(Some(&snap("c")));
        assert_eq!(ids(&history), initial);
    }

    #[test]
    fn a_stale_catalogue_is_discarded_and_a_failed_read_can_be_retried() {
        let (requests, calls) = mpsc::channel();
        let mut history = History::new(Box::new(move |room| {
            let (tx, rx) = mpsc::channel();
            requests.send((room.to_owned(), tx)).unwrap();
            rx
        }));
        let snap =
            |id: &str| Snapshot::new(id, id, roomkit_tui::protocol::Actor::new("agent", "Agent"));
        let first = snap("first");
        let second = snap("second");
        assert!(history.poll(Some(&first)));
        let (room, stale) = calls.try_recv().unwrap();
        assert_eq!(room, "first");
        assert!(history.poll(Some(&second)));
        assert!(calls.try_recv().is_err());
        stale
            .send(Ok(vec![Choice::new("stale", "Old result")]))
            .unwrap();
        assert!(history.poll(Some(&second)));
        assert!(history.entries.iter().all(|entry| entry.value != "stale"));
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
        assert_eq!(
            history
                .entries
                .iter()
                .map(|c| c.value.as_str())
                .collect::<Vec<_>>(),
            ["second", "first"]
        );
    }
}

//! Edit a catalogue entry without attaching the window to that conversation.
use crate::{state::State, view::button};
use rune::{El, Icon, TextEdit, Tx, row};
use rune_kit::{IconButton, IconButtonVariant, Kit, TextInput};
use std::sync::mpsc::{self, TryRecvError};

/// Save the new title for the given conversation ID and return the title the host committed.
pub type HistoryRename = Box<dyn Fn(&str, &str) -> mpsc::Receiver<Result<String, String>> + Send>;

pub(crate) struct Renaming {
    pub save: HistoryRename,
    pub target: Option<String>,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
}

impl Renaming {
    pub fn new(save: HistoryRename) -> Self {
        Self {
            save,
            target: None,
            pending: None,
        }
    }
}

const PENCIL: Icon = Icon {
    name: "rename-conversation",
    view: 24.,
    body: r#"<path d="m15 5 4 4M4 20l4.5-1L20 7.5a2.8 2.8 0 0 0-4-4L4.5 15.5 4 20Z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"/>"#,
};

pub(super) fn trigger(s: &State, id: &str, title: &str, k: &Kit) -> El {
    let (id, title) = (id.to_owned(), title.to_owned());
    IconButton::new(&PENCIL)
        .variant(IconButtonVariant::GhostMuted)
        .label(format!("{} {title}", s.history_labels.rename))
        .help(s.history_labels.rename)
        .disabled(s.navigation_locked() || s.renaming.as_ref().is_some_and(|r| r.pending.is_some()))
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            if s.navigation_locked() || !s.history.as_ref().is_some_and(|h| h.contains(&id)) {
                return;
            }
            if let Some(rename) = &mut s.renaming
                && rename.pending.is_none()
            {
                rename.target = Some(id.clone());
                s.title_edit = TextEdit::new(&title);
                s.title_edit.set_selection(0, title.len());
                tx.focus_when_shown("history-title", false);
            }
        })
        .build(k)
}

pub(super) fn editor(s: &State, k: &Kit) -> El {
    let busy = s.renaming.as_ref().is_some_and(|r| r.pending.is_some());
    let field = TextInput::new(&s.title_edit)
        .width(None)
        .label(s.history_labels.title)
        .on_edit(|s: &mut State| &mut s.title_edit)
        .on_submit(|s: &mut State, _| save(s))
        .build(k)
        .key("history-title")
        .grow(1.)
        .min_w(0.);
    row()
        .key("history-title-editor")
        .w_full()
        .min_w(0.)
        .center_y()
        .gap(4.)
        .child(field)
        .child(button(s.history_labels.save, save, k).disabled(s.title_edit.text.trim().is_empty()))
        .child(button(s.history_labels.cancel, cancel, k))
        .disabled(busy)
        .on_escape(|s: &mut State, _: &mut Tx| cancel(s))
}

fn save(s: &mut State) {
    if let Some(rename) = &mut s.renaming
        && let Some(id) = &rename.target
        && rename.pending.is_none()
        && !s.title_edit.text.trim().is_empty()
    {
        rename.pending = Some((rename.save)(id, s.title_edit.text.trim()));
    }
}

pub(crate) fn cancel(s: &mut State) {
    if let Some(rename) = &mut s.renaming
        && rename.pending.is_none()
    {
        rename.target = None;
        s.title_edit = TextEdit::default();
    }
}

pub(crate) fn poll(s: &mut State) -> bool {
    let Some(rename) = &mut s.renaming else {
        return false;
    };
    let Some(result) = &rename.pending else {
        return false;
    };
    let result = match result.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => Err("Could not save the conversation title.".into()),
    };
    rename.pending = None;
    match result {
        Ok(title) => {
            if let Some(history) = &mut s.history
                && let Some(id) = rename.target.take()
            {
                if let Some(entry) = history.entries.iter_mut().find(|e| e.value == id) {
                    entry.label = title;
                }
                // A catalogue read started before this save can still carry the previous title.
                history.pending = None;
                history.refresh();
            }
            s.title_edit = TextEdit::default();
        }
        Err(error) => s.session.report_error(error),
    }
    true
}

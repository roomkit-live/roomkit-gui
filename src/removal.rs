//! Permanent deletion is bound to a specific row and a one-shot host confirmation.
use crate::{
    state::State,
    view::{body, button, heading, invoke},
};
use roomkit_tui::protocol::{ConversationId, Event, RequestId};
use rune::{Color, El, col, icon, row};
use rune_kit::{IconButton, IconButtonVariant, Kit};
use std::sync::mpsc::{Receiver, TryRecvError};

/// Calling the confirmation authorizes deletion. Dropping it cancels the ticket.
pub type RemovalTicket = (Box<dyn FnOnce() + Send>, Receiver<Result<(), String>>);
/// Ask the host to prepare deletion of one conversation.
pub type HistoryRemoval = Box<dyn Fn(&str) -> RemovalTicket + Send>;

enum Phase {
    Confirm,
    Leaving(RequestId),
    DetachedOnReply,
    Deleting,
}

pub(crate) struct Removal {
    origin: ConversationId,
    target: String,
    label: String,
    confirm: Option<Box<dyn FnOnce() + Send>>,
    result: Receiver<Result<(), String>>,
    phase: Phase,
}

pub(crate) fn trigger(s: &State, origin: &ConversationId, id: &str, label: &str, k: &Kit) -> El {
    let untitled = s.labels.history.untitled;
    let label = match label.trim() {
        "" => untitled,
        value if value == id => untitled,
        value => value,
    };
    let (origin, target, name) = (origin.clone(), id.to_owned(), label.to_owned());
    let glyph = icon(&crate::navigation::TRASH, 16.).color(*crate::theme::MUTED);
    let glyph = if s.can_switch() {
        glyph.group_color(k.c.danger.fg)
    } else {
        glyph
    };
    IconButton::from_el(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .label(format!("{} {label}", s.history_labels.delete))
        .help(s.history_labels.delete)
        .disabled(!s.can_switch())
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            if !s.can_switch()
                || s.session
                    .snapshot()
                    .is_none_or(|snap| snap.conversation != origin)
                || !s.history.as_ref().is_some_and(|h| h.contains(&target))
            {
                return;
            }
            if let Some(prepare) = &s.prepare_removal {
                let (confirm, result) = prepare(&target);
                s.leave_dialog();

                s.removal = Some(Removal {
                    origin: origin.clone(),
                    target: target.clone(),
                    label: name.clone(),
                    confirm: Some(confirm),
                    result,
                    phase: Phase::Confirm,
                });
                tx.focus_when_shown("cancel-removal", false);
            }
        })
        .build(k)
        .hover_group_pointer()
        .hover(Color::TRANSPARENT)
        .press(Color::TRANSPARENT)
}

pub(crate) fn sheet_for(s: &State, k: &Kit) -> Option<El> {
    let removal = s.removal.as_ref()?;
    let mut card = crate::theme::panel().max_w(470.0).padding(20.0);
    if matches!(removal.phase, Phase::Confirm) {
        let target = removal.target.clone();
        let actions = row()
            .gap(8.0)
            .child(button(s.history_labels.cancel, cancel, k).key("cancel-removal"))
            .child(
                rune_kit::Button::new(s.history_labels.delete_permanently)
                    .variant(rune_kit::ButtonVariant::Danger)
                    .on_press(move |s: &mut State| confirm(s, &target))
                    .build(k),
            );
        card = card
            .child(heading(s.history_labels.confirm).key("heading"))
            .child(
                body((s.history_labels.warning)(&removal.label))
                    .key("warning")
                    .wrap_anywhere(),
            );
        if let Some(note) = s.removal_note {
            card = card.child(body(note).key("host-note"));
        }
        card = card
            .child(actions.key("actions"))
            .on_escape(|s: &mut State, _| cancel(s));
    } else {
        card = card
            .child(heading(s.history_labels.deleting).key("heading"))
            .child(body(&removal.label).key("target"));
    }
    Some(col().grow(1.0).w_full().padding(18.0).center().child(card))
}

fn cancel(s: &mut State) {
    if s.removal
        .as_ref()
        .is_some_and(|r| matches!(r.phase, Phase::Confirm))
    {
        s.removal = None;
    }
}

fn confirm(s: &mut State, target: &str) {
    let Some(mut r) = s.removal.take() else {
        return;
    };
    if !matches!(r.phase, Phase::Confirm)
        || r.target != target
        || s.modal()
        || s.closing
        || s.working()
        || !s
            .session
            .snapshot()
            .is_some_and(|snap| snap.conversation == r.origin)
    {
        s.removal = Some(r);
        return;
    }
    if r.origin.as_str() == target {
        // Keep the current conversation intact unless the host actually attaches a new one.
        let Some(id) = s.send(invoke("new", "fresh")) else {
            return;
        };
        r.phase = Phase::Leaving(id);
    } else {
        r.commit();
    }
    s.removal = Some(r);
}

impl Removal {
    pub(crate) fn detaching(&self, previous: &ConversationId) -> bool {
        self.origin == *previous && matches!(self.phase, Phase::DetachedOnReply)
    }

    fn commit(&mut self) {
        if let Some(confirm) = self.confirm.take() {
            confirm();
        }
        self.phase = Phase::Deleting;
    }
}

pub(crate) fn on_event(s: &mut State, event: &Event) {
    let Some(r) = &mut s.removal else {
        return;
    };
    if let Event::Reply { request, error } = event
        && matches!(r.phase, Phase::Leaving(id) if id == *request)
    {
        if error.is_some() {
            s.removal = None;
        } else {
            r.phase = Phase::DetachedOnReply;
        }
    }
}

// Checked after the shared session has accepted a snapshot and updated its observer.
pub(crate) fn poll(s: &mut State) -> bool {
    let Some(r) = &mut s.removal else {
        return false;
    };
    let moved = s
        .session
        .snapshot()
        .is_some_and(|snap| snap.conversation != r.origin);
    if moved && matches!(r.phase, Phase::DetachedOnReply) {
        r.commit();
    }
    if moved && matches!(r.phase, Phase::Confirm | Phase::Leaving(_)) {
        s.removal = None;
        return true;
    }
    let result = match r.result.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => {
            Err("The host could not finish deleting this conversation.".into())
        }
    };
    match result {
        Ok(()) => {
            if let Some(history) = &mut s.history {
                history.removed(&r.target);
            }
            s.drafts.remove(&ConversationId::from(r.target.as_str()));
        }
        Err(error) => s.session.report_error(error),
    }
    s.removal = None;
    true
}

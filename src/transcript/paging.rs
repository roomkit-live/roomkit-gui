//! A page of storage events need not contain a full page of visible blocks.
//! Load only at the head of the mounted transcript. Keep the anchor across
//! both an immediate prepend and an asynchronous storage read.
use super::{PAGE, blocks};
use crate::state::State;
use roomkit_tui::{
    TimelinePage,
    protocol::{ConversationId, Snapshot},
};
use rune::{El, IntersectionSpec, Tx};
use std::sync::mpsc::{Receiver, TryRecvError};

enum Anchor {
    Block(String),
    Tab { depth: usize, y: f32 },
}

pub(crate) struct Read {
    room: ConversationId,
    before: u64,
    anchor: Anchor,
    result: Receiver<Result<TimelinePage, String>>,
}

fn request(s: &mut State, anchor: Anchor) {
    if s.timeline_read.is_none()
        && let Some(snap) = s.session.snapshot()
        && let Some(before) = snap.history_before
        && let Some(reader) = s.timeline_reader()
    {
        s.timeline_read = Some(Read {
            room: snap.conversation.clone(),
            before,
            anchor,
            result: reader.earlier(snap.conversation.as_str(), before),
        });
    }
}

// Keep a tab's distance from the tail, even if its previous snapshot
// already included several storage pages. Inactive tabs retain no messages.
pub(crate) fn position(s: &State) -> Option<(usize, f32)> {
    if let Some(Read {
        anchor: Anchor::Tab { depth, y },
        ..
    }) = &s.timeline_read
    {
        return Some((*depth, *y));
    }
    let first = s.timeline_start?;
    let count = blocks(s, s.session.snapshot()?).len();
    Some((count.saturating_sub(first), s.timeline_offset.get()))
}

pub(crate) fn restore(s: &mut State, position: Option<(usize, f32)>) {
    s.timeline_offset = std::rc::Rc::new(std::cell::Cell::new(position.map_or(0., |(_, y)| y)));
    s.timeline_start = None;
    if let Some((depth, y)) = position
        && let Some(snap) = s.session.snapshot()
    {
        let count = blocks(s, snap).len();
        s.timeline_start = Some(count.saturating_sub(depth));
        if count < depth {
            request(s, Anchor::Tab { depth, y });
        }
    }
}

pub(super) fn watch(entry: El, snap: &Snapshot, timeline: &str, first: usize) -> El {
    if first == 0 && snap.history_before.is_none() {
        return entry;
    }
    let Some(key) = entry.key_ref().map(str::to_owned) else {
        return entry;
    };
    let room = snap.conversation.clone();
    let near_top = IntersectionSpec::new()
        .root(timeline)
        .root_margin([120., 0., 0., 0.]);
    entry.on_intersection(near_top, move |s: &mut State, hit, tx| {
        if hit.is_intersecting
            && s.session
                .snapshot()
                .is_some_and(|snap| snap.conversation == room)
        {
            if first == 0 {
                request(s, Anchor::Block(key.clone()));
            } else if s.timeline_start.is_none_or(|start| start >= first) {
                s.timeline_start = Some(first.saturating_sub(PAGE));
                tx.keep_on_screen(&key);
                return;
            }
        }
        tx.live_only();
    })
}

pub(crate) fn poll(s: &mut State, tx: &mut Tx) -> bool {
    let Some(read) = s.timeline_read.take() else {
        return false;
    };
    let Some(snap) = s.session.snapshot() else {
        return false;
    };
    if snap.conversation != read.room || snap.history_before != Some(read.before) {
        return false;
    }
    let page = match read.result.try_recv() {
        Ok(Ok(page)) => page,
        Err(TryRecvError::Empty) => {
            s.timeline_read = Some(read);
            return false;
        }
        error => {
            s.session.report_error(match error {
                Ok(Err(message)) => message,
                _ => "Could not load older messages.".to_owned(),
            });
            return true;
        }
    };
    let old = blocks(s, snap).len();
    if !s.session.prepend_history(&read.room, read.before, page) {
        return false;
    }
    let count = s.session.snapshot().map_or(0, |snap| blocks(s, snap).len());
    let key = match read.anchor {
        Anchor::Tab { depth, y } => {
            s.timeline_start = Some(count.saturating_sub(depth));
            if count < depth {
                request(s, Anchor::Tab { depth, y });
            }
            if s.timeline_read.is_none() {
                tx.scroll_to_instant(format!("timeline-{}", read.room.as_str()), 0., y);
            }
            return true;
        }
        Anchor::Block(key) => key,
    };
    let added = count.saturating_sub(old);
    if let Some(start) = &mut s.timeline_start {
        *start += added.saturating_sub(PAGE);
        tx.keep_on_screen(&key);
    }
    // A whole page of hidden events or more calls in the same group
    // leaves the observed element in place. No new crossing will fire.
    if added == 0 {
        request(s, Anchor::Block(key));
    }
    true
}

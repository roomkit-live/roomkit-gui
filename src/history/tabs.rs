//! The host owns the attachment. A click requests a switch and the next
//! snapshot selects the tab. No transcript or pending decision is cached here.
use crate::{navigation, state::State, theme::*, view::invoke};
use roomkit_tui::protocol::{Choice, ConversationId, Snapshot};
use rune::{El, Tx, row};
use rune_kit::{
    ControlSize, IconButton, IconButtonVariant, Kit, glyphs,
    shell::{TabDragState, TabItem, TabOrientation, TabOverflow, TabStrip},
};

struct OpenTab {
    room: ConversationId,
    position: Option<(usize, Option<f32>)>,
}

#[derive(Default)]
pub(crate) struct Tabs {
    open: Vec<OpenTab>,
    drag: TabDragState,
    // Remove the active tab only when the host attaches its chosen neighbour.
    closing: Option<(ConversationId, ConversationId)>,
}

impl Tabs {
    pub(super) fn visit(&mut self, room: &ConversationId) {
        if !self.open.iter().any(|t| t.room == *room) {
            self.open.push(OpenTab {
                room: room.clone(),
                position: None,
            });
        }
    }

    pub(super) fn retain(&mut self, entries: &[Choice]) {
        self.open
            .retain(|t| entries.iter().any(|entry| entry.value == t.room.as_str()));
    }

    pub(super) fn remove(&mut self, id: &str) {
        self.open.retain(|t| t.room.as_str() != id);
    }

    pub(crate) fn confirm(&mut self, room: &ConversationId) {
        if let Some((closing, target)) = self.closing.take()
            && *room == target
        {
            self.remove(closing.as_str());
        }
    }

    pub(crate) fn cancel_close(&mut self) {
        self.closing = None;
    }

    pub(crate) fn remember(&mut self, room: &ConversationId, visible: usize, offset: Option<f32>) {
        if let Some(tab) = self.open.iter_mut().find(|t| t.room == *room) {
            tab.position = Some((visible, offset));
        }
    }

    pub(crate) fn position(&self, room: &ConversationId) -> Option<(usize, Option<f32>)> {
        self.open.iter().find(|t| t.room == *room)?.position
    }
}

const STRIP: &str = "conversation-tabs";

pub(crate) fn reveal(tx: &mut Tx, room: &ConversationId) {
    tx.scroll_into_view_in(STRIP, format!("t-chat-{}", room.as_str()));
}

fn activate(s: &mut State, current: &ConversationId, key: &str, close: bool) {
    let Some(id) = key.strip_prefix("chat-") else {
        return;
    };
    if !s.can_switch()
        || s.modal()
        || s.page != crate::state::Page::Conversation
        || !s
            .session
            .snapshot()
            .is_some_and(|snap| snap.conversation == *current && super::offered(s, snap))
    {
        return;
    }
    let Some(history) = &mut s.history else {
        return;
    };
    let Some(tabs) = &mut history.tabs else {
        return;
    };
    let Some(index) = tabs.open.iter().position(|t| t.room.as_str() == id) else {
        return;
    };
    if close && id != current.as_str() {
        tabs.remove(id);
        return;
    }
    let target = if close {
        let Some(next) = tabs
            .open
            .get(index + 1)
            .or_else(|| index.checked_sub(1).and_then(|i| tabs.open.get(i)))
        else {
            return;
        };
        next.room.clone()
    } else {
        tabs.open[index].room.clone()
    };
    if target == *current || !history.contains(target.as_str()) {
        return;
    }
    s.switch(invoke("resume", target.as_str()));
    if close
        && let Some(history) = &mut s.history
        && history.switching.is_some()
        && let Some(tabs) = &mut history.tabs
    {
        tabs.closing = Some((current.clone(), target));
    }
}

pub(crate) fn strip(s: &State, snap: &Snapshot, width: f32, k: &Kit) -> Option<El> {
    let history = s.history.as_ref()?;
    let tabs = history.tabs.as_ref()?;
    if !super::offered(s, snap) || tabs.open.is_empty() {
        return None;
    }
    let can_switch = s.can_switch();
    let items = tabs.open.iter().map(|t| {
        let id = t.room.as_str();
        let title = history
            .entries
            .iter()
            .find(|e| e.value == id)
            .map(|e| e.label.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        TabItem::new(format!("chat-{id}"), title)
            .icon(&navigation::CHAT)
            .help(format!("{title}\n{id}"))
            .closable(can_switch && tabs.open.len() > 1)
    });
    let selected = snap.conversation.clone();
    let closed = selected.clone();
    let mut strip = TabStrip::new(STRIP, TabOrientation::Horizontal);
    if snap.commands.iter().any(|cmd| cmd.name == "new") {
        let active = selected.clone();
        strip = strip.trailing_action(
            IconButton::new(&glyphs::PLUS)
                .control_size(ControlSize::Large)
                .variant(IconButtonVariant::GhostMuted)
                .label("New conversation tab")
                .help("New conversation")
                .on_press(move |s: &mut State| navigation::open_host_page(s, &active, "new"))
                .build(k)
                .disabled(!can_switch)
                .key("new-conversation-tab"),
        );
    }
    let strip = strip
        .label("Open conversations")
        .tabs(items)
        .active(Some(&format!("chat-{}", snap.conversation.as_str())))
        .viewport_width(Some((width - 16.).max(0.)))
        .overflow(TabOverflow::ShrinkThenScroll {
            min_width: 112.,
            max_width: 244.,
            pinned_width: 36.,
            fade_width: 12.,
        })
        .intrinsic_widths(true)
        .fill(*RAIL)
        .select_on_drag_start(false)
        .drag_state(&tabs.drag, |s: &mut State| {
            &mut s
                .history
                .as_mut()
                .and_then(|h| h.tabs.as_mut())
                .expect("Conversation tabs are enabled for the lifetime of this window")
                .drag
        })
        .on_reorder(|s, change, _| {
            let Some(tabs) = s.history.as_mut().and_then(|h| h.tabs.as_mut()) else {
                return;
            };
            if change.to < tabs.open.len()
                && tabs
                    .open
                    .get(change.from)
                    .is_some_and(|t| Some(t.room.as_str()) == change.id.strip_prefix("chat-"))
            {
                let tab = tabs.open.remove(change.from);
                tabs.open.insert(change.to, tab);
            }
        })
        .on_select(move |s, key, _| activate(s, &selected, key, false))
        .on_close(move |s, key, _| activate(s, &closed, key, true))
        .build(k)
        .disabled(!can_switch)
        .chain_on_layout_tx(|s: &mut State, _, tx| {
            if let Some(snap) = s.session.snapshot() {
                reveal(tx, &snap.conversation);
            }
            tx.live_only();
        });
    let bar = row()
        .key("conversation-bar")
        .w_full()
        .min_w(0.)
        .px(8.)
        .py(7.)
        .center_y()
        .fill(*RAIL)
        .border_sides([0., 0., 1., 0.], *LINE)
        .child(strip);
    Some(bar)
}

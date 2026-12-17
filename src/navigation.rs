//! The navigation rail keeps the same actions and accessible names at both widths.
mod layout;
mod settings;
use crate::{
    state::{Page, State},
    theme::*,
    view::invoke,
};
pub(crate) use layout::Rail;
use roomkit_tui::protocol::{ConversationId, Snapshot};
use rune::{El, Icon, TextEdit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Kit, SegmentedControl};

const fn glyph(name: &'static str, body: &'static str) -> Icon {
    Icon {
        name,
        view: 24.0,
        body,
    }
}
pub(crate) static CHAT: Icon = glyph(
    "roomkit-chat",
    r#"<path d="M4 4.5h16v12H9l-5 4zM8 9h8M8 12h5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/>"#,
);
pub(crate) static HISTORY: Icon = glyph(
    "roomkit-history",
    r#"<path d="M4 10a8 8 0 1 1 1 7M3 5v5h5M12 7v5l3 2" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
);
pub(crate) static COMMAND: Icon = glyph(
    "roomkit-commands",
    r#"<path d="M4 5h16v14H4zM7 9l3 3-3 3m5 0h4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
);
pub(crate) static AGENT: Icon = glyph(
    "roomkit-agents",
    r#"<g fill="none" stroke="currentColor" stroke-width="1.6"><rect x="4" y="7" width="16" height="13" rx="4"/><path d="M12 3v4m-4 5h1m6 0h1m-7 4h6" stroke-linecap="round"/></g>"#,
);
pub(crate) static CONNECT: Icon = glyph(
    "roomkit-connect",
    r#"<path d="M9 3v5m6-5v5M6 8h12v2a6 6 0 0 1-12 0zm6 8v5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
);
pub(crate) static MODELS: Icon = glyph(
    "roomkit-model-library",
    r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><rect x="3" y="4" width="4" height="16" rx="1"/><rect x="8" y="4" width="4" height="16" rx="1"/><path d="m14 5 4-1 4 15-4 1z"/></g>"#,
);
pub(crate) static SERVERS: Icon = glyph(
    "roomkit-servers",
    r#"<g fill="none" stroke="currentColor" stroke-width="1.6"><rect x="3" y="3" width="18" height="7" rx="2"/><rect x="3" y="14" width="18" height="7" rx="2"/><path d="M6 6.5h2m-2 11h2"/></g>"#,
);
pub(crate) static EXECUTORS: Icon = glyph(
    "roomkit-executors",
    r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><rect x="8" y="2" width="8" height="6" rx="1.5"/><path d="M12 8v4M6 16v-4h12v4"/><rect x="2" y="16" width="8" height="6" rx="1.5"/><rect x="14" y="16" width="8" height="6" rx="1.5"/></g>"#,
);
pub(crate) static SKILLS: Icon = glyph(
    "roomkit-skills",
    r#"<path d="M12 6c-3-2-7-2-10-1v14c3-1 7-1 10 1 3-2 7-2 10-1V5c-3-1-7-1-10 1zm0 0v14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/>"#,
);
pub(crate) static DIAGNOSTICS: Icon = glyph(
    "roomkit-diagnostics",
    r#"<path d="M2 12h5l3-8 4 16 3-8h5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
);
pub(crate) static TRASH: Icon = glyph(
    "roomkit-trash",
    r#"<g fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7"/></g>"#,
);
pub(crate) static EDIT: Icon = glyph(
    "roomkit-edit",
    r#"<g fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="m14 5 5 5M4 20l5-1L21 7a2 2 0 0 0-4-4L5 15z"/></g>"#,
);
pub(crate) static MORE: Icon = glyph(
    "roomkit-more",
    r#"<g fill="currentColor"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></g>"#,
);
pub(crate) static TOOLS: Icon = glyph(
    "roomkit-tools",
    r#"<path d="M14 6a5 5 0 0 0-6 6l-5 5a2 2 0 0 0 3 3l6-6a5 5 0 0 0 6-6l-3 3-3-3z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"/>"#,
);
pub(crate) static DETAILS: Icon = glyph(
    "roomkit-details",
    r#"<path d="M3 5h18v14H3zm11 0v14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/>"#,
);

fn navigation_label() -> TextStyle {
    FontRole::Label.or(TextStyle::new(14.0, 550.0))
}

fn item(
    label: &str,
    glyph: &'static Icon,
    compact: bool,
    active: bool,
    k: &Kit,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let ink = if active { *LIGHT } else { *MUTED };
    let mut line = row()
        .w_full()
        .h(40.0)
        .center_y()
        .gap(10.0)
        .radius(8.0)
        .child(
            icon(glyph, if compact { 24.0 } else { 19.0 })
                .color(ink)
                .a11y_hidden(),
        );
    if active {
        line = line.fill(*ACTIVE);
    }
    line = if compact {
        line.center()
    } else {
        line.px(12.0).child(
            text(label)
                .font(navigation_label())
                .color(if active { *INK } else { *MUTED })
                .a11y_hidden(),
        )
    };
    k.interactive(line)
        .key(label)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            // Leaving settings restores the workspace header. AT-SPI can
            // otherwise keep the opening frame’s bounds for the new page.
            if s.modal() {
                tx.instant();
            }
            action(s, tx);
        })
}

pub fn toggle_commands(s: &mut State, tx: &mut Tx) {
    if !s.presentation.navigation.commands || s.navigation_locked() {
        return;
    }
    s.leave_dialog();
    s.page = if s.page == Page::Commands {
        Page::Conversation
    } else {
        Page::Commands
    };
    s.command_filter = TextEdit::default();
    tx.focus_when_shown(
        if s.page == Page::Commands {
            "command-filter"
        } else {
            "composer"
        },
        false,
    );
}

pub(crate) fn toggle_history(s: &mut State, tx: &mut Tx) {
    if s.navigation_locked()
        || !s
            .session
            .snapshot()
            .is_some_and(|snap| crate::history::offered(s, snap))
    {
        return;
    }
    s.leave_dialog();
    s.page = if s.page == Page::History {
        Page::Conversation
    } else {
        if let Some(history) = &mut s.history {
            history.refresh();
        }
        Page::History
    };
    tx.focus_when_shown(
        if s.page == Page::History {
            "history-search"
        } else {
            "composer"
        },
        false,
    );
}

pub(crate) fn rail_width(compact: bool, titlebar_inset: f32) -> f32 {
    let width: f32 = if compact { 60.0 } else { 238.0 };
    // AppKit draws the window controls over the content, up to this measured edge.
    width.max(titlebar_inset + 8.0)
}

pub(crate) fn open_host_page(s: &mut State, room: &ConversationId, name: &str) {
    if s.navigation_locked()
        || !s.session.snapshot().is_some_and(|snap| {
            &snap.conversation == room && snap.commands.iter().any(|cmd| cmd.name == name)
        })
    {
        return;
    }
    if name == "new" {
        s.switch(invoke(name, ""));
    } else if s
        .send(invoke(name, if name == "voice" { "settings" } else { "" }))
        .is_some()
    {
        // The host replaces the previous catalogue when the next view is ready.
        s.page = Page::Conversation;
    }
}

fn host_active(s: &State, name: &str) -> bool {
    !s.dialogs.hidden
        && (s.session.picker().is_some_and(|p| p.command() == name)
            || s.session.form().is_some_and(|f| f.spec().command == name)
            || s.session.panel().is_some_and(|p| p.spec().command == name))
}

pub(crate) fn show_conversation(s: &mut State, tx: &mut Tx) {
    if !s.navigation_locked() {
        s.leave_dialog();
        s.page = Page::Conversation;
        s.details = Some(false);
        if let Some(files) = &mut s.files {
            files.show_conversation();
        }
        tx.focus_when_shown("composer", false);
    }
}

fn toggle_details(s: &mut State, showing: bool) {
    if s.navigation_locked() {
        return;
    }
    let visible = !s.modal() && s.page == Page::Conversation && showing;
    s.leave_dialog();
    s.page = Page::Conversation;
    s.details = Some(!visible);
}

fn brand_row(brand: &Brand, compact: bool) -> El {
    let header = row().key("brand").w_full().h(40.);
    if compact {
        header.center().child(brand.image(true, 32.))
    } else {
        header.center_y().px(12.).child(brand.image(false, 124.))
    }
}

/// Both left sidebar views put the selector above the scrolling content.
pub(crate) fn sidebar_switch(
    s: &State,
    tree: bool,
    compact: bool,
    inset: f32,
    above_files: Option<El>,
) -> El {
    let top = if inset > 0. { 38. } else { 12. };
    let mut header = col().key("sidebar-switch").w_full().pt(top);
    if let Some(brand) = &s.brand {
        header = header.child(brand_row(brand, compact));
    }
    if compact {
        if let Some(action) = above_files {
            header = header.child(action);
        }
        return header.gap(5.).child(
            item(
                "Files",
                &rune_kit::glyphs::FOLDER_OPEN,
                true,
                false,
                &s.kit,
                |s, tx| crate::files::toggle(s, tx, true),
            )
            .disabled(s.navigation_locked()),
        );
    }
    let choice = SegmentedControl::new(&["Menu", "Files"], Some(usize::from(tree)))
        .label("Sidebar")
        .icon(0, &rune_kit::shell::SIDEBAR)
        .icon(1, &rune_kit::glyphs::FOLDER_OPEN)
        .width(None)
        .on_pick(move |s: &mut State, index, tx| {
            let show = index == 1;
            if tree != show {
                crate::files::toggle(s, tx, show);
            }
        })
        .build(&s.kit)
        .disabled(s.navigation_locked());
    header
        .pb(6.)
        .gap(10.)
        .child(choice.key("sidebar-choice").w_full())
}

pub fn rail(
    s: &State,
    snap: &Snapshot,
    width: f32,
    show_details: bool,
    titlebar_inset: f32,
    layer: &mut Vec<El>,
) -> El {
    let k = &s.kit;
    let compact = s.rail.compact(width, s.files.is_some());
    let locked = s.navigation_locked();
    let history = crate::history::offered(s, snap);
    let hover = s.rail.overlay();
    // Move the brand within its header when the native titlebar overlays the rail.
    let logo_offset = if titlebar_inset > 0.0 && s.brand.is_some() {
        16.0
    } else {
        0.0
    };
    let width_of_rail = rail_width(compact, titlebar_inset);
    let outer = col()
        .key("navigation-rail")
        .w(width_of_rail)
        .min_w(width_of_rail)
        .h_full()
        .px(if compact { 8.0 } else { 12.0 })
        .pt(if s.files.is_some() {
            0.
        } else {
            22.0 + logo_offset
        })
        .pb(8.0)
        .gap(5.0)
        .fill(*RAIL)
        .border_sides([0.0, 1.0, 0.0, 0.0], *LINE);
    let mut bar = col()
        .w_full()
        .min_h(0.)
        .grow(1.)
        .gap(5.)
        .key("navigation-scroll")
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        });
    if s.files.is_none() {
        if let Some(brand) = &s.brand {
            bar = bar.child(brand_row(brand, compact));
        }
        bar = bar.child(el().key("brand-space").h(20.0 - logo_offset));
    }
    if !compact && !hover {
        bar = bar.child(
            caption("Workspace")
                .key("workspace-heading")
                .px(12.0)
                .py(4.0),
        );
    }
    let host_item = |name: &'static str, label, glyph| {
        let room = snap.conversation.clone();
        item(
            label,
            glyph,
            compact,
            host_active(s, name),
            k,
            move |s, _| {
                open_host_page(s, &room, name);
            },
        )
        .disabled(locked)
    };
    let offered = |name: &str| snap.commands.iter().any(|cmd| cmd.name == name);
    let mut above_files = None;
    if history && offered("new") {
        let new =
            host_item("new", "New conversation", &rune_kit::glyphs::PLUS).disabled(!s.can_switch());
        if compact && s.files.is_some() {
            above_files = Some(new);
        } else {
            bar = bar.child(new);
        }
    } else {
        bar = bar.child(
            item(
                "Conversation",
                &CHAT,
                compact,
                s.page == Page::Conversation
                    && !s.modal()
                    && !s.closing
                    && !(width < 1000. && show_details),
                k,
                show_conversation,
            )
            .disabled(locked),
        );
    }
    if history && (compact || hover) {
        bar = bar.child(
            item(
                "Conversations",
                &HISTORY,
                compact,
                s.page == Page::History,
                k,
                toggle_history,
            )
            .disabled(locked),
        );
    } else if !history && offered("resume") {
        bar = bar.child(host_item("resume", "Session history", &HISTORY));
    }
    if s.presentation.navigation.commands {
        bar = bar.child(
            item(
                "Commands",
                &COMMAND,
                compact,
                s.page == Page::Commands,
                k,
                toggle_commands,
            )
            .disabled(locked),
        );
    }
    // A replacement snapshot can precede its details update by one frame.
    if s.presentation.navigation.details && (s.session.sidebar().is_some() || history) {
        bar = bar.child(
            item(
                "Details",
                &DETAILS,
                compact,
                show_details && s.page == Page::Conversation && !s.modal() && !s.closing,
                k,
                move |s, _| toggle_details(s, show_details),
            )
            .disabled(locked || s.session.sidebar().is_none()),
        );
    }
    let inline_history = history && !compact && !(hover && s.page == Page::History);
    if inline_history {
        bar = bar
            .child(el().key("history-divider").w_full().h(1.0).fill(*LINE))
            .child(crate::history::list(s, snap, false, k).key("sidebar-history"));
    }
    let outer = if hover {
        // Cover workspace controls under the drawer's padding, keeping its own controls above it.
        outer.child(
            el().key("rail-background")
                .role("none")
                .focusable(false)
                .pin(Some(0.), Some(0.), Some(0.), Some(0.))
                .preserve_focus_on_press(true)
                .on_press(rune::TxHandler::any(|tx| tx.live_only()))
                .a11y_hidden(),
        )
    } else {
        outer
    };
    let mut rail = outer;
    if s.files.is_some() {
        rail = rail.child(sidebar_switch(
            s,
            false,
            compact,
            titlebar_inset,
            above_files,
        ));
    }
    rail = rail.child(bar);
    if s.presentation.navigation.settings {
        rail = rail
            .child(el().key("settings-divider").w_full().h(1.).fill(*LINE))
            .child(settings::menu(s, snap, compact, k, layer));
    }
    if hover {
        rail = rail
            .on_hover_change(|s: &mut State, inside, _| s.rail.hovered = inside)
            .on_focus_within_change(|s: &mut State, inside, tx| {
                s.rail.keyboard_focus = inside && tx.focus_visible();
            });
    }
    rail
}

//! Distinct presentations for a catalogue of saved profiles and its actions.
use crate::{
    cards::{activate, visible},
    navigation::{AGENT, CONNECT},
    state::State,
    theme::*,
    view::heading,
};
use roomkit_tui::{ChoicePicker, protocol::Choice};
use rune::{El, Icon, ScrollSpec, col, row};
mod row;
use row::choice_row;
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, TextInput, glyphs};

/// The host's intent for an individual menu choice. This only affects presentation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChoiceRole {
    /// A regular menu entry.
    Plain,
    /// An existing configuration.
    Configured {
        /// Whether the configuration is currently in use.
        active: bool,
    },
    /// Open the creation workflow for the catalogue.
    Create,
    /// Choose a configuration for use.
    Select,
    /// An available option in a selection workflow.
    Option,
    /// Open a removal workflow or confirm an offered removal.
    Destructive,
}

/// Classify a command's opaque choice value for the currently selected agent.
pub type ChoiceStyler = fn(command: &str, value: &str, selected_agent: &str) -> ChoiceRole;

struct Entry<'a> {
    choice: &'a Choice,
    role: ChoiceRole,
}

pub(crate) fn profile_menu(
    s: &State,
    picker: &ChoicePicker,
    columns: usize,
    k: &Kit,
) -> Option<El> {
    let classify = s.choice_roles?;
    let agent = s.session.snapshot()?.selected_agent.as_str();
    let choices: Vec<_> = picker
        .entries()
        .into_iter()
        .map(|choice| Entry {
            role: classify(picker.command(), &choice.value, agent),
            choice,
        })
        .collect();
    if choices.iter().all(|entry| entry.role == ChoiceRole::Plain) {
        return None;
    }
    let create = choices
        .iter()
        .find(|entry| entry.role == ChoiceRole::Create);
    let glyph = if picker.command() == "agents" {
        &AGENT
    } else {
        &CONNECT
    };
    let generation = s.dialogs.generation;
    let browsing = create.is_some() || choices.iter().all(|entry| entry.role == ChoiceRole::Option);
    let page = picker.command() == "agents";
    let mut top = menu_header(picker.title(), browsing, glyph, generation, k);
    if browsing || !page {
        top = top.child(toolbar(s, picker.command(), create.map(|e| e.choice), k));
    }
    let scroll = menu_list(
        s,
        picker,
        &choices,
        create.is_some(),
        if browsing { columns } else { 1 },
        glyph,
        k,
    )
    .key(format!("profile-menu-{generation}"))
    .shrink()
    .min_h(0.0)
    .scroll(ScrollSpec {
        stick_bottom: false,
    });
    let card = col().w_full().min_h(0.0).shrink();
    let card = if page {
        card
    } else {
        card.radius(14.0).border(1.0, *LINE).fill(*RAIL)
    };
    let card = card.child(top);
    let card = if browsing || page {
        card.grow(1.0).child(k.scroll_bar(scroll.grow(1.0)))
    } else {
        card.max_w(680.0).child(scroll)
    };
    Some(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(if page { 0.0 } else { 16.0 })
            .items_center()
            .child(card)
            .on_escape(move |s: &mut State, _| {
                if visible(s, generation) {
                    s.dialogs.dismiss();
                }
            }),
    )
}

fn toolbar(s: &State, command: &str, create: Option<&Choice>, k: &Kit) -> El {
    let filter = TextInput::new(&s.dialogs.filter)
        .width(None)
        .label("Filter choices")
        .placeholder(if create.is_some() && command == "agents" {
            "Search agents…"
        } else if create.is_some() {
            "Search profiles and actions…"
        } else {
            "Search choices…"
        })
        .on_edit(|s: &mut State| &mut s.dialogs.filter)
        .build(k)
        .key("choice-filter");
    let mut toolbar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(filter.grow(1.0).min_w(0.0));
    if let Some(c) = create {
        toolbar = toolbar.child(
            Button::new(c.label.trim_start_matches("+ "))
                .variant(ButtonVariant::Ghost)
                .icon(&glyphs::PLUS)
                .help(&c.description)
                .on_press(activate(command, &c.value, s.dialogs.generation))
                .build(k),
        );
    }
    toolbar
}

fn menu_header(
    title: &str,
    scoped_title: bool,
    glyph: &'static Icon,
    generation: u64,
    k: &Kit,
) -> El {
    let (title, scope) = if scoped_title {
        title.split_once(" · ").unwrap_or((title, ""))
    } else {
        (title, "")
    };
    let mut copy = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(heading(title).wrap_anywhere());
    if !scope.is_empty() {
        copy = copy.child(caption(scope));
    }
    let close = IconButton::new(k.glyph.close)
        .label("Close")
        .help("Close")
        .variant(IconButtonVariant::GhostMuted)
        .on_press(move |s: &mut State| {
            if visible(s, generation) {
                s.dialogs.dismiss();
            }
        })
        .build(k);
    col()
        .w_full()
        .padding(16.0)
        .gap(9.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], *LINE)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(tile(glyph))
                .child(copy)
                .child(close),
        )
}

fn menu_list(
    s: &State,
    picker: &ChoicePicker,
    entries: &[Entry<'_>],
    catalogue: bool,
    columns: usize,
    glyph: &'static Icon,
    k: &Kit,
) -> El {
    let query = s.dialogs.filter.text.trim().to_lowercase();
    let matches: Vec<_> = entries
        .iter()
        .filter(|e| {
            e.role != ChoiceRole::Create
                && (e.choice.label.to_lowercase().contains(&query)
                    || e.choice.description.to_lowercase().contains(&query))
        })
        .collect();
    let mut list = col().w_full().padding(16.0).gap(6.0);
    if matches.is_empty() && (!catalogue || !query.is_empty()) {
        return list.child(caption("No matching choices."));
    }
    let row_for = |e: &Entry<'_>| {
        choice_row(
            e,
            catalogue,
            glyph,
            picker.command(),
            s.dialogs.generation,
            k,
        )
    };
    if !catalogue {
        let mut rows = if columns > 1 {
            choice_grid(columns)
        } else {
            col().w_full().gap(6.0)
        };
        for entry in matches {
            rows = rows.child(row_for(entry));
        }
        return list.child(rows);
    }
    let saved = if picker.command() == "agents" {
        "Configured agents"
    } else {
        "Configured providers"
    };
    for (configured, label) in [(true, saved), (false, "Connection options")] {
        let mut rows = matches
            .iter()
            .filter(|e| matches!(e.role, ChoiceRole::Configured { .. }) == configured)
            .peekable();
        if rows.peek().is_none() {
            if configured && query.is_empty() {
                list = list
                    .child(section_label(label))
                    .child(caption("No profiles configured."));
            }
            continue;
        }
        let mut grid = choice_grid(columns);
        for entry in rows {
            grid = grid.child(row_for(entry));
        }
        list = list.child(section_label(label).py(3.0)).child(grid);
    }
    list
}

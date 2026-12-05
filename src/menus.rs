//! Distinct presentations for a catalogue of saved profiles and its actions.
use crate::{
    cards::{activate, visible},
    settings,
    state::State,
    theme::*,
};
use roomkit_tui::{ChoicePicker, protocol::Choice};
use rune::{El, Icon, col, row};
mod directory;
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
    /// Edit a saved profile.
    Edit,
    /// Browse the models of a connection.
    Models,
    /// Open a removal workflow or confirm an offered removal.
    Destructive,
}

/// Classify a command's opaque choice value for the currently selected agent.
pub type ChoiceStyler = fn(command: &str, value: &str, selected_agent: &str) -> ChoiceRole;

/// Map an offered configured entry to its host-defined edit argument, when available.
pub type ProfileEditor = fn(command: &str, offered_value: &str) -> Option<String>;

/// Shortcut shown beside a configured profile. Values are routed to the host unchanged.
#[derive(Clone, Debug)]
pub enum ProfileAction {
    /// Activate this agent for the conversation.
    Activate(String),
    /// Inspect the models a provider serves.
    Models(String),
    /// Open the host’s existing removal confirmation.
    Remove(String),
}

/// Return the shortcuts a host supports for this catalogue entry.
pub type ProfileActions = fn(command: &str, offered_value: &str) -> Vec<ProfileAction>;

struct Entry<'a> {
    choice: &'a Choice,
    role: ChoiceRole,
    edit: Option<String>,
    actions: Option<Vec<ProfileAction>>,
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
            actions: s
                .profile_actions
                .map(|actions| actions(picker.command(), &choice.value)),
            edit: s
                .profile_editor
                .and_then(|edit| edit(picker.command(), &choice.value)),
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
    let glyph = settings::glyph(picker.command()).unwrap_or(&crate::navigation::CONNECT);
    let generation = s.dialogs.generation;
    let browsing = create.is_some() || choices.iter().all(|entry| entry.role == ChoiceRole::Option);
    let body = menu_list(
        s,
        picker,
        &choices,
        create.is_some(),
        if browsing { columns } else { 1 },
        glyph,
        k,
    );
    let close = IconButton::new(k.glyph.close)
        .variant(IconButtonVariant::GhostMuted)
        .label("Close")
        .help("Close")
        .on_press(crate::cards::close_action(
            picker.command(),
            None,
            generation,
        ))
        .build(k);
    let tools = browsing.then(|| toolbar(s, picker.command(), create.map(|e| e.choice), k));
    Some(
        settings::page(
            picker.title(),
            glyph,
            close,
            tools,
            body,
            format!("profile-menu-{generation}"),
            k,
        )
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
        .leading_icon(k.glyph.search)
        .clear_button()
        .label("Filter choices")
        .placeholder(if create.is_some() && command == "agents" {
            "Search agents…"
        } else if create.is_some() && command == "providers" {
            "Search providers…"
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
                .variant(ButtonVariant::Outline)
                .icon(&glyphs::PLUS)
                .help(&c.description)
                .on_press(activate(command, &c.value, s.dialogs.generation))
                .build(k),
        );
    }
    toolbar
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
                    || e.choice.description.to_lowercase().contains(&query)
                    || e.choice.provider_profile.as_ref().is_some_and(|p| {
                        [&p.kind, &p.endpoint, &p.authentication]
                            .iter()
                            .any(|v| v.to_lowercase().contains(&query))
                    })
                    || e.choice.agent_profile.as_ref().is_some_and(|p| {
                        [&p.group, &p.model, &p.connection, &p.purpose]
                            .iter()
                            .any(|v| v.to_lowercase().contains(&query))
                    }))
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
        let directory = match picker.command() {
            "agents" => Some(directory::Directory::Agents),
            "providers" => Some(directory::Directory::Providers),
            _ => None,
        };
        if configured && let Some(directory) = directory {
            list = list.child(
                directory
                    .catalogue(rows.copied(), columns > 1, s.dialogs.generation, k)
                    .key("saved-profiles"),
            );
            continue;
        }
        if !configured && picker.command() == "providers" {
            let mut options = row()
                .key("provider-options")
                .w_full()
                .min_w(0.)
                .flex_wrap()
                .gap(8.);
            for entry in rows {
                let c = entry.choice;
                options = options.child(
                    Button::new(c.label.trim_start_matches("+ "))
                        .variant(ButtonVariant::Outline)
                        .help(&c.description)
                        .on_press(activate(picker.command(), &c.value, s.dialogs.generation))
                        .build(k)
                        .description(&c.description)
                        .key(format!("provider-option-{}", c.value)),
                );
            }
            list = list
                .child(
                    section_label(label)
                        .key("provider-options-heading")
                        .pt(10.)
                        .pb(3.),
                )
                .child(options);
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

//! Distinct presentations for a catalogue of saved profiles and its actions.
use crate::{
    cards::{activate, visible},
    settings,
    state::State,
    theme::*,
};
use roomkit_tui::{ChoicePicker, protocol::Choice};
use rune::{Color, El, Icon, Image, SurfaceFit, col, el, row};
mod directory;
mod row;
use row::choice_row;
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextInput, glyphs,
};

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
    mark: Option<&'a Image>,
    role: ChoiceRole,
    edit: Option<String>,
    actions: Option<Vec<ProfileAction>>,
}

impl Entry<'_> {
    fn logo(&self, size: f32) -> Option<El> {
        let image = self.mark?;
        let google_sign_in = self.choice.provider_brand.as_deref() == Some("google");
        let extent = if google_sign_in { size * 0.76 } else { size };
        let mark = el()
            .size(extent, extent)
            .pixels_fit(image.pixels(), SurfaceFit::Fit);
        let mut slot = row()
            .size(size, size)
            .center_y()
            .justify_center()
            .a11y_hidden();
        if google_sign_in {
            slot = slot.radius(size / 2.).fill(Color::WHITE);
        }
        Some(slot.child(mark))
    }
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
            mark: choice
                .provider_brand
                .as_deref()
                .and_then(|id| s.brand.as_ref()?.provider(id)),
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
    let tools =
        browsing.then(|| toolbar(s, picker.command(), create.map(|e| e.choice), &choices, k));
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

fn toolbar(
    s: &State,
    command: &str,
    create: Option<&Choice>,
    entries: &[Entry<'_>],
    k: &Kit,
) -> El {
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
    if command == "providers"
        && let Some(create) = create
    {
        let mut actions = row()
            .key("provider-options")
            .w_full()
            .min_w(0.)
            .flex_wrap()
            .gap(8.)
            .role("group")
            .label("Connection options")
            .child(
                Button::new(create.label.trim_start_matches("+ "))
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Large)
                    .icon(&glyphs::PLUS)
                    .help(&create.description)
                    .on_press(activate(command, &create.value, s.dialogs.generation))
                    .build(k),
            );
        for entry in entries
            .iter()
            .filter(|e| !matches!(e.role, ChoiceRole::Configured { .. } | ChoiceRole::Create))
        {
            let c = entry.choice;
            let mut button = Button::new(c.label.trim_start_matches("+ "))
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Large)
                .help(&c.description)
                .on_press(activate(command, &c.value, s.dialogs.generation));
            if let Some(logo) = entry.logo(18.) {
                button = button.leading(logo);
            }
            actions = actions.child(button.build(k).key(format!("provider-option-{}", c.value)));
        }
        return col()
            .w_full()
            .min_w(0.)
            .gap(12.)
            .child(actions)
            .child(filter.w_full());
    }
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
    let provider_catalogue = catalogue && picker.command() == "providers";
    let matches: Vec<_> = entries
        .iter()
        .filter(|e| {
            e.role != ChoiceRole::Create
                && (!provider_catalogue || matches!(e.role, ChoiceRole::Configured { .. }))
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
        return list.child(if query.is_empty() {
            empty_state(
                glyph,
                "No choices available",
                "Options supplied for this configuration will appear here.",
            )
        } else {
            no_matches("No matching choices", k)
        });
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
                let (title, help) = if picker.command() == "agents" {
                    (
                        "No agents configured",
                        "Select Add agent to choose a model and define what the agent should do.",
                    )
                } else {
                    (
                        "No providers configured",
                        "Choose a connection option above to make its models available to your agents.",
                    )
                };
                list = list.child(empty_state(glyph, title, help));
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
        let mut grid = choice_grid(columns);
        for entry in rows {
            grid = grid.child(row_for(entry));
        }
        list = list.child(section_label(label).py(3.0)).child(grid);
    }
    list
}

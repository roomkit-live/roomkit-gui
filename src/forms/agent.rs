//! Desktop editor for agent profiles. All tabs edit the same host form.
use super::{field_edit, field_view};
use crate::{
    cards::visible,
    navigation::{AGENT, MODELS, TOOLS},
    settings::group,
    state::State,
    theme::{LIGHT, LINE, caption, no_matches, tile},
    view::heading,
};
use roomkit_tui::protocol::{FieldKind, FormSpec};
use rune::{El, ScrollSpec, col, el, row};
use rune_kit::{Checkbox, Kit, SegmentedControl, TextInput};

const GGUF_FIELDS: &[&str] = &[
    "temperature",
    "top_p",
    "top_k",
    "min_p",
    "presence_penalty",
    "repetition_penalty",
    "reasoning_effort",
    "enable_thinking",
    "preserve_thinking",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AgentTab {
    #[default]
    General,
    Model,
    Tools,
}

impl AgentTab {
    const ALL: [Self; 3] = [Self::General, Self::Model, Self::Tools];

    pub(super) fn for_field(name: &str) -> Self {
        match name {
            "tools" => Self::Tools,
            name if GGUF_FIELDS.contains(&name) => Self::Model,
            "provider" | "model" | "effort" | "vision" | "context" | "output"
            | "thinking_budget" => Self::Model,
            _ => Self::General,
        }
    }
}

pub(super) fn is_profile(s: &State, spec: &FormSpec) -> bool {
    spec.command == "agents"
        && !s.agent_tools.is_empty()
        && spec.fields.len() == s.dialogs.edits.len()
        && spec
            .fields
            .iter()
            .any(|f| f.name == "tools" && f.kind == FieldKind::Text)
}

pub(super) fn editor(s: &State, spec: &FormSpec, actions: El, columns: usize, k: &Kit) -> El {
    let generation = s.dialogs.generation;
    let tab = s.dialogs.agent_tab;
    let busy = s.dialogs.saved_form.is_some() || s.dialogs.form_done;
    let name = spec
        .fields
        .iter()
        .position(|f| f.name == "label")
        .and_then(|i| s.dialogs.edits.get(i))
        .map(|edit| edit.text.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or("Untitled agent");
    let title = row()
        .min_w(0.0)
        .grow(1.0)
        .center_y()
        .gap(12.0)
        .child(tile(&AGENT))
        .child(
            col()
                .min_w(0.0)
                .gap(2.0)
                .child(caption("Agent profile"))
                .child(heading(name).wrap_anywhere().max_lines(2)),
        );
    let tabs = SegmentedControl::new(&["General", "Model", "Tools"], Some(tab as usize))
        .label("Agent settings")
        .icons(&[Some(&AGENT), Some(&MODELS), Some(&TOOLS)])
        .as_tabs()
        .fit()
        .on_pick(move |s: &mut State, index, _| {
            if visible(s, generation)
                && let Some(tab) = AgentTab::ALL.get(index)
            {
                s.dialogs.agent_tab = *tab;
                s.dialogs.open_choice = None;
            }
        })
        .build(k);
    let inset = if columns > 1 { 28.0 } else { 16.0 };
    let header = col()
        .w_full()
        .px(inset)
        .py(16.0)
        .gap(14.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], *LINE)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .flex_wrap()
                .child(title)
                .child(actions),
        )
        .child(tabs);
    let content = match tab {
        AgentTab::Tools => tools(s, spec, columns, k),
        _ => settings(s, spec, columns.min(2), k),
    };
    let scroll = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key(format!("agent-section-{generation}-{tab:?}"))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content.px(inset).py(18.0).disabled(busy));
    col()
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .child(header)
        .child(k.scroll_bar(scroll))
}

fn settings(s: &State, spec: &FormSpec, columns: usize, k: &Kit) -> El {
    let mut body = col().w_full().gap(16.0);
    let sections: &[(&str, &[&str])] = match s.dialogs.agent_tab {
        AgentTab::General => &[
            ("Identity", &["label", "scope"]),
            ("", &["instructions"]),
            ("Delegation", &["description", "delegate_when"]),
        ],
        _ => &[
            ("Connection", &["provider", "model"]),
            ("Advanced GGUF settings", GGUF_FIELDS),
            ("Capabilities", &["effort", "vision"]),
            ("Token limits", &["context", "output", "thinking_budget"]),
        ],
    };
    let changed = |name: &str| {
        spec.fields
            .iter()
            .position(|field| field.name == name)
            .and_then(|index| s.dialogs.original_if_changed(index))
    };
    for &(title, names) in sections {
        let gguf = names == GGUF_FIELDS;
        if gguf && changed("provider").is_some() {
            continue;
        }
        let mut grid = el()
            .w_full()
            .min_w(0.0)
            .equal_columns(if names.contains(&"delegate_when") {
                1
            } else {
                columns.min(names.len())
            })
            .gap(16.0);
        let mut added = false;
        for name in names {
            if let Some(index) = spec.fields.iter().position(|f| f.name == *name) {
                grid = grid.child(editor_field(s, spec, index, k));
                added = true;
            }
        }
        if added {
            let content = if gguf && let Some(model) = changed("model").filter(|m| !m.is_empty()) {
                col().w_full().gap(12.0)
                    .child(caption(format!("These settings apply to {model}. Save and reopen to edit the newly selected GGUF.")))
                    .child(grid)
            } else {
                grid
            };
            body = body.child(group(title, content));
        }
    }
    // Hosts can extend the profile. Keep new fields editable on the General tab.
    if s.dialogs.agent_tab == AgentTab::General {
        for (index, field) in spec.fields.iter().enumerate() {
            if !(field.name == "id"
                && s.dialogs
                    .initial_value(index)
                    .is_some_and(|id| !id.is_empty()))
                && AgentTab::for_field(&field.name) == AgentTab::General
                && !sections
                    .iter()
                    .any(|(_, names)| names.contains(&field.name.as_str()))
            {
                body = body.child(editor_field(s, spec, index, k));
            }
        }
    }
    body
}

fn editor_field(s: &State, spec: &FormSpec, index: usize, k: &Kit) -> El {
    let field = &spec.fields[index];
    let help = if field.name == "instructions" {
        "How this agent should respond and work on the project."
    } else if field.name == "model"
        && s.model_search.is_some()
        && !spec
            .fields
            .iter()
            .any(|f| GGUF_FIELDS.contains(&f.name.as_str()))
    {
        "Choose a model from this connection or enter its exact ID."
    } else {
        &field.help
    };
    let input = field_view(s, field, &s.dialogs.edits[index], index, help, k)
        .key(format!("field-{}-{index}", s.dialogs.generation));
    if field.name == "model" && s.model_search.is_some() {
        super::models::field(s, spec, index, input, k)
    } else {
        input
    }
}

fn tools(s: &State, spec: &FormSpec, columns: usize, k: &Kit) -> El {
    let index = spec
        .fields
        .iter()
        .position(|f| f.name == "tools")
        .expect("agent profile tools");
    let generation = s.dialogs.generation;
    let selected: Vec<_> = tool_ids(&s.dialogs.edits[index].text).collect();
    let query = s.dialogs.filter.text.trim().to_lowercase();
    let filter = TextInput::new(&s.dialogs.filter)
        .width(None)
        .label("Search tools")
        .placeholder("Search tools…")
        .on_edit(move |s: &mut State| {
            if visible(s, generation) {
                &mut s.dialogs.filter
            } else {
                &mut s.dialogs.stale
            }
        })
        .build(k)
        .key("agent-tool-filter");
    let body = col().w_full().gap(14.0).child(
        row()
            .w_full()
            .center_y()
            .gap(12.0)
            .child(col().min_w(0.0).grow(1.0).child(filter))
            .child(caption(format!("{} selected", selected.len())).color(*LIGHT)),
    );
    let mut groups = el()
        .w_full()
        .min_w(0.0)
        .equal_columns(columns.min(2))
        .gap(12.0);
    let mut found = false;
    for entries in s.agent_tools.chunk_by(|a, b| a.0 == b.0) {
        let title = entries[0].0;
        let mut grid = el()
            .w_full()
            .min_w(0.0)
            .equal_columns(columns.min(2))
            .gap(6.0);
        let mut any = false;
        for &(_, name, label) in entries.iter().filter(|(_, name, label)| {
            name.contains(&query)
                || label.to_lowercase().contains(&query)
                || title.to_lowercase().contains(&query)
        }) {
            let checkbox = Checkbox::new(selected.contains(&name))
                .label(label)
                .on_toggle(move |s: &mut State| {
                    if visible(s, generation) {
                        let edit = field_edit(s, generation, index);
                        edit.replace_text(toggle_tool(&edit.text, name));
                    }
                })
                .build(k)
                .help(name)
                .key(format!("agent-tool-{name}"))
                .w_full()
                .py(4.0);
            grid = grid.child(checkbox);
            any = true;
        }
        if any {
            groups = groups.child(group(title, grid));
            found = true;
        }
    }
    body.child(if found {
        groups
    } else {
        no_matches("No matching tools", k)
    })
}

fn tool_ids(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(str::trim).filter(|id| !id.is_empty())
}

fn toggle_tool(value: &str, name: &str) -> String {
    let mut ids: Vec<_> = tool_ids(value).collect();
    if ids.contains(&name) {
        ids.retain(|&id| id != name);
    } else {
        ids.push(name);
    }
    ids.join(", ")
}

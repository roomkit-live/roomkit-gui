//! A provider’s model choices live inside the agent draft. The lookup never replaces the form.
use super::{agent::AgentTab, field_edit, save_form};
use crate::{
    cards::visible,
    navigation::MODELS,
    state::State,
    theme::{LIGHT, caption, empty_state, list_row, no_matches},
    view::invoke,
};
use roomkit_tui::protocol::{Choice, Command, Event, FormSpec, RequestId};
use rune::{El, TextEdit, col, row};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};

#[derive(Default)]
pub(crate) struct Models {
    open: bool,
    provider: String,
    request: Option<(RequestId, String)>,
    choices: Vec<Choice>,
    error: String,
    filter: TextEdit,
}

fn current_provider(s: &State, spec: &FormSpec) -> Option<String> {
    let i = spec.fields.iter().position(|f| f.name == "provider")?;
    Some(s.dialogs.edits.get(i)?.text.clone())
}

pub(crate) fn lookup(s: &mut State) -> bool {
    if !s.dialogs.models.open || s.dialogs.hidden || s.dialogs.agent_tab != AgentTab::Model {
        return false;
    }
    let (Some(search), Some(form)) = (s.model_search, s.session.form()) else {
        return false;
    };
    let spec = form.spec();
    if spec.command != "agents" {
        return false;
    }
    let Some(provider) = current_provider(s, spec) else {
        return false;
    };
    if provider == s.dialogs.models.provider {
        return false;
    }
    let search = search(spec.id.as_str());
    let request = s.send(Command::Search {
        name: "agents".into(),
        search: search.as_str().into(),
        query: provider.clone().into(),
    });
    s.dialogs.models = Models {
        open: true,
        provider,
        request: request.map(|r| (r, search)),
        error: if request.is_none() {
            s.session.error().unwrap_or_default().to_owned()
        } else {
            String::new()
        },
        ..Default::default()
    };
    true
}

pub(crate) fn event(s: &mut State, event: &Event) {
    let Some((id, search_id)) = &s.dialogs.models.request else {
        return;
    };
    match event {
        Event::SearchResults {
            conversation,
            request,
            search,
            choices,
        } if id == request
            && search.as_str() == search_id
            && s.session
                .snapshot()
                .is_some_and(|snap| &snap.conversation == conversation) =>
        {
            s.dialogs.models.choices = choices.clone();
            s.dialogs.models.request = None;
        }
        Event::Reply {
            request,
            error: Some(err),
        } if id == request => {
            s.dialogs.models.error = err.message.clone();
            s.dialogs.models.request = None;
        }
        _ => (),
    }
}

pub(super) fn field(s: &State, spec: &FormSpec, index: usize, input: El, k: &Kit) -> El {
    let generation = s.dialogs.generation;
    let open = s.dialogs.models.open;
    let mut controls = row().w_full().center_y().gap(8.).flex_wrap().child(
        Button::new("Choose model")
            .icon(&MODELS)
            .variant(ButtonVariant::Outline)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| {
                if visible(s, generation) {
                    s.dialogs.models = Models {
                        open: !open,
                        ..Default::default()
                    };
                    lookup(s);
                }
            })
            .build(k)
            .key("agent-choose-model"),
    );
    if let Some(snap) = s.session.snapshot()
        && snap.commands.iter().any(|c| c.name == "models")
    {
        let dirty = s.dialogs.edited();
        controls = controls.child(
            Button::new(if dirty {
                "Save and open model library"
            } else {
                "Open model library"
            })
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .icon(&rune_kit::glyphs::FOLDER_OPEN)
            .on_press(move |s: &mut State| {
                if !visible(s, generation) || s.dialogs.form_done || s.dialogs.saved_form.is_some()
                {
                    return;
                }
                if s.dialogs.edited() {
                    save_form(s);
                    s.library_after_save = s
                        .dialogs
                        .saved_form
                        .zip(s.session.snapshot().map(|snap| snap.conversation.clone()));
                } else {
                    s.send(invoke("models", ""));
                }
            })
            .build(k)
            .key("agent-model-library"),
        );
    }
    let mut box_ = col()
        .w_full()
        .min_w(0.)
        .gap(6.)
        .child(input)
        .child(controls);
    if !open {
        return box_;
    }
    let models = &s.dialogs.models;
    if current_provider(s, spec).as_deref() != Some(&models.provider) || models.request.is_some() {
        return box_.child(caption("Loading models…"));
    }
    if !models.error.is_empty() {
        return box_.child(caption(&models.error));
    }
    if models.choices.is_empty() {
        return box_.child(empty_state(
            &MODELS,
            "No models listed for this connection",
            "Enter the model ID in the field above, or choose a different connection.",
        ));
    }
    let filter = TextInput::new(&models.filter)
        .width(None)
        .label("Filter models")
        .placeholder("Filter models…")
        .leading_icon(k.glyph.search)
        .on_edit(move |s: &mut State| {
            if visible(s, generation) {
                &mut s.dialogs.models.filter
            } else {
                &mut s.dialogs.stale
            }
        })
        .build(k)
        .key("agent-model-filter");
    let query = models.filter.text.trim().to_lowercase();
    let mut choices = models
        .choices
        .iter()
        .filter(|c| {
            c.label.to_lowercase().contains(&query) || c.value.to_lowercase().contains(&query)
        })
        .peekable();
    box_ = box_.child(filter);
    if choices.peek().is_none() {
        return box_.child(no_matches("No matching models", k));
    }
    for choice in choices.by_ref().take(32) {
        let value = choice.value.clone();
        let connection = models.provider.clone();
        box_ = box_.child(
            list_row(
                &choice.label,
                if choice.label == value {
                    ""
                } else {
                    &choice.value
                },
                s.dialogs.edits[index].text == value,
                k,
                move |s, _| {
                    if visible(s, generation)
                        && s.dialogs.models.open
                        && s.session
                            .form()
                            .and_then(|f| current_provider(s, f.spec()))
                            .as_ref()
                            == Some(&connection)
                    {
                        field_edit(s, generation, index).replace_text(&value);
                        s.dialogs.models = Models::default();
                    }
                },
            )
            .key(format!("agent-model-{}", choice.value)),
        );
    }
    if choices.next().is_some() {
        box_ = box_.child(caption("Filter to see more models.").color(*LIGHT))
    }
    box_
}

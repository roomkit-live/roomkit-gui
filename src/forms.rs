use crate::cards::{dismiss, visible};
use crate::state::State;
use crate::theme::{INK, LINE, MUTED, NAVY, caption, list_row, primary};
use crate::view::{body, markdown, sheet};
use roomkit_tui::protocol::{Choice, Command, FieldKind, FormField, FormSpec, FormValues};
use rune::{El, TextEdit, col, icon, row, text};
use rune_kit::{Button, Field, Kit, TextArea, TextInput};

mod agent;
pub(crate) mod models;
pub(crate) use agent::AgentTab;

pub(crate) fn form_view(s: &State, spec: &FormSpec, columns: usize, k: &Kit) -> El {
    let generation = s.dialogs.generation;
    let busy = s.dialogs.saved_form.is_some() || s.dialogs.form_done;
    let agent = agent::is_profile(s, spec);
    let cancel = (!spec.dismiss.is_empty()).then_some(spec.dismiss.as_str());
    let dismiss = if crate::settings::glyph(&spec.command).is_some() {
        crate::settings::close(&spec.command, cancel, generation, k)
    } else {
        dismiss(&spec.command, cancel, generation, k)
    };
    let mut actions = row().center_y().gap(8.0);
    if spec.command == "mcp"
        && let Some(next) = spec.fields.iter().find(|field| field.name == "next")
        && let FieldKind::Choice { choices } = &next.kind
        && let Some(mode) = choices
            .iter()
            .find(|choice| matches!(choice.value.as_str(), "advanced" | "simple"))
    {
        let value = mode.value.clone();
        actions = actions.child(
            Button::new(&mode.label)
                .on_press(move |s: &mut State| {
                    if visible(s, generation) && s.dialogs.saved_form.is_none() {
                        submit_form(s, Some(&value));
                    }
                })
                .build(k)
                .key("mcp-edit-mode")
                .disabled(busy),
        );
    }
    let actions = actions
        .child(
            primary(if spec.command == "message" {
                "Send"
            } else if spec.command == "mcp" {
                "Save and connect"
            } else {
                "Save"
            })
            .on_press(move |s: &mut State| {
                if visible(s, generation) {
                    save_form(s);
                }
            })
            .build(k)
            .disabled(busy),
        )
        .child(dismiss.disabled(busy && cancel.is_none()));
    let close = crate::cards::close_action(&spec.command, cancel, generation);
    let can_close = !busy || cancel.is_some();
    let page = if agent {
        agent::editor(s, spec, actions, columns, k)
    } else if spec.command == "providers" {
        provider(s, spec, actions, columns, busy, k)
    } else if let Some(glyph) = crate::settings::glyph(&spec.command) {
        settings_form(s, spec, glyph, actions, columns, busy, k)
    } else {
        let mut fields = col().gap(12.0);
        if !spec.description.is_empty() {
            fields = fields.child(if spec.description_markdown {
                markdown(s, &spec.description, k)
            } else {
                body(&spec.description)
            });
        }
        for (index, (field, edit)) in spec.fields.iter().zip(&s.dialogs.edits).enumerate() {
            if !field_visible(s, spec, field) {
                continue;
            }
            fields = fields.child(
                field_view(s, field, edit, index, &field.help, k)
                    .py(6.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], *LINE)
                    .key(format!("field-{generation}-{index}"))
                    .disabled(busy),
            );
        }
        sheet(&spec.title, None, fields, actions)
    };
    page.on_escape(move |s: &mut State, _| {
        if can_close {
            close(s);
        }
    })
    .on_key_preview(move |s: &mut State, key, _| {
        let save = key.is_command('s')
            || (key.mods.ctrl
                && matches!(&key.key, rune::Key::Text(t) if t.eq_ignore_ascii_case("s")));
        if save && !key.mods.shift && !key.mods.alt && visible(s, generation) {
            save_form(s);
            return true;
        }
        false
    })
}

fn field_visible(s: &State, spec: &FormSpec, field: &FormField) -> bool {
    field.when_choice.as_ref().is_none_or(|(name, value)| {
        spec.fields
            .iter()
            .zip(&s.dialogs.edits)
            .any(|(f, e)| f.name == *name && e.text == *value)
    })
}

fn settings_form(
    s: &State,
    spec: &FormSpec,
    glyph: &'static rune::Icon,
    actions: El,
    columns: usize,
    busy: bool,
    k: &Kit,
) -> El {
    let mut groups: Vec<(&str, Vec<El>)> = Vec::new();
    for (index, (field, edit)) in spec.fields.iter().zip(&s.dialogs.edits).enumerate() {
        if (spec.command == "mcp" && field.name == "next") || !field_visible(s, spec, field) {
            continue;
        }
        let group = match (spec.command.as_str(), field.name.as_str()) {
            ("executors", "schedule" | "group" | "url") => "Send tasks from this workspace",
            ("executors", _) => "Run this machine as a worker",
            ("voice", _) => "Profile",
            ("mcp", "label" | "command" | "url" | "program" | "args") => "Server",
            // One field per variable, `environment-<n>`, then one to add others.
            ("mcp", name) if name.starts_with("environment") => "Environment variables",
            ("mcp", name) if name.starts_with("headers") => "Headers",
            ("mcp", "timeout") => "Connection options",
            ("mcp", _) => "Authentication",
            _ => "Settings",
        };
        let control = field_view(s, field, edit, index, &field.help, k)
            .key(format!("field-{}-{index}", s.dialogs.generation))
            .disabled(busy);
        if let Some((_, fields)) = groups.iter_mut().find(|(title, _)| *title == group) {
            fields.push(control);
        } else {
            groups.push((group, vec![control]));
        }
    }
    let mut content = if spec.command == "executors" && columns > 1 {
        crate::theme::choice_grid(2)
    } else {
        col().w_full().min_w(0.)
    }
    .padding(16.)
    .gap(12.);
    for (heading, fields) in groups {
        content = content.child(crate::settings::group(
            heading,
            col().min_w(0.).w_full().gap(12.).children(fields),
        ));
    }
    crate::settings::page(
        crate::settings::Header::from_title(&spec.title, glyph),
        actions,
        (!spec.description.is_empty()).then(|| {
            if spec.description_markdown {
                markdown(s, &spec.description, k)
            } else {
                caption(&spec.description)
            }
        }),
        content,
        format!("settings-form-{}", s.dialogs.generation),
        k,
    )
}

fn provider(s: &State, spec: &FormSpec, actions: El, columns: usize, busy: bool, k: &Kit) -> El {
    let selected = |name: &str| {
        spec.fields
            .iter()
            .zip(&s.dialogs.edits)
            .find(|(f, _)| f.name == name && matches!(f.kind, FieldKind::Choice { .. }))
            .map(|(_, edit)| edit.text.as_str())
    };
    let authentication = selected("auth");
    let kind = selected("kind");
    let mut sections: Vec<(&str, Vec<El>)> = Vec::new();
    for (i, (field, edit)) in spec.fields.iter().zip(&s.dialogs.edits).enumerate() {
        if field.name == "id" && s.dialogs.initial_value(i).is_some_and(|id| !id.is_empty()) {
            continue;
        }
        // Keep drafts when the user switches methods. Hosts still receive the whole form.
        let relevant = match field.name.as_str() {
            "key" => !matches!(authentication, Some("none" | "environment")),
            "variable" => !matches!(authentication, Some("none" | "stored")),
            "llama_binary" => kind.is_none_or(|kind| kind == "llamacpp"),
            _ => true,
        };
        if !relevant && !field.required {
            continue;
        }
        let section = match field.name.as_str() {
            "label" | "id" => "Identity",
            "kind" | "url" | "timeout" | "llama_binary" => "Connection",
            "auth" | "key" | "variable" => "Credentials",
            _ => "Settings",
        };
        let element = field_view(s, field, edit, i, &field.help, k)
            .key(format!("field-{}-{i}", s.dialogs.generation))
            .disabled(busy);
        if let Some((_, fields)) = sections.iter_mut().find(|(title, _)| *title == section) {
            fields.push(element);
        } else {
            sections.push((section, vec![element]));
        }
    }
    let mut body = col().w_full().min_w(0.).padding(16.).gap(12.);
    if !spec.description.is_empty() {
        body = body.child(if spec.description_markdown {
            markdown(s, &spec.description, k)
        } else {
            caption(&spec.description)
        });
    }
    for (title, fields) in sections {
        let mut grid = rune::el()
            .w_full()
            .min_w(0.)
            .equal_columns(columns.min(2).min(fields.len()))
            .gap(14.);
        for field in fields {
            grid = grid.child(field);
        }
        body = body.child(crate::settings::group(title, grid));
    }
    crate::settings::page(
        crate::settings::Header::from_title(&spec.title, &crate::navigation::CONNECT),
        actions,
        None,
        body,
        format!("provider-fields-{}", s.dialogs.generation),
        k,
    )
}

fn field_view(
    s: &State,
    field: &FormField,
    edit: &TextEdit,
    index: usize,
    help: &str,
    k: &Kit,
) -> El {
    let label = if field.required {
        format!("{} *", field.label)
    } else {
        field.label.clone()
    };
    let generation = s.dialogs.generation;
    let error = s
        .dialogs
        .validate_fields
        .then(|| field_error(field, edit))
        .flatten();
    let input = match &field.kind {
        FieldKind::Choice { choices } => choice_field(s, choices, &label, index, k),
        FieldKind::Multiline => TextArea::new(edit)
            .width(None)
            .label(&label)
            .invalid(error.is_some())
            .rows(3)
            .on_edit(move |s: &mut State| field_edit(s, generation, index))
            .build(k),
        FieldKind::Secret => TextInput::new(edit)
            .width(None)
            .label(&label)
            .invalid(error.is_some())
            .secure()
            .on_edit(move |s: &mut State| field_edit(s, generation, index))
            .build(k),
        _ => TextInput::new(edit)
            .invalid(error.is_some())
            .width(None)
            .label(&label)
            .on_edit(move |s: &mut State| field_edit(s, generation, index))
            .build(k),
    };
    let input = if s.session.form().is_some_and(|form| {
        s.folder_field == Some((form.spec().command.as_str(), field.name.as_str()))
    }) && field.kind == FieldKind::Text
    {
        row()
            .w_full()
            .gap(8.)
            .center_y()
            .child(input.min_w(0.).grow(1.))
            .child(folder_picker(generation, index, k))
    } else {
        input
    };
    let mut field_box = Field::new().label(label).control(input).error_opt(error);
    if !help.is_empty() {
        field_box = field_box.suffix(help);
    }
    field_box.build(k)
}

fn folder_picker(generation: u64, index: usize, k: &Kit) -> El {
    Button::new("Browse…")
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            if !visible(s, generation) {
                return;
            }
            let options = rune::FileDialogOptions {
                title: "Choose a folder".into(),
                ..Default::default()
            };
            tx.open_folder(options, move |s: &mut State, result, _| {
                if !visible(s, generation) {
                    return;
                }
                match result {
                    Ok(Some(path)) => match path.to_str() {
                        Some(path) => *field_edit(s, generation, index) = TextEdit::new(path),
                        None => s.session.report_error("Choose a folder with a UTF-8 path."),
                    },
                    Ok(None) => {}
                    Err(error) => s
                        .session
                        .report_error(format!("Could not open the folder picker: {error}")),
                }
            });
        })
        .build(k)
}

fn field_error(field: &FormField, edit: &TextEdit) -> Option<String> {
    let limit = roomkit_tui::protocol::limits::MAX_FORM_VALUE_BYTES;
    if field.required && edit.text.trim().is_empty() {
        Some(format!("{} is required.", field.label))
    } else if edit.text.len() > limit {
        Some(format!("Shorten this value to {limit} bytes or fewer."))
    } else {
        None
    }
}

fn choice_field(s: &State, choices: &[Choice], label: &str, index: usize, k: &Kit) -> El {
    let generation = s.dialogs.generation;
    let selected = &s.dialogs.edits[index].text;
    let current = choices
        .iter()
        .find(|c| &c.value == selected)
        .map_or("Choose…", |c| c.label.as_str());
    let open = s.dialogs.open_choice == Some(index);
    let key = format!("select-{generation}-{index}");
    let arrow = if open {
        k.glyph.chevron_up
    } else {
        k.glyph.chevron_down
    };
    let trigger = k
        .interactive(
            row()
                .w_full()
                .h(34.0)
                .center_y()
                .px(10.0)
                .gap(8.0)
                .radius(6.0)
                .border(1.0, *LINE)
                .fill(*NAVY),
        )
        .role("button")
        .label(format!("{label} · {current}"))
        .expanded(open)
        .focusable(true)
        .on_press(move |s: &mut State| {
            if visible(s, generation) {
                s.dialogs.open_choice = (s.dialogs.open_choice != Some(index)).then_some(index);
            }
        })
        .child(
            text(current)
                .min_w(0.0)
                .grow(1.0)
                .truncate()
                .color(*INK)
                .font(k.ty.ui)
                .a11y_hidden(),
        )
        .child(icon(arrow, 16.0).color(*MUTED).a11y_hidden())
        .key(&key);
    let mut control = col().w_full().gap(4.0).child(trigger);
    if open {
        for choice in choices {
            let (value, key) = (choice.value.clone(), key.clone());
            control = control.child(list_row(
                &choice.label,
                &choice.description,
                &choice.value == selected,
                k,
                move |s, tx| {
                    if visible(s, generation) && s.dialogs.open_choice == Some(index) {
                        *field_edit(s, generation, index) = TextEdit::new(&value);
                        s.dialogs.open_choice = None;
                        tx.focus_when_shown(&key, false);
                    }
                },
            ));
        }
        control = control.on_escape(move |s: &mut State, tx| {
            if visible(s, generation) {
                s.dialogs.open_choice = None;
                tx.focus_when_shown(&key, false);
            }
        });
    }
    control
}

fn field_edit(s: &mut State, generation: u64, index: usize) -> &mut TextEdit {
    let dialogs = &mut s.dialogs;
    if dialogs.generation == generation
        && !dialogs.hidden
        && !dialogs.form_done
        && dialogs.saved_form.is_none()
        && let Some(edit) = dialogs.edits.get_mut(index)
    {
        return edit;
    }
    &mut dialogs.stale
}

fn save_form(s: &mut State) {
    submit_form(s, None);
}

fn submit_form(s: &mut State, next: Option<&str>) {
    if s.dialogs.saved_form.is_some() || s.dialogs.form_done {
        return;
    }
    let Some(form) = s.session.form().map(|f| f.spec()) else {
        return;
    };
    s.dialogs.validate_fields = true;
    let mut values = FormValues::new();
    for (field, edit) in form.fields.iter().zip(&s.dialogs.edits) {
        if field_visible(s, form, field) && next.is_none() && field_error(field, edit).is_some() {
            if agent::is_profile(s, form) {
                s.dialogs.agent_tab = AgentTab::for_field(&field.name);
            }
            return;
        }
        values.insert(
            &field.name,
            if field.name == "next" {
                next.unwrap_or(&edit.text)
            } else {
                &edit.text
            },
        );
    }
    s.dialogs.saved_form = s.send(Command::SubmitForm {
        name: form.command.clone(),
        form: form.id.clone(),
        values: Box::new(values),
    });
}

#[cfg(test)]
mod agent_tests;

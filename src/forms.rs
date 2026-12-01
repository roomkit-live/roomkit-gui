use crate::cards::{dismiss, visible};
use crate::state::State;
use crate::view::{body, button, heading, markdown};
use roomkit_tui::protocol::{Command, FieldKind, FormSpec, FormValues};
use rune::{El, TextEdit, col, row};
use rune_kit::{Kit, TextArea, TextInput};

pub(crate) fn form_view(s: &State, spec: &FormSpec, k: &Kit) -> El {
    let generation = s.dialogs.generation;
    let mut card = col().child(heading(&spec.title));
    if !spec.description.is_empty() {
        card = card.child(if spec.description_markdown {
            markdown(&spec.description, k)
        } else {
            body(&spec.description)
        });
    }
    let busy = s.dialogs.saved_form.is_some() || s.dialogs.form_done;
    for (index, field) in spec.fields.iter().enumerate() {
        let Some(edit) = s.dialogs.edits.get(index) else {
            continue;
        };
        let label = if field.required {
            format!("{} *", field.label)
        } else {
            field.label.clone()
        };
        card = card.child(body(&label));
        if !field.help.is_empty() {
            card = card.child(body(&field.help));
        }
        let input = match &field.kind {
            FieldKind::Choice { choices } => {
                let mut options = col().gap(4.0);
                for choice in choices {
                    let value = choice.value.clone();
                    let label = if edit.text == value {
                        format!("✓ {}", choice.label)
                    } else {
                        choice.label.clone()
                    };
                    options = options.child(button(
                        label,
                        move |s| {
                            if visible(s, generation) {
                                *field_edit(s, generation, index) = TextEdit::new(&value);
                            }
                        },
                        k,
                    ));
                }
                options
            }
            FieldKind::Multiline => TextArea::new(edit)
                .label(&label)
                .rows(3)
                .on_edit(move |s: &mut State| field_edit(s, generation, index))
                .build(k),
            FieldKind::Secret => TextInput::new(edit)
                .label(&label)
                .secure()
                .on_edit(move |s: &mut State| field_edit(s, generation, index))
                .build(k),
            _ => TextInput::new(edit)
                .label(&label)
                .on_edit(move |s: &mut State| field_edit(s, generation, index))
                .build(k),
        };
        card = card.child(
            input
                .key(format!("field-{generation}-{index}"))
                .disabled(busy),
        );
    }
    let cancel = (!spec.dismiss.is_empty()).then_some(spec.dismiss.as_str());
    card.child(
        row()
            .gap(8.0)
            .child(
                button(
                    "Save",
                    move |s| {
                        if visible(s, generation) {
                            save_form(s);
                        }
                    },
                    k,
                )
                .disabled(busy),
            )
            .child(
                dismiss(&spec.command, cancel, generation, k).disabled(busy && cancel.is_none()),
            ),
    )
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
    if s.dialogs.saved_form.is_some() || s.dialogs.form_done {
        return;
    }
    let Some(form) = s.session.form().map(|f| f.spec()) else {
        return;
    };
    let mut values = FormValues::new();
    for (field, edit) in form.fields.iter().zip(&s.dialogs.edits) {
        if (field.required && edit.text.trim().is_empty())
            || edit.text.len() > roomkit_tui::protocol::limits::MAX_FORM_VALUE_BYTES
        {
            s.error = format!("Check the value of {}.", field.label);
            return;
        }
        values.insert(&field.name, &edit.text);
    }
    s.dialogs.saved_form = s.send(Command::SubmitForm {
        name: form.command.clone(),
        form: form.id.clone(),
        values: Box::new(values),
    });
}

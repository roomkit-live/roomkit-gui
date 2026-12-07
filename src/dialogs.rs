use roomkit_tui::Session;
use roomkit_tui::protocol::{Event, FieldKind, FormSpec, QuestionId, RequestId};
use rune::TextEdit;
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Dialogs {
    pub generation: u64,
    pub hidden: bool,
    pub edits: Vec<TextEdit>,
    initial_values: Vec<String>,
    pub filter: TextEdit,
    /// Entry of the open selector highlighted by the keyboard.
    pub choice: usize,
    pub models: crate::forms::models::Models,
    pub agent_tab: crate::forms::AgentTab,
    pub open_choice: Option<usize>,
    pub answers: Vec<(BTreeSet<usize>, TextEdit)>,
    pub(crate) question: Option<QuestionId>,
    pub waiting_question: Option<RequestId>,
    pub saved_form: Option<RequestId>,
    pub form_done: bool,
    pub validate_fields: bool,
    pub stale: TextEdit,
}

impl Dialogs {
    pub fn new() -> Self {
        Self {
            stale: TextEdit::default().secure(),
            ..Self::default()
        }
    }

    pub fn initial_value(&self, index: usize) -> Option<&str> {
        self.initial_values.get(index).map(String::as_str)
    }

    pub fn original_if_changed(&self, index: usize) -> Option<&str> {
        let initial = self.initial_value(index)?;
        (self.edits.get(index)?.text.trim() != initial).then_some(initial)
    }

    pub fn edited(&self) -> bool {
        !self.edits.iter().map(|e| &e.text).eq(&self.initial_values)
    }

    pub fn blocks_navigation(&self, session: &Session) -> bool {
        !self.hidden
            && (session.panel().is_some_and(|p| {
                let spec = p.spec();
                !(crate::settings::pages::supported(&spec.command)
                    && (!spec.sections.is_empty()
                        || spec.actions.iter().any(|c| {
                            c.setting.as_ref().is_some_and(|entry| {
                                entry.role == roomkit_tui::protocol::SettingRole::Toolbar
                            })
                        })))
            }) || session.form().is_some_and(|form| {
                self.saved_form.is_some()
                    || self.form_done
                    || !form.spec().dismiss.is_empty()
                    || self.edited()
            }))
    }

    pub fn active(&self, session: &Session) -> bool {
        !self.hidden
            && (session.panel().is_some() || session.form().is_some() || session.picker().is_some())
    }

    pub fn before(&mut self, event: &Event, session: &Session) -> Option<FormSpec> {
        let room = session.snapshot().map(|s| &s.conversation);
        let fresh = match event {
            Event::Snapshot(snap) => snap.validate().is_ok(),
            Event::Choices {
                conversation,
                command,
                choices,
                ..
            } => {
                Some(conversation) == room
                    && (self.hidden
                        || !session
                            .picker()
                            .is_some_and(|p| p.refreshes(command, choices)))
                    && session
                        .snapshot()
                        .is_some_and(|s| s.commands.iter().any(|c| c.name == *command))
            }
            Event::Search {
                conversation,
                search,
            } => {
                Some(conversation) == room
                    && session
                        .snapshot()
                        .is_some_and(|s| s.commands.iter().any(|c| c.name == search.command))
            }
            Event::SearchResults { .. } => {
                self.choice = 0;
                false
            }
            Event::Form { conversation, form } => {
                Some(conversation) == room
                    && session
                        .snapshot()
                        .is_some_and(|s| s.commands.iter().any(|c| c.name == form.command))
            }
            Event::Panel {
                conversation,
                panel,
            } => {
                Some(conversation) == room
                    && session
                        .snapshot()
                        .is_some_and(|s| s.commands.iter().any(|c| c.name == panel.command))
            }
            Event::FormCompleted {
                conversation,
                form: id,
                ..
            } => {
                Some(conversation) == room
                    && !self.hidden
                    && session.form().is_some_and(|f| f.spec().id == *id)
            }
            Event::Reply { request, error } => {
                if self.waiting_question == Some(*request) && error.is_some() {
                    self.waiting_question = None;
                }
                if self.saved_form == Some(*request) {
                    self.saved_form = None;
                    self.form_done = error.is_none();
                }
                false
            }
            _ => false,
        };
        if fresh {
            self.generation = self.generation.wrapping_add(1);
            self.hidden = false;
            self.form_done = false;
            self.validate_fields = false;
            self.saved_form = None;
            self.filter = match event {
                Event::Search { search, .. } => TextEdit::new(search.query.clone()),
                _ => TextEdit::default(),
            };
            self.choice = 0;
            self.agent_tab = Default::default();
            self.models = Default::default();
            self.open_choice = None;
        }
        if fresh && let Event::Form { form, .. } = event {
            Some(form.clone())
        } else {
            None
        }
    }

    pub fn after(&mut self, session: &Session, initial: Option<FormSpec>) {
        if let Some(form) = initial
            && session.form().is_some_and(|f| {
                let spec = f.spec();
                spec.id == form.id
                    && spec.command == form.command
                    && spec.fields.len() == form.fields.len()
                    && spec.fields.iter().zip(&form.fields).all(|(a, b)| {
                        a.name == b.name
                            && a.kind == b.kind
                            && b.value.len() <= roomkit_tui::protocol::limits::MAX_FORM_VALUE_BYTES
                    })
            })
        {
            self.edits = form
                .fields
                .into_iter()
                .map(|field| match field.kind {
                    FieldKind::Secret => TextEdit::default().secure(),
                    FieldKind::Choice { choices }
                        if !choices.iter().any(|c| c.value == field.value) =>
                    {
                        TextEdit::new(choices.first().map_or("", |c| c.value.as_str()))
                    }
                    _ => TextEdit::new(field.value),
                })
                .collect();
            if form.command == "message"
                && let [body] = self.edits.as_mut_slice()
            {
                body.focused = true;
            }
            // The initial text of a secret field is always empty.
            self.initial_values = self.edits.iter().map(|edit| edit.text.clone()).collect();
        }
        if session.form().is_none() || self.hidden {
            self.edits.clear();
            self.initial_values.clear();
        }
        let question = session.question().map(|card| card.question());
        if question.map(|q| &q.id) != self.question.as_ref() {
            self.question = question.map(|q| q.id.clone());
            self.answers = (0..question.map_or(0, |q| q.items.len()))
                .map(|_| Default::default())
                .collect();
            self.waiting_question = None;
        }
    }

    pub fn dismiss(&mut self) {
        self.hidden = true;
        self.open_choice = None;
        self.edits.clear();
        self.initial_values.clear();
        self.generation = self.generation.wrapping_add(1);
    }
}

mod choices;
#[cfg(test)]
mod interaction_tests;
mod steering;

use crate::dialogs::Dialogs;
use roomkit_tui::protocol::{Command, ConversationId, Event, PermissionId, RequestId};
use roomkit_tui::{APPROVAL_ARMING_DELAY, Client, Limits, Session, SessionObserver};
use rune::{TextEdit, Tx};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Conversation,
    Commands,
    History,
    Modes,
    ReplySettings,
    FontLicenses,
}

pub(crate) struct State {
    client: Option<Client>,
    pub session: Session,
    pub kit: rune_kit::Kit,
    pub presentation: crate::presentation::Presentation,
    pub brand: Option<crate::theme::Brand>,
    pub previews: Option<crate::transcript::images::Previews>,
    pub app_title: &'static str,
    pub tools: crate::ToolPresentations,
    pub agent_tools: Vec<(&'static str, &'static str, &'static str)>,
    pub italic_messages: Option<fn(&roomkit_tui::protocol::Message) -> bool>,
    pub task_rooms: bool,
    pub model_search: Option<fn(&str) -> String>,
    pub profile_actions: Option<crate::ProfileActions>,
    pub library_after_save: Option<(RequestId, ConversationId)>,
    pub profile_editor: Option<crate::ProfileEditor>,
    pub choice_roles: Option<crate::ChoiceStyler>,
    pub edit: TextEdit,
    pub(crate) image_menu: bool,
    pub(crate) image_pick: Option<crate::image_picker::Pending>,
    pub(crate) camera_window: Option<rune::WindowHandle>,
    pub(crate) photo: Option<crate::photo::Review>,
    pub(crate) drafts: BTreeMap<ConversationId, (String, bool)>,
    pub copied_until: Option<Instant>,
    pub dialogs: Dialogs,
    pub closing: bool,
    pub page: Page,
    pub files: Option<crate::files::Explorer>,
    pub command_filter: TextEdit,
    pub history: Option<crate::history::History>,
    pub removal: Option<crate::removal::Removal>,
    pub folder_field: Option<(&'static str, &'static str)>,
    pub removal_note: Option<&'static str>,
    pub prepare_removal: Option<crate::HistoryRemoval>,
    pub history_filter: TextEdit,
    pub renaming: Option<crate::history::rename::Renaming>,
    pub title_edit: TextEdit,
    pub history_labels: crate::HistoryActionLabels,
    pub labels: crate::InterfaceLabels,
    pub details: Option<bool>,
    pub rail: crate::navigation::Rail,
    /// First displayed block while reading history. None follows the live tail.
    pub timeline_start: Option<usize>,
    pub timeline_read: Option<crate::transcript::paging::Read>,
    pub timeline_offset: std::rc::Rc<Cell<f32>>,
    submitted: Option<(RequestId, String)>,
    permission: Option<PermissionId>,
    // Set only when the view has actually built the matching card.
    pub shown: Cell<Option<Instant>>,
    armed: bool,
    pub(crate) epoch: Instant,
    pub working_seconds: Option<u64>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            client: None,
            kit: crate::theme::kit(),
            presentation: Default::default(),
            brand: None,
            previews: None,
            app_title: "RoomKit",
            tools: Default::default(),
            choice_roles: None,
            profile_editor: None,
            model_search: None,
            task_rooms: false,
            profile_actions: None,
            library_after_save: None,
            agent_tools: Vec::new(),
            italic_messages: None,
            session: Session::new(Limits::default()),
            edit: TextEdit::default(),
            image_menu: false,
            image_pick: None,
            photo: None,
            camera_window: None,
            drafts: BTreeMap::new(),
            copied_until: None,
            dialogs: Dialogs::new(),
            closing: false,
            page: Page::Conversation,
            files: None,
            command_filter: TextEdit::default(),
            history: None,
            removal: None,
            folder_field: None,
            removal_note: None,
            prepare_removal: None,
            history_filter: TextEdit::default(),
            renaming: None,
            title_edit: TextEdit::default(),
            history_labels: Default::default(),
            labels: Default::default(),
            details: None,
            rail: Default::default(),
            timeline_start: None,
            timeline_read: None,
            timeline_offset: Default::default(),
            submitted: None,
            permission: None,
            shown: Cell::new(None),
            armed: false,
            epoch: Instant::now(),
            working_seconds: None,
        }
    }
}

impl State {
    pub fn connected(
        client: Client,
        observer: SessionObserver,
        tools: crate::ToolPresentations,
    ) -> Self {
        Self {
            client: Some(client),
            tools,
            session: Session::new(Limits::default()).with_observer(observer),
            ..Self::default()
        }
    }

    pub(crate) fn timeline_reader(
        &self,
    ) -> Option<std::sync::Arc<dyn roomkit_tui::TimelineReader>> {
        self.client.as_ref().and_then(Client::timeline_reader)
    }

    pub(crate) fn load_images(&mut self, cache: std::sync::Arc<rune::ImageCache>) {
        self.brand = Some(crate::theme::Brand::load(&cache, self.presentation.light));
        self.previews = self
            .client
            .as_ref()
            .and_then(Client::image_reader)
            .map(|reader| crate::transcript::images::Previews::new(reader, cache));
    }

    pub fn poll(&mut self, _: f64, tx: &mut Tx) -> bool {
        let room_before = self.session.snapshot().map(|s| s.conversation.clone());
        let had_modal = self.modal();
        let mut changed = self.sync_input();
        let mut delay = Duration::from_millis(40);
        for _ in 0..128 {
            let Some(client) = self.client.as_ref() else {
                break;
            };
            match client.try_recv() {
                Ok(event) => {
                    self.apply(event);
                    changed = true;
                    delay = Duration::from_millis(8);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    tx.quit();
                    return true;
                }
            }
        }
        if let Some(history) = &mut self.history {
            let room = self
                .session
                .snapshot()
                .filter(|snap| snap.commands.iter().any(|c| c.name == "resume"));
            changed |= history.poll(room);
            if let Some(snap) = room
                && room_before.as_ref() != Some(&snap.conversation)
                && history.tabs.is_some()
            {
                crate::history::tabs::reveal(tx, &snap.conversation);
            }
        }
        changed |= self.files.as_mut().is_some_and(|files| files.poll(tx));
        changed |= self.previews.as_ref().is_some_and(|p| p.changed());
        changed |= crate::transcript::paging::poll(self, tx);
        changed |= crate::image_picker::poll(self);
        changed |= crate::photo::poll(self);
        changed |= crate::removal::poll(self);
        changed |= crate::history::rename::poll(self);
        changed |= self.request_choices();
        changed |= self.request_search();
        changed |= crate::forms::models::lookup(self);
        changed |= self.advance_send_now();
        changed |= self.tick_working_clock();
        if self.copied_until.is_some_and(|end| Instant::now() >= end) {
            self.copied_until = None;
            changed = true;
        }
        if let Some(snap) = self.session.snapshot()
            && (room_before.as_ref() != Some(&snap.conversation) || had_modal)
            && !self.modal()
        {
            let field = match self.page {
                Page::History => "history-search",
                _ => "composer",
            };
            tx.focus_when_shown(field, false);
        }
        tx.wake_after(delay);
        let armed = self
            .shown
            .get()
            .is_some_and(|t| t.elapsed() >= APPROVAL_ARMING_DELAY);
        changed | (std::mem::replace(&mut self.armed, armed) != armed)
    }

    pub fn apply(&mut self, event: Event) {
        self.sync_input();
        crate::forms::models::event(self, &event);
        let open_library = match &event {
            Event::Reply { request, error }
                if self
                    .library_after_save
                    .as_ref()
                    .is_some_and(|(r, _)| r == request) =>
            {
                self.library_after_save
                    .take()
                    .filter(|_| error.is_none())
                    .map(|(_, room)| room)
            }
            _ => None,
        };
        let reply_to_editor = matches!(event, Event::Reply { .. }) && !self.edit.text.is_empty();
        crate::removal::on_event(self, &event);
        if let Event::Reply {
            request,
            error: Some(_),
        } = &event
            && let Some(history) = &mut self.history
            && history.switching == Some(*request)
        {
            history.switching = None;
            if let Some(tabs) = &mut history.tabs {
                tabs.cancel_close();
            }
        }
        let clear_draft = match &event {
            Event::Reply { request, error }
                if self.submitted.as_ref().is_some_and(|(id, _)| id == request) =>
            {
                self.submitted
                    .take()
                    .is_some_and(|(_, sent)| error.is_none() && sent == self.edit.text)
            }
            _ => false,
        };
        if let Event::Snapshot(snap) = &event
            && snap.validate().is_ok()
        {
            // A fresh attachment supersedes all outstanding connection-local requests.
            let position = crate::transcript::paging::position(self);
            self.timeline_read = None;
            self.submitted = None;
            if let Some(history) = &mut self.history {
                if let Some(tabs) = &mut history.tabs {
                    if let Some(current) = self.session.snapshot() {
                        tabs.remember(&current.conversation, position);
                    }
                    tabs.confirm(&snap.conversation);
                }
                history.switching = None;
            }
        }
        let before = self.session.snapshot().map(|s| s.conversation.clone());
        let literal = self.session.draft_is_literal();
        let form = self.dialogs.before(&event, &self.session);
        self.session.apply_at(event, self.epoch.elapsed());
        if clear_draft || (reply_to_editor && self.session.draft().is_empty()) {
            self.edit.replace_text("");
            self.session.set_draft("");
        }
        if let Some(room) = self.session.snapshot().map(|s| &s.conversation)
            && Some(room) != before.as_ref()
        {
            self.change_conversation(before, room.clone(), literal);
        }
        self.dialogs.after(&self.session, form);
        if let Some(room) = open_library
            && self.session.snapshot().is_some_and(|snap| {
                snap.conversation == room && snap.commands.iter().any(|c| c.name == "models")
            })
        {
            self.send(crate::view::invoke("models", ""));
        }
        let current = self.session.permissions().first().map(|p| p.id.clone());
        if self.permission != current {
            self.permission = current;
            self.armed = false;
            self.shown.set(None);
        }
    }

    fn change_conversation(
        &mut self,
        previous: Option<ConversationId>,
        room: ConversationId,
        literal: bool,
    ) {
        let deleting_from_history = self.page == Page::History
            && previous
                .as_ref()
                .is_some_and(|id| self.removal.as_ref().is_some_and(|r| r.detaching(id)));
        if deleting_from_history {
            if let Some(history) = &mut self.history {
                history.replacement_draft = Some(room.clone());
            }
        } else {
            self.page = Page::Conversation;
        }
        crate::history::rename::cancel(self);
        self.image_menu = false;
        self.image_pick = None;
        self.photo = None;
        if let Some(previews) = &mut self.previews {
            previews.clear();
        }
        let position = self
            .history
            .as_ref()
            .and_then(|h| h.tabs.as_ref())
            .and_then(|tabs| tabs.position(&room));
        crate::transcript::paging::restore(self, position);
        if let Some(previous) = previous
            && !self.edit.text.is_empty()
        {
            self.drafts
                .insert(previous, (std::mem::take(&mut self.edit.text), literal));
        }
        let (draft, literal) = self.drafts.remove(&room).unwrap_or_default();
        self.edit = TextEdit::new(&draft);
        if literal {
            self.session.set_message_draft(draft);
        } else {
            self.session.set_draft(draft);
        }
        self.submitted = None;

        self.library_after_save = None;
        self.permission = None;
    }

    fn tick_working_clock(&mut self) -> bool {
        let seconds = self
            .session
            .run_elapsed(self.epoch.elapsed())
            .map(|elapsed| elapsed.as_secs());
        std::mem::replace(&mut self.working_seconds, seconds) != seconds
    }

    pub fn working(&self) -> bool {
        self.submitted.is_some() || self.session.is_executing()
    }

    pub fn approve_ready(&self, id: &PermissionId) -> bool {
        self.armed && self.permission.as_ref() == Some(id) && !self.session.deciding(id)
    }

    pub fn send(&mut self, command: Command) -> Option<RequestId> {
        let request = match self.session.request(command) {
            Ok(request) => request,
            Err(error) => {
                self.report_session_error(&error);
                return None;
            }
        };
        if let Err(error) = self.client.as_ref()?.try_send(request.clone()) {
            self.session.report_error(error.to_string());
            return None;
        }

        self.session.sent(&request);
        Some(request.id)
    }

    pub fn can_switch(&self) -> bool {
        !self.navigation_locked()
            && !self.working()
            && crate::voice::status(self).is_none()
            && self.history.as_ref().is_some_and(|h| h.switching.is_none())
    }

    pub fn switch(&mut self, command: Command) {
        if self.can_switch()
            && let Some(request) = self.send(command)
        {
            self.leave_dialog();
            if let Some(history) = &mut self.history {
                history.switching = Some(request);
            }
        }
    }

    pub fn submit(&mut self) {
        self.sync_input();
        if self.submitted.is_some()
            || self.session.sends_after_interruption()
            || self.modal()
            || self.closing
        {
            return;
        }
        if self.edit.text.len() > roomkit_tui::protocol::limits::MAX_TEXT_BYTES {
            self.session.report_error(self.labels.composer.too_long);
            return;
        }
        let input = self.session.input_command();
        if let Some(menu) = self.composer_choices()
            && (self.session.input_choices().is_some()
                || (!menu.entries().is_empty()
                    && !input
                        .as_ref()
                        .is_ok_and(|cmd| self.session.is_complete_invocation(cmd))))
        {
            self.choose_argument(menu.selected());
            return;
        }
        match input {
            Ok(command) => self.submit_command(command),
            Err(error) => self.report_session_error(&error),
        }
    }

    /// Tell the person why the session refused, in the host's words.
    pub fn report_session_error(&mut self, error: &roomkit_tui::SessionError) {
        let text = (self.labels.composer.session_error)(error).unwrap_or_else(|| error.to_string());
        self.session.report_error(text);
    }

    fn needs_decision(&self) -> bool {
        self.photo.is_some()
            || self.removal.is_some()
            || !self.session.permissions().is_empty()
            || self.session.question().is_some()
    }

    pub fn modal(&self) -> bool {
        self.needs_decision() || self.dialogs.active(&self.session)
    }

    pub fn navigation_locked(&self) -> bool {
        self.closing || self.needs_decision() || self.dialogs.blocks_navigation(&self.session)
    }

    pub fn leave_dialog(&mut self) {
        if self.dialogs.active(&self.session) {
            self.dialogs.dismiss();
        }
    }

    pub fn confirm_close(&mut self) -> bool {
        if let Some(previews) = &mut self.previews {
            previews.viewer = None;
        }
        self.photo = None;
        self.closing = self.session.is_executing()
            || self.session.exit_warning().is_some()
            || !self.edit.text.trim().is_empty();
        self.closing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roomkit_tui::protocol::{Actor, CommandSpec, FieldKind, FormField, FormSpec, Snapshot};
    use roomkit_tui::{Host, connection};
    use std::num::NonZeroUsize;

    fn fixture() -> (State, Host) {
        let (client, host) = connection(NonZeroUsize::MIN);
        let mut s = State::connected(client, SessionObserver::default(), Default::default());
        let mut snap = Snapshot::new("room", "Project", Actor::new("agent", "Agent"));
        snap.commands
            .push(CommandSpec::new("edit", "Edit connection"));
        s.apply(Event::Snapshot(snap));
        (s, host)
    }

    #[test]
    fn switching_restores_only_the_draft_for_the_attached_conversation() {
        let (mut s, _host) = fixture();
        s.edit = TextEdit::new("Original draft");
        let attach =
            |id: &str| Event::Snapshot(Snapshot::new(id, "Project", Actor::new("agent", "Agent")));
        s.apply(attach("other"));
        assert!(s.edit.text.is_empty());
        s.edit = TextEdit::new("Another draft");
        s.apply(attach("room"));
        assert_eq!(s.edit.text, "Original draft");
        s.apply(attach("other"));
        assert_eq!(s.session.draft(), "Another draft");
    }

    #[test]
    fn a_reply_only_clears_the_edit_that_was_sent() {
        let (mut s, host) = fixture();
        s.edit = TextEdit::new("hello");
        s.submit();
        let request = host.try_recv().unwrap();
        assert!(matches!(request.command, Command::Submit { ref text, .. } if text == "hello"));
        s.edit = TextEdit::new("next");
        s.apply(Event::Reply {
            request: request.id,
            error: None,
        });
        assert_eq!(s.edit.text, "next");
        s.submit();
        let request = host.try_recv().unwrap();
        s.apply(Event::Reply {
            request: request.id,
            error: None,
        });
        assert!(s.edit.text.is_empty());
    }

    #[test]
    fn a_full_connection_preserves_the_draft_for_retry() {
        let (mut s, host) = fixture();
        s.send(Command::Invoke {
            name: "edit".into(),
            arguments: String::new(),
        });
        s.edit = TextEdit::new("retry");
        s.submit();
        assert!(s.session.error().is_some());
        assert_eq!(s.edit.text, "retry");
        host.try_recv().unwrap();
        s.submit();
        assert!(matches!(
            host.try_recv().unwrap().command,
            Command::Submit { .. }
        ));
    }

    #[test]
    fn send_now_waits_for_the_cut_and_only_clears_the_accepted_draft() {
        let (mut s, host) = fixture();
        let mut snap = s.session.snapshot().unwrap().clone();
        snap.can_interrupt = true;
        snap.can_cut_to_send = true;
        s.apply(Event::Snapshot(snap));
        s.apply(Event::RunStarted {
            conversation: "room".into(),
            run: "run".into(),
            answers: None,
        });
        s.edit = TextEdit::new("Follow up");
        s.send_now();
        let cut = host.try_recv().unwrap();
        assert!(matches!(cut.command, Command::Interrupt { .. }));
        assert!(s.session.sends_after_interruption());
        s.apply(Event::Reply {
            request: cut.id,
            error: None,
        });
        s.apply(Event::RunFinished {
            conversation: "room".into(),
            run: "run".into(),
            outcome: roomkit_tui::protocol::RunOutcome::Interrupted,
        });
        assert!(s.advance_send_now());
        let submit = host.try_recv().unwrap();
        assert!(matches!(submit.command, Command::Submit { ref text, .. } if text == "Follow up"));
        assert_eq!(s.edit.text, "Follow up");
        s.apply(Event::Reply {
            request: submit.id,
            error: None,
        });
        assert!(s.edit.text.is_empty());
        assert!(!s.advance_send_now());
    }

    #[test]
    fn answering_a_handed_message_does_not_submit_its_text_again() {
        let (mut s, host) = fixture();
        let mut snap = s.session.snapshot().unwrap().clone();
        snap.can_steer = true;
        snap.can_answer = true;
        snap.can_interrupt = true;
        snap.can_cut_to_send = true;
        s.apply(Event::Snapshot(snap));
        s.apply(Event::RunStarted {
            conversation: "room".into(),
            run: "r".into(),
            answers: None,
        });
        s.apply(Event::MessageSteered {
            conversation: "room".into(),
            run: "r".into(),
            message: "m".into(),
        });
        assert!(s.can_send_now());
        s.send_now();
        assert!(matches!(
            host.try_recv().unwrap().command,
            Command::Interrupt { .. }
        ));
        s.apply(Event::RunFinished {
            conversation: "room".into(),
            run: "r".into(),
            outcome: roomkit_tui::protocol::RunOutcome::Interrupted,
        });
        assert!(s.advance_send_now());
        assert!(matches!(
            host.try_recv().unwrap().command,
            Command::Answer { .. }
        ));
    }

    #[test]
    fn a_foreign_form_cannot_replace_credentials_or_expose_a_secret_default() {
        let (mut s, _host) = fixture();
        let form = FormSpec::new(
            "revision",
            "edit",
            "Connection",
            vec![
                FormField::new("address", "Address", FieldKind::Text).with_value("local"),
                FormField::new("key", "Key", FieldKind::Secret).with_value("never display"),
            ],
        );
        s.apply(Event::Form {
            conversation: "room".into(),
            form: form.clone(),
        });
        assert_eq!(s.dialogs.edits[0].text, "local");
        assert!(s.dialogs.edits[1].text.is_empty());
        s.dialogs.edits[0] = TextEdit::new("new address");
        s.apply(Event::Form {
            conversation: "other".into(),
            form,
        });
        assert_eq!(s.dialogs.edits[0].text, "new address");
        s.dialogs.dismiss();
        assert!(s.dialogs.edits.is_empty());
    }
}

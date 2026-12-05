use super::{Page, State};
use roomkit_tui::protocol::Command;

impl State {
    pub(crate) fn choose_argument(&mut self, index: usize) {
        if self.composer_choices().is_none() {
            return;
        }
        if let Some(command) = self.session.input_choice(index) {
            self.submit_command(command);
        } else if self.session.input_choices().is_none() && self.session.accept_completion_at(index)
        {
            self.edit.replace_text(self.session.draft());
        }
    }

    pub(super) fn submit_command(&mut self, command: Command) {
        let remember = !matches!(command, Command::SubmitImages { .. });
        if let Some(id) = self.send(command) {
            if remember {
                self.session.remember_input();
            }
            self.submitted = Some((id, self.edit.text.clone()));
            self.page = Page::Conversation;
        }
    }

    pub(crate) fn composer_choices(&self) -> Option<&roomkit_tui::CommandMenu> {
        if self.page != Page::Conversation
            || self.modal()
            || self.closing
            || self.submitted.is_some()
            || self.session.sends_after_interruption()
            || self.edit.focus != self.edit.text.len()
            || self.edit.anchor != self.edit.focus
            || self.edit.text != self.session.draft()
        {
            return None;
        }
        self.session
            .menu()
            .is_visible()
            .then(|| self.session.menu())
    }

    /// Send the open search's query once typing paused.
    pub(crate) fn request_search(&mut self) -> bool {
        let now = self.epoch.elapsed();
        self.client
            .as_ref()
            .is_some_and(|client| roomkit_tui::request_search(&mut self.session, client, now))
    }

    pub(super) fn request_choices(&mut self) -> bool {
        self.composer_choices().is_some()
            && self
                .client
                .as_ref()
                .is_some_and(|client| roomkit_tui::request_input_choices(&mut self.session, client))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roomkit_tui::{
        Host, SessionObserver, connection,
        protocol::{Actor, Choice, CommandSpec, Event, InputAction, Snapshot},
    };
    use rune::TextEdit;
    use std::num::NonZeroUsize;

    fn fixture() -> (State, Host) {
        let (client, host) = connection(NonZeroUsize::MIN);
        let mut s = State::connected(client, SessionObserver::default(), Default::default());
        let mut snap = Snapshot::new("room", "Project", Actor::new("agent", "Agent"));
        snap.commands.push(CommandSpec::new("message", "Message"));
        snap.input_actions
            .push(InputAction::new('@', "message", "Choose recipient").with_completion());
        s.apply(Event::Snapshot(snap));
        (s, host)
    }

    fn edit(s: &mut State, text: &str) {
        s.edit = TextEdit::new(text);
        s.sync_input();
    }

    #[test]
    fn selecting_a_session_executor_or_task_invokes_its_exact_address_once() {
        let addresses = ["peer:review", "executor:pool/mac/code", "task:abc"];
        for (index, address) in addresses.iter().enumerate() {
            let (mut s, host) = fixture();
            edit(&mut s, "@");
            assert!(s.request_choices());
            let lookup = host.try_recv().unwrap();
            assert_eq!(
                lookup.command,
                Command::CompleteInput {
                    name: "message".into()
                }
            );
            edit(&mut s, "@ReV");
            s.submit();
            assert!(!s.request_choices());
            assert!(
                host.try_recv().is_err(),
                "selection while loading must not dispatch"
            );
            s.apply(Event::InputChoices {
                conversation: "room".into(),
                request: lookup.id,
                choices: addresses
                    .iter()
                    .map(|a| Choice::new(*a, "Review"))
                    .collect(),
            });
            s.choose_argument(index);
            assert_eq!(
                host.try_recv().unwrap().command,
                Command::Invoke {
                    name: "message".into(),
                    arguments: (*address).into()
                }
            );
            s.choose_argument(index);
            assert!(host.try_recv().is_err());
        }
    }

    #[test]
    fn a_dismissed_or_superseded_lookup_cannot_open_a_recipient() {
        let (mut s, host) = fixture();
        edit(&mut s, "@first");
        assert!(s.request_choices());
        let first = host.try_recv().unwrap();
        s.session.menu_mut().dismiss();
        edit(&mut s, "");
        edit(&mut s, "@second");
        assert!(s.request_choices());
        let second = host.try_recv().unwrap();
        s.apply(Event::InputChoices {
            conversation: "room".into(),
            request: first.id,
            choices: vec![Choice::new("peer:first", "Second")],
        });
        assert!(s.composer_choices().unwrap().entries().is_empty());
        s.session.menu_mut().dismiss();
        s.apply(Event::InputChoices {
            conversation: "room".into(),
            request: second.id,
            choices: vec![Choice::new("peer:second", "Second")],
        });
        assert!(s.composer_choices().is_none());
        assert_eq!(s.edit.text, "@second");
        edit(&mut s, "@second hello");
        s.submit();
        assert_eq!(
            host.try_recv().unwrap().command,
            Command::Invoke {
                name: "message".into(),
                arguments: "second hello".into()
            }
        );
    }

    #[test]
    fn a_recipient_can_be_selected_at_the_right_edge_of_the_suggestions() {
        let (mut s, host) = fixture();
        edit(&mut s, "@");
        assert!(s.request_choices());
        let lookup = host.try_recv().unwrap();
        s.apply(Event::InputChoices {
            conversation: "room".into(),
            request: lookup.id,
            choices: (0..16)
                .map(|i| Choice::new(format!("peer:{i:02}"), format!("Recipient {i:02}")))
                .collect(),
        });
        let mut rt = rune::Runtime::new(
            s,
            |s, _| crate::composer::input::with_choices(rune::col().w_full(), s, &s.kit),
            (340., 390.),
            rune::Env::new(true, 1.),
        );
        for _ in 0..90 {
            rt.frame(1. / 60.);
        }
        let nodes = rt.elements();
        let row = nodes
            .iter()
            .find(|n| n.key.as_deref() == Some("composer-choices-0"))
            .unwrap()
            .target;
        let x = row[0] + row[2] - 3.;
        let y = row[1] + row[3] / 2.0;
        rt.pointer_move(x, y);
        rt.frame(1. / 60.);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1. / 60.);
        let value = host.try_recv().ok().map(|r| r.command);
        assert_eq!(
            value,
            Some(Command::Invoke {
                name: "message".into(),
                arguments: "peer:00".into()
            })
        );
    }
}

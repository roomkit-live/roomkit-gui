use super::State;

impl State {
    pub(crate) fn sync_input(&mut self) -> bool {
        if self.session.draft() == self.edit.text {
            return false;
        }
        self.session.keep_draft();
        if self.session.draft_is_literal() {
            self.session.set_message_draft(&self.edit.text);
        } else {
            self.session.set_draft(&self.edit.text);
        }
        true
    }

    pub(crate) fn can_send_now(&self) -> bool {
        if self.submitted.is_some()
            || self.modal()
            || self.closing
            || !self.session.is_executing()
            || !self
                .session
                .snapshot()
                .is_some_and(|s| s.can_cut_to_send && s.can_interrupt)
        {
            return false;
        }
        let text = self.edit.text.trim();
        let is_command = text.starts_with('/') && !self.session.draft_is_literal();
        (!text.is_empty() && !is_command && self.session.input_action().is_none())
            || !self.session.images().is_empty()
            || (text.is_empty() && self.session.handed_to_a_live_turn().is_some())
    }

    pub(crate) fn send_now(&mut self) {
        self.sync_input();
        if !self.can_send_now() {
            return;
        }
        if self.edit.text.len() > roomkit_tui::protocol::limits::MAX_TEXT_BYTES {
            self.session
                .report_error("Message exceeds the 64 KiB limit.");
            return;
        }
        match self.session.send_after_interruption() {
            Ok(()) => {
                self.advance_send_now();
            }
            Err(error) => self.session.report_error(error.to_string()),
        }
    }

    pub(super) fn advance_send_now(&mut self) -> bool {
        if self.modal() || self.closing {
            return false;
        }
        self.client.as_ref().is_some_and(|client| {
            roomkit_tui::send_waiting(&mut self.session, client, self.epoch.elapsed())
        })
    }
}

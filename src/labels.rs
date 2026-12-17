//! Words of the conversation workspace that a host supplies in its own language.
use roomkit_tui::{SessionError, protocol::RunStopReason};

/// Text of the conversation workspace, for a host that speaks to people in
/// another language. Each group defaults to English. The settings, command,
/// form and tool panels keep their English text.
#[derive(Clone, Copy, Default)]
pub struct InterfaceLabels {
    /// Writing and sending a message.
    pub composer: ComposerLabels,
    /// Voice controls.
    pub voice: VoiceLabels,
    /// Notices, the run status line and the transcript's own text.
    pub status: StatusLabels,
    /// The conversation list.
    pub history: HistoryListLabels,
    /// Images chosen, pasted or taken with the camera.
    pub attachments: AttachmentLabels,
}

/// Text of the composer and of the messages it sends.
#[derive(Clone, Copy)]
pub struct ComposerLabels {
    /// Accessible name of the message field.
    pub message: &'static str,
    /// Send button.
    pub send: &'static str,
    /// Help on the send button.
    pub send_help: &'static str,
    /// While a message waits for the current work to stop.
    pub waiting_to_send: &'static str,
    /// What Enter does while a turn runs.
    pub steer_hint: &'static str,
    /// Interrupt the running turn.
    pub interrupt: &'static str,
    /// Remove the last image of the draft, given how many it holds.
    pub remove_image: fn(usize) -> String,
    /// Interrupt the work and send the draft.
    pub send_now: &'static str,
    /// Interrupt the work and have the agent answer.
    pub answer_now: &'static str,
    /// Help on the two actions above.
    pub send_now_help: &'static str,
    /// Below a message handed to the running turn.
    pub handed: &'static str,
    /// Below a message the running turn read.
    pub read: &'static str,
    /// Below a message answered in a turn of its own.
    pub own_turn: &'static str,
    /// Below the default composer.
    pub note: &'static str,
    /// A message longer than the protocol carries.
    pub too_long: &'static str,
    /// Why the session refused a message, a command or an image; `None`
    /// keeps the English text.
    pub session_error: fn(&SessionError) -> Option<String>,
}

impl Default for ComposerLabels {
    fn default() -> Self {
        Self {
            message: "Message",
            send: "Send",
            send_help: "Send message (Enter)",
            waiting_to_send: "Waiting for the current work to stop · Esc to cancel",
            steer_hint: "Enter sends to the running turn at its next step.",
            interrupt: "Interrupt",
            remove_image: |count| format!("Remove image ({count})"),
            send_now: "Send now",
            answer_now: "Answer now",
            send_now_help: "Interrupt the current work and answer now (Ctrl+Enter or Ctrl+S)",
            handed: "Sent to the running turn · waiting for its next step",
            read: "Read by the running turn",
            own_turn: "Answered in its own turn",
            note: "AI can make mistakes.",
            too_long: "Message exceeds the 64 KiB limit.",
            session_error: |_| None,
        }
    }
}

/// Text of the voice controls. The host's `Mic ·` status labels are a
/// contract the controls read, and stay as they are.
#[derive(Clone, Copy)]
pub struct VoiceLabels {
    /// Start a call.
    pub start: &'static str,
    /// Help on the start button.
    pub start_help: &'static str,
    /// End the call.
    pub end: &'static str,
    /// Help on the end button, after the call's state.
    pub end_help: &'static str,
    /// Open the voice settings.
    pub settings: &'static str,
    /// Help on the settings button.
    pub settings_help: &'static str,
    /// While the call connects.
    pub connecting: &'static str,
    /// While the agent listens.
    pub listening: &'static str,
    /// While the person speaks.
    pub speaking: &'static str,
}

impl Default for VoiceLabels {
    fn default() -> Self {
        Self {
            start: "Start voice",
            start_help: "Start voice (Ctrl+G)",
            end: "End voice",
            end_help: "End voice (Ctrl+G)",
            settings: "Voice settings",
            settings_help: "Voice agent, microphone and speaker",
            connecting: "Connecting…",
            listening: "Listening",
            speaking: "You are speaking",
        }
    }
}

/// Text of notices, of the run status line and of the transcript.
#[derive(Clone, Copy)]
pub struct StatusLabels {
    /// Title of an error notice.
    pub error: &'static str,
    /// Title of any other notice.
    pub notice: &'static str,
    /// Dismiss a notice.
    pub dismiss: &'static str,
    /// While the first view of a conversation loads.
    pub opening: &'static str,
    /// Retained for hosts that construct the full label set. History now loads on scroll.
    pub earlier: &'static str,
    /// Scroll to the newest message.
    pub back_to_bottom: &'static str,
    /// After a copy.
    pub copied: &'static str,
    /// The clipboard refused a copy.
    pub copy_failed: &'static str,
    /// Copy a code block.
    pub copy_code: &'static str,
    /// Copy a shell command block.
    pub copy_command: &'static str,
    /// Copy a patch.
    pub copy_patch: &'static str,
    /// The system could not open a link.
    pub link_failed: &'static str,
    /// A link that cannot be opened.
    pub link_refused: &'static str,
    /// Heading of the close confirmation.
    pub close_title: &'static str,
    /// What closing does, unless the host says more.
    pub close_warning: &'static str,
    /// Keep the window open.
    pub keep_open: &'static str,
    /// Close the window.
    pub close_window: &'static str,
    /// Before the host starts a run.
    pub waiting_for_host: &'static str,
    /// While a tool runs, given its name.
    pub running: fn(&str) -> String,
    /// While a tool waits, given its name.
    pub waiting_to_run: fn(&str) -> String,
    /// While reasoning arrives.
    pub receiving_reasoning: &'static str,
    /// While an answer arrives.
    pub receiving_response: &'static str,
    /// While the agent has not written yet.
    pub waiting_for_output: &'static str,
    /// After a run without a known duration.
    pub elapsed_unknown: &'static str,
    /// An interrupt has been sent and the host has not yet confirmed the outcome.
    pub stopping: &'static str,
    /// The last run completed.
    pub completed: &'static str,
    /// The last run failed.
    pub failed: &'static str,
    /// The last run failed on the context limit.
    pub context_exceeded: &'static str,
    /// The last run was interrupted.
    pub interrupted: &'static str,
    /// The last run ended otherwise.
    pub finished: &'static str,
    /// Why the last run stopped short.
    pub stop_reason: fn(RunStopReason) -> &'static str,
    /// Open reasoning, before its duration is known.
    pub thinking: &'static str,
    /// Open reasoning, given its seconds so far.
    pub thinking_for: fn(f64) -> String,
    /// Ended reasoning, given its seconds.
    pub thought_for: fn(f64) -> String,
    /// Ended reasoning without a duration.
    pub reasoning: &'static str,
}

impl Default for StatusLabels {
    fn default() -> Self {
        Self {
            error: "Error",
            notice: "Notice",
            dismiss: "Dismiss notification",
            opening: "Opening conversation…",
            earlier: "Show earlier messages",
            back_to_bottom: "Back to bottom",
            copied: "Copied to clipboard",
            copy_failed: "Could not copy to the clipboard.",
            copy_code: "Copy code",
            copy_command: "Copy command",
            copy_patch: "Copy patch",
            link_failed: "Could not open the link. Use Copy Link to open it manually.",
            link_refused: "This link cannot be opened.",
            close_title: "Close this conversation?",
            close_warning: "Closing stops active work and discards unsent input.",
            keep_open: "Keep open",
            close_window: "Close window",
            waiting_for_host: "Waiting for the host",
            running: |tool| format!("Running {tool}"),
            waiting_to_run: |tool| format!("Waiting to run {tool}"),
            receiving_reasoning: "Receiving reasoning",
            receiving_response: "Receiving a response",
            waiting_for_output: "Waiting for the agent",
            elapsed_unknown: "elapsed unknown",
            stopping: "Stopping…",
            completed: "Execution completed",
            failed: "Execution failed",
            context_exceeded: "Context limit exceeded",
            interrupted: "Execution interrupted",
            finished: "Execution finished",
            stop_reason: RunStopReason::label,
            thinking: "Thinking…",
            thinking_for: |seconds| format!("Thinking · {seconds:.1}s"),
            thought_for: |seconds| format!("Thought for {seconds:.1}s"),
            reasoning: "Reasoning",
        }
    }
}

/// Text of the conversation list.
#[derive(Clone, Copy)]
pub struct HistoryListLabels {
    /// Heading of the list.
    pub title: &'static str,
    /// Reload the list.
    pub refresh: &'static str,
    /// Accessible name of the search field.
    pub search: &'static str,
    /// Placeholder of the search field.
    pub search_placeholder: &'static str,
    /// Leave the list for the conversation.
    pub back: &'static str,
    /// Heading of today's conversations.
    pub today: &'static str,
    /// Heading of yesterday's conversations.
    pub yesterday: &'static str,
    /// Short weekday names, Monday first.
    pub weekdays: [&'static str; 7],
    /// Short month names, January first.
    pub months: [&'static str; 12],
    /// An earlier day of this year, given its weekday, day and month names.
    pub this_year: fn(&str, i8, &str) -> String,
    /// A day of another year, given its day, month name and year.
    pub other_year: fn(i8, &str, i16) -> String,
    /// Heading of conversations without a date.
    pub undated: &'static str,
    /// A conversation without a title.
    pub untitled: &'static str,
    /// Mark on the open conversation.
    pub current: &'static str,
    /// Accessible mark on the open conversation.
    pub current_conversation: &'static str,
    /// While the list loads.
    pub loading: &'static str,
    /// The list is empty.
    pub empty: &'static str,
    /// What to do about an empty list.
    pub empty_help: &'static str,
    /// No conversation matches the search.
    pub no_matches: &'static str,
    /// What to do about a search without results.
    pub no_matches_help: &'static str,
    /// The list could not be read.
    pub unavailable: &'static str,
}

impl Default for HistoryListLabels {
    fn default() -> Self {
        Self {
            title: "Conversations",
            refresh: "Refresh conversations",
            search: "Search conversations",
            search_placeholder: "Search conversations…",
            back: "Back to conversation",
            today: "Today",
            yesterday: "Yesterday",
            weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
            months: [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
            this_year: |weekday, day, month| format!("{weekday}, {month} {day}"),
            other_year: |day, month, year| format!("{month} {day}, {year}"),
            undated: "Date unavailable",
            untitled: "Untitled conversation",
            current: "Current",
            current_conversation: "Current conversation",
            loading: "Loading conversations…",
            empty: "No conversations yet",
            empty_help: "Start a conversation and send a message. You can return to it here.",
            no_matches: "No matching conversations",
            no_matches_help: "Try a different search term or clear the search field.",
            unavailable: "Conversation history is unavailable.",
        }
    }
}

/// Text about images chosen, pasted or taken with the camera.
#[derive(Clone, Copy)]
pub struct AttachmentLabels {
    /// Attach an image, without a camera.
    pub attach: &'static str,
    /// Help on that button.
    pub attach_help: &'static str,
    /// The system file picker failed.
    pub picker_failed: &'static str,
    /// The chosen file could not be opened.
    pub unopenable: &'static str,
    /// The chosen file could not be read.
    pub unreadable: &'static str,
    /// Neither a PNG nor a JPEG.
    pub unsupported: &'static str,
    /// Not a readable image.
    pub invalid: &'static str,
    /// Too many bytes, even reduced.
    pub too_large: &'static str,
    /// Too many pixels to read.
    pub too_many_pixels: &'static str,
    /// The image could not be converted.
    pub unconvertible: &'static str,
    /// A pasted image over the limit.
    pub clipboard_too_large: &'static str,
    /// Reading stopped before the image arrived.
    pub stopped: &'static str,
    /// A photo that cannot be shown for review.
    pub preview_failed: &'static str,
    /// A camera frame that could not become a photo.
    pub photo_failed: &'static str,
    /// The camera stopped before a photo.
    pub capture_stopped: &'static str,
    /// The camera preview stopped.
    pub camera_stopped: &'static str,
}

impl Default for AttachmentLabels {
    fn default() -> Self {
        Self {
            attach: "Attach image",
            attach_help: "Attach a PNG or JPEG image",
            picker_failed: "Cannot open the image picker.",
            unopenable: "Cannot open the selected image.",
            unreadable: "Cannot read the image.",
            unsupported: "Choose a PNG or JPEG image.",
            invalid: "Invalid image.",
            too_large: "The image exceeds the attachment limit.",
            too_many_pixels: "The image exceeds the pixel limit.",
            unconvertible: "Cannot convert the image.",
            clipboard_too_large: "The clipboard image exceeds the attachment limit.",
            stopped: "Image loading stopped.",
            preview_failed: "Cannot preview this photo.",
            photo_failed: "Cannot prepare the photo.",
            capture_stopped: "Photo capture stopped.",
            camera_stopped: "Camera preview stopped.",
        }
    }
}

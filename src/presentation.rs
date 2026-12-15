//! Host-drawn elements plug into the same editor and navigation used by the built-in workspace.
use crate::{
    history, navigation,
    state::{Page, State},
};
use roomkit_tui::protocol::Snapshot;
use rune::El;

/// Optional destinations in the standard desktop workspace. All are on by default.
#[derive(Clone, Copy, Debug)]
pub struct NavigationOptions {
    /// Show the command catalogue in the sidebar and on the welcome page.
    pub commands: bool,
    /// Offer the settings menu and composer configuration controls.
    pub settings: bool,
    /// Offer the session details pane and its sidebar button.
    pub details: bool,
}

impl Default for NavigationOptions {
    fn default() -> Self {
        Self {
            commands: true,
            settings: true,
            details: true,
        }
    }
}

/// Content available to a host's empty conversation view.
pub struct WelcomeView {
    /// Available workspace width in logical pixels.
    pub width: f32,
    /// The connected composer, including completion, shortcuts and draft state.
    pub composer: El,
}

/// Connect host-rendered welcome cards to the current conversation.
pub struct WelcomeActions<'a> {
    pub(crate) state: &'a State,
    pub(crate) snapshot: &'a Snapshot,
}

impl WelcomeActions<'_> {
    /// Send the supplied literal message when activated in an empty conversation.
    /// An existing draft or staged image keeps ownership of the composer.
    pub fn starter(&self, message: &str, element: El) -> El {
        let room = self.snapshot.conversation.clone();
        let enabled = can_start(self.state, self.snapshot) && !message.trim().is_empty();
        let message = message.to_owned();
        element
            .role("button")
            .label(&message)
            .focusable(true)
            .disabled(!enabled)
            .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                if !enabled
                    || !s
                        .session
                        .snapshot()
                        .is_some_and(|snap| snap.conversation == room && can_start(s, snap))
                {
                    return;
                }
                s.edit = rune::TextEdit::new(&message);
                s.session.set_message_draft(&message);
                s.submit();
                tx.focus_when_shown("composer", false);
            })
    }
}

fn can_start(s: &State, snap: &Snapshot) -> bool {
    s.page == Page::Conversation
        && !s.navigation_locked()
        && !s.working()
        && snap.items.is_empty()
        && s.edit.text.is_empty()
        && s.session.images().is_empty()
        && s.image_pick.is_none()
        && !s.image_menu
        && !s.session.sends_after_interruption()
}

/// Controls supplied to a host's message composer.
pub struct ComposerView {
    /// Native multiline editor with the session's keyboard and paste handling.
    pub editor: El,
    /// Accessible submit button, enabled when the editor can send.
    pub send: El,
    /// Native file picker when the active agent accepts images.
    pub attach_image: Option<El>,
    /// Whether text or attachments are ready to submit.
    pub has_input: bool,
    /// Voice controls when the host offers the voice command.
    pub voice: Option<El>,
}

/// Built-in navigation available to a custom sidebar.
#[derive(Clone, Copy)]
pub enum SidebarAction {
    /// Switch a custom sidebar between labels and icons at the current window size.
    ToggleWidth,
    /// Start a new conversation using the host's new command.
    New,
    /// Return to the active conversation.
    Conversation,
    /// Toggle the searchable conversation catalogue.
    History,
}

/// Bind custom sidebar elements to the active room's navigation and focus behavior.
pub struct SidebarView<'a> {
    pub(crate) state: &'a State,
    pub(crate) snapshot: &'a Snapshot,
    pub(crate) window_width: f32,
    /// Use icons without visible labels when the available width is limited.
    pub compact: bool,
    /// Horizontal inset occupied by native titlebar buttons, or zero.
    pub titlebar_inset: f32,
}

impl SidebarView<'_> {
    /// Bind an additional shortcut that replaces this menu with the project tree.
    /// The window already supplies a Menu / Files switch above custom navigation.
    pub fn files_button(&self, label: &str, element: El) -> Option<El> {
        self.state.files.as_ref()?;
        Some(
            element
                .role("button")
                .label(label)
                .help(label)
                .focusable(true)
                .disabled(self.state.navigation_locked())
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                    crate::files::toggle(s, tx, true)
                }),
        )
    }

    /// Whether the history page is being shown.
    pub fn showing_history(&self) -> bool {
        self.state.page == Page::History
    }

    /// Set the accessible button name and wire an element to an available action.
    pub fn button(&self, action: SidebarAction, label: &str, element: El) -> El {
        let s = self.state;
        let room = self.snapshot.conversation.clone();
        let enabled = match action {
            SidebarAction::ToggleWidth => true,
            SidebarAction::New => {
                s.can_switch() && self.snapshot.commands.iter().any(|c| c.name == "new")
            }
            SidebarAction::History => history::offered(s, self.snapshot),
            SidebarAction::Conversation => true,
        };
        let width = self.window_width;
        element
            .role("button")
            .label(label)
            .help(label)
            .focusable(true)
            .disabled(!enabled || s.navigation_locked())
            .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                if s.navigation_locked()
                    || !s
                        .session
                        .snapshot()
                        .is_some_and(|snap| snap.conversation == room)
                {
                    return;
                }
                match action {
                    SidebarAction::ToggleWidth => {
                        if let Some(bar) = &mut s.presentation.sidebar {
                            bar.toggle(width);
                        }
                    }
                    SidebarAction::New if s.can_switch() => {
                        navigation::open_host_page(s, &room, "new");
                    }
                    SidebarAction::New => {}
                    SidebarAction::History => navigation::toggle_history(s, tx),
                    SidebarAction::Conversation => navigation::show_conversation(s, tx),
                }
            })
    }
}

pub(crate) struct Sidebar {
    pub width: f32,
    pub render: fn(SidebarView<'_>) -> El,
    pub(crate) compact_wide: bool,
    pub(crate) compact_narrow: bool,
}

impl Sidebar {
    pub fn width(&self, window_width: f32, inset: f32) -> f32 {
        let preferred = self.width.clamp(120., 360.);
        if self.compact(window_width) {
            60.0_f32.max(inset + 8.)
        } else {
            preferred.max(inset + 8.)
        }
    }

    pub fn compact(&self, window_width: f32) -> bool {
        if self.narrow(window_width) {
            self.compact_narrow
        } else {
            self.compact_wide
        }
    }

    fn narrow(&self, window_width: f32) -> bool {
        window_width < self.width.clamp(120., 360.) + 420.
    }

    fn toggle(&mut self, window_width: f32) {
        let compact = if self.narrow(window_width) {
            &mut self.compact_narrow
        } else {
            &mut self.compact_wide
        };
        *compact = !*compact;
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Composer {
    pub placeholder: &'static str,
    pub render: fn(ComposerView) -> El,
}

#[derive(Default)]
pub(crate) struct Presentation {
    pub permission_review: Option<crate::PermissionReviewer>,
    pub photo: Option<crate::photo::Source>,
    pub image_labels: crate::ImagePreviewLabels,
    pub light: bool,
    pub typography: Option<crate::Typography>,
    pub navigation: NavigationOptions,
    pub welcome: Option<Box<WelcomeRenderer>>,
    pub sidebar: Option<Sidebar>,
    pub composer: Option<Composer>,
}

type WelcomeRenderer = dyn Fn(WelcomeView, WelcomeActions<'_>) -> El;

#[cfg(test)]
mod tests {
    #[test]
    fn toggling_a_custom_sidebar_preserves_its_responsive_layout() {
        let workspace = crate::Workspace::default().with_sidebar(210., |_| rune::el());
        let mut bar = workspace.presentation.sidebar.unwrap();
        assert_eq!(bar.width(960., 0.), 210.);
        assert!(bar.compact(600.));
        bar.toggle(960.);
        assert_eq!(bar.width(960., 0.), 60.);
        bar.toggle(600.);
        assert!(!bar.compact(600.));
        assert!(bar.compact(960.));
        bar.toggle(960.);
        assert_eq!(bar.width(960., 0.), 210.);
    }
}

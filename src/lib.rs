//! Native conversation frontend for applications using the RoomKit view protocol.

mod cards;
mod composer;
mod copy;
mod decisions;
mod dialogs;
mod files;
mod forms;
mod history;
mod image_picker;
mod labels;
mod menus;
mod model_library;
mod navigation;
mod notification;
mod permission;
mod photo;
mod presentation;
mod processes;
mod questions;
mod removal;
mod settings;
mod sidebar;
mod state;
mod theme;
mod transcript;
mod typography;
mod view;
mod voice;
mod welcome;

pub use history::{HistoryActionLabels, HistoryLoader, HistoryRename};
pub use labels::{
    AttachmentLabels, ComposerLabels, HistoryListLabels, InterfaceLabels, StatusLabels, VoiceLabels,
};
pub use menus::{ChoiceRole, ChoiceStyler, ProfileAction, ProfileActions, ProfileEditor};
pub use permission::{PermissionReview, PermissionReviewer};
pub use photo::PhotoLabels;
pub use presentation::{
    ComposerView, NavigationOptions, SidebarAction, SidebarView, WelcomeActions, WelcomeView,
};
pub use removal::{HistoryRemoval, RemovalTicket};
use roomkit_tui::{Client, SessionObserver};
pub use rune;
pub use rune::set_app_id;
use rune::{App, AppSpec, CloseResponse, QuitResponse, Tx};
pub use rune_kit;
use state::State;
use std::io;
pub use transcript::images::viewer::ImagePreviewLabels;
pub use typography::Typography;

/// Notices for Rune's bundled fonts. Hosts replacing the Settings menu can
/// include this text in their own third-party notices.
pub const FONT_LICENSES: &str = include_str!("../assets/font-licenses.txt");

/// Application-defined tool presentations, indexed by the host's tool names.
pub type ToolPresentations =
    std::collections::BTreeMap<&'static str, Box<dyn roomkit_tui::render::ToolRenderer>>;

/// Run the window on the main thread while the application services its host endpoint.
/// Closing disconnects the client and returns control to the application.
pub fn run(
    title: &'static str,
    client: Client,
    observer: SessionObserver,
    tools: ToolPresentations,
) -> io::Result<()> {
    Workspace::default().run(title, client, observer, tools)
}

/// Run a window with a searchable project history. The host lists readable
/// alternatives asynchronously; only a user selection invokes `resume`.
pub fn run_with_history(
    title: &'static str,
    client: Client,
    observer: SessionObserver,
    tools: ToolPresentations,
    history: HistoryLoader,
) -> io::Result<()> {
    Workspace::default()
        .with_history(history)
        .run(title, client, observer, tools)
}

/// Open a window with searchable history and confirmed permanent deletion.
pub fn run_with_workspace(
    title: &'static str,
    client: Client,
    observer: SessionObserver,
    tools: ToolPresentations,
    history: HistoryLoader,
    remove: HistoryRemoval,
) -> io::Result<()> {
    Workspace::new(history, remove).run(title, client, observer, tools)
}

/// Host integrations for a desktop workspace.
#[derive(Default)]
pub struct Workspace {
    app_icon: Option<&'static [u8]>,
    history: Option<HistoryLoader>,
    conversation_tabs: bool,
    remove: Option<HistoryRemoval>,
    rename: Option<HistoryRename>,
    history_labels: HistoryActionLabels,
    labels: InterfaceLabels,
    presentation: presentation::Presentation,
    file_root: Option<std::path::PathBuf>,
    menu_on_startup: bool,
    file_actions: bool,
    file_link: Option<files::Link>,
    file_updates: Option<files::Updates>,
    folder_field: Option<(&'static str, &'static str)>,
    removal_note: Option<&'static str>,
    choices: Option<ChoiceStyler>,
    editor: Option<ProfileEditor>,
    actions: Option<ProfileActions>,
    model_search: Option<fn(&str) -> String>,
    task_rooms: bool,
    agent_tools: Vec<(&'static str, &'static str, &'static str)>,
    italic: Option<fn(&roomkit_tui::protocol::Message) -> bool>,
}

impl Workspace {
    /// Share the left sidebar between navigation and a local project tree.
    /// By default the tree only opens previews beside the conversation.
    /// Only supply a directory the user may browse, including hidden files. The root is
    /// opened once at startup. Listing and reading happen off the UI thread.
    /// File contents stay local and are never attached to a conversation.
    #[must_use]
    pub fn with_file_explorer(mut self, root: impl Into<std::path::PathBuf>) -> Self {
        self.file_root = Some(root.into());
        self
    }

    /// Start the sidebar on Menu when a file explorer is configured.
    /// Users can still select Files or press Cmd/Ctrl+Shift+E.
    #[must_use]
    pub fn with_menu_on_startup(mut self) -> Self {
        self.menu_on_startup = true;
        self
    }

    /// Open a project-relative file from a clicked host sidebar or panel action.
    /// The callback maps a command and its argument to a path, or returns none
    /// to let the host handle the action normally.
    #[must_use]
    pub fn with_file_links(mut self, link: fn(&str, &str) -> Option<String>) -> Self {
        self.file_link = Some(link);
        self
    }

    /// Poll a nonblocking source of changed project paths. An empty batch marks
    /// all previews stale. Return none while there are no new changes.
    #[must_use]
    pub fn with_file_updates(
        mut self,
        poll: impl FnMut() -> Option<Vec<String>> + 'static,
    ) -> Self {
        self.file_updates = Some(Box::new(poll));
        self
    }

    /// Allow the user to create empty files, rename files in place and permanently
    /// delete individual files after confirmation in the configured explorer.
    /// Only enable this for a project the user is authorized to modify.
    /// This has no effect without [`Self::with_file_explorer`].
    #[must_use]
    pub fn with_file_actions(mut self) -> Self {
        self.file_actions = true;
        self
    }

    /// Localize the shared attachment viewer and its native Save As dialog.
    pub fn with_image_preview_labels(mut self, labels: ImagePreviewLabels) -> Self {
        self.presentation.image_labels = labels;
        self
    }

    /// Supply the catalogue and its confirmed deletion handler.
    pub fn new(history: HistoryLoader, remove: HistoryRemoval) -> Self {
        Self {
            remove: Some(remove),
            ..Self::default().with_history(history)
        }
    }

    /// Word the conversation workspace in the host's language: the composer,
    /// voice controls, notices, run status, conversation list and image
    /// errors. Defaults are English.
    #[must_use]
    pub fn with_interface_labels(mut self, labels: InterfaceLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Set the host's labels for conversation editing and deletion.
    pub fn with_history_action_labels(mut self, labels: HistoryActionLabels) -> Self {
        self.history_labels = labels;
        self
    }

    /// Show a rename control on catalogue rows and save titles through the host.
    pub fn with_history_rename(mut self, rename: HistoryRename) -> Self {
        self.rename = Some(rename);
        self
    }

    /// Enable the host's searchable catalogue independently of deletion.
    pub fn with_history(mut self, history: HistoryLoader) -> Self {
        self.history = Some(history);
        self
    }

    /// Choose which built-in navigation controls are visible.
    pub fn with_navigation(mut self, options: NavigationOptions) -> Self {
        self.presentation.navigation = options;
        self
    }

    /// Apply the host's text styles to this window and its built-in controls.
    pub fn with_typography(mut self, typography: Typography) -> Self {
        self.presentation.typography = Some(typography);
        self
    }

    /// Use the host's icon for the running application. Square PNGs work on all desktops.
    pub fn with_app_icon(mut self, icon: &'static [u8]) -> Self {
        self.app_icon = Some(icon);
        self
    }

    /// Use a light window and matching RoomKit controls.
    pub fn with_light_theme(mut self) -> Self {
        self.presentation.light = true;
        self
    }

    /// Add a camera choice beside the native file picker. The worker returns one JPEG or PNG.
    /// Stop using the camera when the cancellation channel disconnects.
    pub fn with_photo_capture(
        mut self,
        labels: PhotoLabels,
        capture: impl Fn(&std::sync::mpsc::Receiver<()>) -> Result<Vec<u8>, String>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.presentation.photo = Some(photo::Source {
            labels,
            kind: photo::SourceKind::Still(std::sync::Arc::new(capture)),
        });
        self
    }

    /// Open a modal camera window. The producer publishes local preview frames until
    /// the cancellation channel disconnects. The shutter freezes the current frame.
    pub fn with_camera_viewfinder(
        mut self,
        labels: PhotoLabels,
        shutter_label: &'static str,
        hint: &'static str,
        stream: impl Fn(&std::sync::mpsc::Receiver<()>, rune::Pixels) -> Result<(), String>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.presentation.photo = Some(photo::Source {
            labels,
            kind: photo::SourceKind::Viewfinder {
                stream: std::sync::Arc::new(stream),
                shutter_label,
                hint,
            },
        });
        self
    }

    /// Render the empty conversation using the shared message composer.
    pub fn with_welcome(self, render: impl Fn(WelcomeView) -> rune::El + 'static) -> Self {
        self.with_welcome_actions(move |view, _| render(view))
    }

    /// Render an empty conversation with host-defined conversation starters.
    pub fn with_welcome_actions(
        mut self,
        render: impl Fn(WelcomeView, WelcomeActions<'_>) -> rune::El + 'static,
    ) -> Self {
        self.presentation.welcome = Some(Box::new(render));
        self
    }

    /// Show a tab above the conversation for each visited history entry.
    /// Requires a history loader and a host offering `resume` by conversation ID.
    /// Only the selected conversation is attached. Closing a tab leaves its
    /// history intact. Open tabs live for the lifetime of the window.
    pub fn with_conversation_tabs(mut self) -> Self {
        self.conversation_tabs = true;
        self
    }

    /// Supply the sidebar and its preferred width. Narrow windows use an icon rail.
    pub fn with_sidebar(mut self, width: f32, render: fn(SidebarView<'_>) -> rune::El) -> Self {
        self.presentation.sidebar = Some(presentation::Sidebar {
            width,
            render,
            compact_wide: false,
            compact_narrow: true,
        });
        self
    }

    /// Arrange the native editor and send control on the welcome page and in conversations.
    pub fn with_composer(
        mut self,
        placeholder: &'static str,
        render: fn(ComposerView) -> rune::El,
    ) -> Self {
        self.presentation.composer = Some(presentation::Composer {
            placeholder,
            render,
        });
        self
    }

    /// Offer the native directory picker alongside this host form's text field.
    pub fn with_folder_field(mut self, command: &'static str, field: &'static str) -> Self {
        self.folder_field = Some((command, field));
        self
    }

    /// Explain which additional application-owned files a deletion will remove.
    pub fn with_removal_note(mut self, note: &'static str) -> Self {
        self.removal_note = Some(note);
        self
    }

    /// Split a host's approval text into labeled sections for the desktop.
    /// Return None to display the complete unstructured request.
    #[must_use]
    pub fn with_permission_review(mut self, review: PermissionReviewer) -> Self {
        self.presentation.permission_review = Some(review);
        self
    }

    /// Describe the presentation of host-defined menu actions.
    pub fn with_choice_roles(mut self, roles: ChoiceStyler) -> Self {
        self.choices = Some(roles);
        self
    }

    /// Present the host's `tasks` panel as a live room list and its sidebar `back` action in the header.
    pub fn with_task_rooms(mut self) -> Self {
        self.task_rooms = true;
        self
    }

    /// Open a configured profile's editor directly from its catalogue entry.
    /// The entry's original action remains available in its More actions button.
    pub fn with_profile_editor(mut self, editor: ProfileEditor) -> Self {
        self.editor = Some(editor);
        self
    }

    /// Replace the intermediate profile action menu with individual catalogue buttons.
    pub fn with_profile_actions(mut self, actions: ProfileActions) -> Self {
        self.actions = Some(actions);
        self
    }

    /// Enable model lookup within agent forms. The callback maps a form ID to its host search ID.
    pub fn with_agent_model_search(mut self, search: fn(&str) -> String) -> Self {
        self.model_search = Some(search);
        self
    }

    /// Enable the agent profile editor with the host's ordered (section, tool ID, display name) catalogue.
    pub fn with_agent_tools(
        mut self,
        tools: impl IntoIterator<Item = (&'static str, &'static str, &'static str)>,
    ) -> Self {
        self.agent_tools = tools.into_iter().collect();
        self
    }

    /// Identify messages the host presents in italics, such as inter-session correspondence.
    pub fn with_italic_messages(
        mut self,
        predicate: fn(&roomkit_tui::protocol::Message) -> bool,
    ) -> Self {
        self.italic = Some(predicate);
        self
    }

    /// Run the native window on the main thread.
    pub fn run(
        mut self,
        title: &'static str,
        client: Client,
        observer: SessionObserver,
        tools: ToolPresentations,
    ) -> io::Result<()> {
        #[cfg(target_os = "macos")]
        let app_icon = include_bytes!("../assets/roomkit-dock.svg").as_slice();
        #[cfg(not(target_os = "macos"))]
        let app_icon = include_bytes!("../assets/roomkit-mark-512.png").as_slice();
        let files = files::Explorer::from_workspace(&mut self)?;
        rune::set_app_icon(self.app_icon.unwrap_or(app_icon)).map_err(io::Error::other)?;
        run_window(
            title,
            client,
            observer,
            tools,
            self.presentation.light,
            move |s| {
                s.files = files;
                s.history = self.history.map(history::History::new);
                if let Some(history) = &mut s.history {
                    history.unavailable = self.labels.history.unavailable;
                    history.tabs = self.conversation_tabs.then(Default::default);
                }
                s.presentation = self.presentation;
                s.folder_field = self.folder_field;
                s.removal_note = self.removal_note;
                s.history_labels = self.history_labels;
                s.labels = self.labels;
                s.prepare_removal = self.remove;
                s.renaming = self.rename.map(history::rename::Renaming::new);
                s.choice_roles = self.choices;
                s.profile_editor = self.editor;
                s.profile_actions = self.actions;
                s.model_search = self.model_search;
                s.task_rooms = self.task_rooms;
                s.agent_tools = self.agent_tools;
                s.italic_messages = self.italic;
            },
        )
    }
}

fn run_window(
    title: &'static str,
    client: Client,
    observer: SessionObserver,
    tools: ToolPresentations,
    light: bool,
    configure: impl FnOnce(&mut State) + 'static,
) -> io::Result<()> {
    // The application owns the engine and must be able to close it after the window returns.
    rune::orderly_exit();
    let spec = AppSpec {
        setup: Some(|s: &mut State, wake| {
            s.load_images(std::sync::Arc::new(rune::ImageCache::new(wake)))
        }),
        poll: Some(State::poll),
        ..AppSpec::new(title, (1180.0, 800.0), State::default, view::window)
    };
    // On macOS, Rune's native Metal surface can wait on a GPU fence on the event
    // thread while on-device inference is running. Use wgpu's Metal presenter.
    App::new(spec)
        .gpu_backend(rune::GpuBackend::Wgpu)
        .color_scheme(if light {
            rune::ColorScheme::Light
        } else {
            rune::ColorScheme::Dark
        })
        .args([])
        .init(move || {
            let mut state = State::connected(client, observer, tools);
            state.rail = navigation::Rail::load();
            state.app_title = title;
            configure(&mut state);
            state.kit = theme::with_theme(light, state.presentation.typography, theme::kit);
            state
        })
        .on_close_request(|s, _: &mut Tx| {
            if s.confirm_close() {
                CloseResponse::Defer
            } else {
                CloseResponse::Close
            }
        })
        .on_quit_request(|s, _: &mut Tx| {
            if s.confirm_close() {
                QuitResponse::Defer
            } else {
                QuitResponse::Quit
            }
        })
        .try_run()
        .map_err(io::Error::other)
}

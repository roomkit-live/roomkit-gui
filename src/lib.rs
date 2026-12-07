//! Native conversation frontend for applications using the RoomKit view protocol.

mod cards;
mod composer;
mod copy;
mod dialogs;
mod forms;
mod history;
mod menus;
mod model_library;
mod navigation;
mod notification;
mod processes;
mod questions;
mod removal;
mod settings;
mod sidebar;
mod state;
mod theme;
mod transcript;
mod view;
mod voice;
mod welcome;

pub use history::HistoryLoader;
pub use menus::{ChoiceRole, ChoiceStyler, ProfileAction, ProfileActions, ProfileEditor};
pub use removal::{HistoryRemoval, RemovalTicket};
use roomkit_tui::{Client, SessionObserver};
pub use rune::set_app_id;
use rune::{App, AppSpec, CloseResponse, QuitResponse, Tx};
use state::State;
use std::io;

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
    run_window(title, client, observer, tools, |_| {})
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
    run_window(title, client, observer, tools, move |s| {
        s.history = Some(history::History::new(history))
    })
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
pub struct Workspace {
    history: HistoryLoader,
    remove: HistoryRemoval,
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
    /// Supply the catalogue and its confirmed deletion handler.
    pub fn new(history: HistoryLoader, remove: HistoryRemoval) -> Self {
        Self {
            history,
            remove,
            folder_field: None,
            removal_note: None,
            choices: None,
            editor: None,
            actions: None,
            model_search: None,
            task_rooms: false,
            agent_tools: Vec::new(),
            italic: None,
        }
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
        self,
        title: &'static str,
        client: Client,
        observer: SessionObserver,
        tools: ToolPresentations,
    ) -> io::Result<()> {
        run_window(title, client, observer, tools, move |s| {
            s.history = Some(history::History::new(self.history));
            s.folder_field = self.folder_field;
            s.removal_note = self.removal_note;
            s.prepare_removal = Some(self.remove);
            s.choice_roles = self.choices;
            s.profile_editor = self.editor;
            s.profile_actions = self.actions;
            s.model_search = self.model_search;
            s.task_rooms = self.task_rooms;
            s.agent_tools = self.agent_tools;
            s.italic_messages = self.italic;
        })
    }
}

fn run_window(
    title: &'static str,
    client: Client,
    observer: SessionObserver,
    tools: ToolPresentations,
    configure: impl FnOnce(&mut State) + 'static,
) -> io::Result<()> {
    // The application owns the engine and must be able to close it after the window returns.
    rune::orderly_exit();
    #[cfg(target_os = "macos")]
    let app_icon = include_bytes!("../assets/roomkit-dock.svg").as_slice();
    #[cfg(not(target_os = "macos"))]
    let app_icon = include_bytes!("../assets/roomkit-mark-512.png").as_slice();
    rune::set_app_icon(app_icon).map_err(io::Error::other)?;
    let spec = AppSpec {
        setup: Some(|s: &mut State, wake| {
            s.brand = Some(theme::Brand::load(&rune::ImageCache::new(wake)))
        }),
        poll: Some(State::poll),
        ..AppSpec::new(title, (1180.0, 800.0), State::default, view::window)
    };
    // On macOS, Rune's native Metal surface can wait on a GPU fence on the event
    // thread while on-device inference is running. Use wgpu's Metal presenter.
    App::new(spec)
        .gpu_backend(rune::GpuBackend::Wgpu)
        .color_scheme(rune::ColorScheme::Dark)
        .args([])
        .init(move || {
            let mut state = State::connected(client, observer, tools);
            state.rail = navigation::Rail::load();
            state.app_title = title;
            configure(&mut state);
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

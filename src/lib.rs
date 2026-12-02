//! Native conversation frontend for applications using the RoomKit view protocol.

mod cards;
mod composer;
mod dialogs;
mod forms;
mod history;
mod menus;
mod navigation;
mod questions;
mod recipients;
mod removal;
mod sidebar;
mod state;
mod theme;
mod transcript;
mod view;
mod welcome;

pub use history::HistoryLoader;
pub use menus::{ChoiceRole, ChoiceStyler};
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
    run_window(title, client, observer, tools, None, None, None)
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
    run_window(title, client, observer, tools, Some(history), None, None)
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
    choices: Option<ChoiceStyler>,
}

impl Workspace {
    /// Supply the catalogue and its confirmed deletion handler.
    pub fn new(history: HistoryLoader, remove: HistoryRemoval) -> Self {
        Self {
            history,
            remove,
            choices: None,
        }
    }

    /// Describe the presentation of host-defined menu actions.
    pub fn with_choice_roles(mut self, roles: ChoiceStyler) -> Self {
        self.choices = Some(roles);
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
        run_window(
            title,
            client,
            observer,
            tools,
            Some(self.history),
            Some(self.remove),
            self.choices,
        )
    }
}

fn run_window(
    title: &'static str,
    client: Client,
    observer: SessionObserver,
    tools: ToolPresentations,
    history: Option<HistoryLoader>,
    remove: Option<HistoryRemoval>,
    roles: Option<ChoiceStyler>,
) -> io::Result<()> {
    // The application owns the engine and must be able to close it after the window returns.
    rune::orderly_exit();
    rune::set_app_icon(include_bytes!("../assets/roomkit-mark-512.png").as_slice())
        .map_err(io::Error::other)?;
    let spec = AppSpec {
        setup: Some(|s: &mut State, wake| {
            s.brand = Some(theme::Brand::load(&rune::ImageCache::new(wake)))
        }),
        poll: Some(State::poll),
        ..AppSpec::new(title, (1024.0, 740.0), State::default, view::window)
    };
    App::new(spec)
        .color_scheme(rune::ColorScheme::Dark)
        .args([])
        .init(move || {
            let mut state = State::connected(client, observer, tools);
            state.app_title = title;
            state.prepare_removal = remove;
            state.choice_roles = roles;
            state.history = history.map(history::History::new);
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

//! Native conversation frontend for applications using the RoomKit view protocol.

mod cards;
mod composer;
mod dialogs;
mod forms;
mod navigation;
mod questions;
mod sidebar;
mod state;
mod theme;
mod transcript;
mod view;

use roomkit_tui::{Client, SessionObserver};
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
    // The application owns the engine and must be able to close it after the window returns.
    rune::orderly_exit();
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
        .init(move || State::connected(client, observer, tools))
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

//! Try Files without an engine or credentials with `cargo run --example files -- .`.
use roomkit_tui::{
    SessionObserver, connection,
    protocol::{Actor, Event, Item, Message, Snapshot},
};
use std::{io, num::NonZeroUsize, path::PathBuf, time::Duration};

fn main() -> io::Result<()> {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .canonicalize()?;
    let (client, host) = connection(NonZeroUsize::MIN);
    let mut snapshot = Snapshot::new("example", "Project files", Actor::new("guide", "Guide"));
    snapshot.items.push(Item::Message(Message::new(
        "hello",
        "guide",
        "Open a file on the left to preview it here on the right. Use **…** for file actions. This local demo changes real files.",
    )));
    host.try_send(Event::Snapshot(snapshot)).unwrap();
    std::thread::spawn(move || {
        while let Ok(request) = host.recv_timeout(Duration::MAX) {
            let reply = Event::Reply {
                request: request.id,
                error: Some("This example has no connected agent.".into()),
            };
            if host.try_send(reply).is_err() {
                break;
            }
        }
    });
    roomkit_gui::Workspace::default()
        .with_file_explorer(root)
        .with_file_actions()
        .run(
            "RoomKit Files",
            client,
            SessionObserver::default(),
            Default::default(),
        )
}

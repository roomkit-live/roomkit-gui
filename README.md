# RoomKit GUI

A native Rust conversation window for RoomKit applications, built with Rune.
The application owns its engine, storage, providers, tools and permissions.
The window receives a bounded in-process client and uses the same session
projection and command protocol as roomkit-tui.

RoomKit Code embeds this library in its desktop edition. Build the application
there with `make gui` and launch it with `--gui`. Closing the window returns
control to the host so it can finish its work and release the conversation.

## Window controls

- Enter sends the draft. Shift+Enter adds a line. Paste a clipboard image to attach it.
- Commands opens the host's command catalogue. Each entry fills the composer for editing.
- A tool call expands to show output using the application's own presentation.
- Permission prompts show the proposed arguments. Allow and Deny apply only to the displayed request.
- The host can open forms, choice lists, questions and panels. Details shows its sidebar.

## Development

Use the toolchain pinned in `rust-toolchain.toml`. Cargo fetches immutable
revisions of Rune and roomkit-tui. The consuming workspace needs the Rune
platform overrides listed in this manifest. On Linux, use a Wayland or X11
display and a working graphics driver to run the native window.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

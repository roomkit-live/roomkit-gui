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
- The RoomKit navigation rail opens session history, agents and providers when the host offers them. It collapses to icons in a narrow window.
- The mode button shows the available interaction modes and their descriptions. Choosing one requests the change from the host.
- Commands opens a searchable catalogue of host commands. Each entry fills the composer for editing.
- A tool call expands to show output using the application's own presentation.
- Permission prompts show the proposed arguments. Allow and Deny apply only to the displayed request.
- Choice lists filter by label or description. Each row opens with a click or a keyboard activation. Forms group each field with its help and keep Save and Close visible while scrolling. Details opens the host sidebar.

The embedded SVGs and palette come from [RoomKit media](https://github.com/roomkit-live/roomkit-media). The original artwork license is in [assets/LICENSE](assets/LICENSE).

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


The pinned Linux stack currently carries four RustSec maintenance advisories.
Wayland title rendering pulls in `ttf-parser` (RUSTSEC-2026-0192). Native
D-Bus and accessibility integrations use the standalone `zbus_names`,
`zvariant` and `zvariant_derive` crates (RUSTSEC-2026-0371, 0370 and 0372).
The latter moved into zbus 6. Track these dependencies when updating Rune.

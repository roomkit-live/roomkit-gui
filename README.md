# RoomKit GUI

A native Rust conversation window for RoomKit applications, built with Rune.
The application owns its engine, storage, providers, tools and permissions.
The window receives a bounded in-process client and uses the same session
projection and command protocol as roomkit-tui.

RoomKit Code embeds this library in its desktop edition. Build the application
there with `make gui` and launch it with `--gui`. Closing the window returns
control to the host so it can finish its work and release the conversation.

## Window controls

- An empty conversation opens with the RoomKit wordmark, the host's application caption and a centered message field. Its footer opens the available mode, agent, model, effort and command menus. Sending the first message opens the transcript.
- Enter sends the draft. Shift+Enter adds a line. Paste a clipboard image to attach it.
- The navigation rail includes a scrollable conversation list when the host supplies a catalogue through `run_with_history`. Search by title, session ID or preview, or start a new conversation. Text drafts stay with their conversation while the window is open. In a narrow window, the Conversations button opens the list. Agents and providers are available when the host offers them.
- Selecting a conversation preserves its position and the search. Hosts using `run_with_workspace` also supply one-shot deletion tickets. Cancelling drops the ticket. Confirming deletion of the displayed conversation first attaches a blank one using `new fresh`.
- Model and Effort open the selectors advertised by the host. The activity indicator above the composer counts elapsed time from the observed start of the active run.
- Hosts can use `Workspace::with_choice_roles` to distinguish configured profiles, creation, selection and deletion in their menus. Catalogues use the available workspace with as many columns as fit. Smaller windows use one column and keep search and creation within reach. The navigation rail can open another catalogue or conversation directly. A form with unsaved edits stays open until Save or Close. Unclassified catalogues use the standard picker.
- The mode button shows the available interaction modes and their descriptions. Choosing one requests the change from the host.
- Commands opens a searchable catalogue of host commands. Each entry fills the composer for editing.
- Your messages appear in boxes. Agent replies appear directly in the transcript. Reasoning appears in smaller italic text. Consecutive tool calls from the same actor and run share an activity row with the current intention and a short output preview. Expand it to inspect each call, its outcome and its styled output.
- Permission prompts show the proposed arguments. Allow and Deny apply only to the displayed request.
- Choice lists filter by label or description. Each row opens with a click or a keyboard activation. Forms group each field with its help and keep Save and Close visible while scrolling. Details opens a scrollable inspector with model settings, measured context usage and the host’s actionable status sections. The inspector opens by default beside a started conversation in a wide window. In narrow windows, Details opens it in the full content area.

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

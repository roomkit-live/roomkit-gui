# RoomKit GUI

**An embeddable desktop conversation window for Rust applications, built with Rune.**

[![CI](https://github.com/roomkit-live/roomkit-gui/actions/workflows/ci.yml/badge.svg)](https://github.com/roomkit-live/roomkit-gui/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV: 1.99](https://img.shields.io/badge/MSRV-1.99-orange.svg)](Cargo.toml)

RoomKit GUI lets people talk to an agent, see what its tools are doing and
decide which actions to allow. The host application owns the engine, models,
permissions and saved conversations. RoomKit Code embeds the window in its
desktop edition and uses the same conversation history in the terminal.

![RoomKit Code showing a conversation about a color palette, two expanded file reads and the session details panel](assets/screenshot.png)

## Window controls

In a conversation, the reply field grows from one to six lines with the draft,
then scrolls. The reply toolbar groups conversation settings on the left and
voice controls on the right. The toolbar stays on one line with the AI reminder in the center.
The welcome screen and reply toolbar show a matching icon and color for each
standard mode. Click the mode to compare the host's descriptions. **Current**
marks the confirmed choice. Select another mode to request a switch, or press
Esc to close the card.
On both toolbars, the gauge shows the reasoning effort on hover and opens the host's effort picker when available. In a narrow window, **Conversation settings**
groups the mode, agent, model and effort controls. When the host offers `/voice`, the waveform starts a call and
the chevron opens voice settings. Ctrl+G starts or ends a call. Five small bars
move during speech and hold still with reduced motion. Live captions
and typed drafts share the composer. Played replies carry a waveform in the conversation.

| Task | How it works |
| --- | --- |
| Start a conversation | The welcome screen shows the host's setup action or a centered composer. Enter sends, Shift+Enter adds a line, and pasting an image attaches it when the host accepts images. |
| Follow a run | Agent replies stream directly into the transcript. Your messages appear in boxes. Reasoning streams in italics and folds to its duration when finished. Click to expand it. The activity row shows the current step, elapsed time and final outcome. **Interrupt** requests a stop and keeps the draft. Scrolling up reveals **Back to bottom**. Consecutive tool calls from one actor and run share an expandable row with their intention, outcome and output. |
| Steer an active turn | Enter hands a message to the running agent at its next step. **Send now** interrupts the work and starts answering the draft. **Answer now** does the same for a message already handed to the agent. |
| Contact a session or executor | Type `@` at the start of a draft, filter by name and click a recipient or press Enter or Tab. The host opens the message or task form, or switches to the selected running task. |
| Edit a message | Type `/` to complete commands and arguments. Up and Down recall earlier inputs at the edges of a draft. Images show their dimensions and typing a shell prefix shows its action before submission. |
| Browse history | Search the sidebar by title, session ID or preview. Switching conversations preserves the filter, list order and text drafts. In a narrow window, open **Conversations** from the navigation rail. |
| Browse project files | Select **Files** at the top of the left sidebar. Click a file, or select it with the arrow keys and press Enter. Drag the tabs on the right to reorder them. |
| Change the sidebar layout | Open **Settings → Sidebar layout** at the bottom left. **Fit to window** follows the window width. **Icons only** keeps a compact rail. **Expand on hover** shows the full navigation over the conversation while the pointer is inside. RoomKit remembers your choice across launches. |
| Remove a conversation | Hosts can enable permanent deletion with a confirmation. Cancelling drops the deletion ticket. When deleting the displayed conversation, the GUI opens a fresh draft before confirming deletion with the host. |
| Choose an agent or model | The composer offers the host's mode, agent, model, effort and command controls. **Commands** fills the composer so you can edit before sending. The mode menu describes the available modes and sends your choice to the host. |
| Manage profiles | Agent and provider catalogues adapt to the window width. Search existing profiles, add one, or switch catalogues through the **Settings** menu. Forms keep unsaved edits until you save or close them. |
| Inspect a session | **Details** shows model settings, measured context usage and actions supplied by the host. It opens beside a started conversation in a wide window and can be opened full-width in a narrow one. |
| Answer a permission request | The prompt shows the requester and proposed arguments. **Open conversation** lets you inspect a delegated request at its source. **Allow once** and **Deny** apply to the displayed request. |

## Conversation tabs

With tabs enabled, selecting a conversation in the sidebar opens it above the chat.
Use **+** to request a new conversation. Drag tabs to reorder them. **×** closes
the tab and leaves the conversation in history. The last tab stays open.
Switching waits for the host to confirm the selected conversation. Each tab
keeps its text draft and reading position. Finish the current run, voice call
or pending decision before switching. Open tabs last until the window closes.

## Permissions and questions

A permission review shows the exact action supplied by the host. **Allow once**
applies only to this request. Its effects may persist, for example if the action
writes a file. **Deny** skips this action. Both options remain visible as you
scroll through the details.

Use `Workspace::with_permission_review` to separate the agent’s reason, the
host’s explanation of the impact and the time limit for a reply. Return the
complete operation as an unchanged suffix of the detail. Return `None` for
unknown formats to display the whole request.

For agent questions, pick one option or several as indicated. Type a separate
answer or add a detail to your choice. **Answer** becomes available when every
question has a response. **Decline** skips the question.

## Project files

Try the [standalone example](examples/files.rs) without an agent or credentials.
**The example changes real files.** Replace `.` with a scratch directory to try
creation, renaming and deletion safely.

```sh
cargo run --locked --example files -- .
```

![RoomKit with a project tree on the left, a conversation in the center and three file tabs on the right](assets/file-explorer.png)

Use the [switch below the RoomKit logo](assets/sidebar-detail.png) to choose
[**Menu**](assets/sidebar-menu.png) for workspace navigation or
[**Files**](assets/file-explorer-light.png) for the project tree. Cmd+Shift+E on macOS and Ctrl+Shift+E on Linux and Windows switch
between them. The open tabs, draft, expanded folders and reading positions
survive the switch.

Choose a file to open the right pane. Drag the divider to resize it or
double-click to reset the split. Tabs fit their file names, then shrink together
as space runs out. Use the mouse wheel over the tabs or the arrows to scroll.
Resizing the pane brings the active tab into view. Hover for the full relative
path. Close a tab with its ×, a middle click or Cmd/Ctrl+W.
Closing the last tab gives the space back to the conversation. In [icon mode](assets/sidebar-icons.png),
the folder button below the RoomKit logo opens the tree. Smaller windows show fewer
panes at a time and keep a way back to the conversation.

Text and code wrap to the available width, even for long URLs. The reading
area stays centered and grows to at most 800 points. Wrapping preserves
the original line numbers and leaves the file unchanged.

- **+** creates an empty file in the project root. Right-click a folder or
  click **…** beside it to create a file inside it.
- A file’s **…** menu and right-click menu offer **New file…** in the same
  folder, **Rename…** and **Delete…**. Renaming keeps the tab in place.
  Deletion requires confirmation and permanently removes the file from disk.
  File contents remain read-only in the preview.
- Use **Refresh file tree** and **Reload file** after external changes.
  There is no file watcher.

Hosts enable browsing with `Workspace::with_file_explorer(project_root)`.
Chain `.with_menu_on_startup()` to start on **Menu** and keep **Files** available.
Chain `.with_file_actions()` to allow changes on disk. The sidebar switch
also appears above custom navigation. The window opens
the supplied directory once at startup and returns an I/O error if it cannot
be opened. Choose a root the user may access in **every** conversation in
the window. Hidden files are visible. Opening a tab leaves the file local.

The tree loads folders on demand, up to 10,000 entries per folder. It skips
symbolic links, special files and names that cannot be represented as UTF-8.
Previews support UTF-8 text up to 512 KiB and PNG or JPEG up to 8 MiB,
16 megapixels and 8,192 pixels per side. Images are displayed upright and
reduced to at most 1,600 pixels per side.

## Use it in a Rust application

The library is distributed through Git. Pin both dependencies to compatible
revisions so that your host and the window use the same Rust types.

```toml
[dependencies]
roomkit-gui = { git = "https://github.com/roomkit-live/roomkit-gui", rev = "a638c2e67d1ef35ab238dce21bbda2be13c02ffd" }
roomkit-tui = { git = "https://github.com/roomkit-live/roomkit-tui", rev = "9a6f86589b20f12e48fbcf64fd5cff5c5eb77c36" }
```

Copy the `[patch.crates-io]` section from the GUI manifest at the chosen
revision into your application's **workspace root**. Cargo reads those
overrides from the consuming workspace. [Manifest for the revisions above](https://github.com/roomkit-live/roomkit-gui/blob/a638c2e67d1ef35ab238dce21bbda2be13c02ffd/Cargo.toml)

The example uses six platform and rendering patches. See the [Rune upgrade
notes](docs/rune.md) for the lockfile update and font notices.

On Linux the default build uses Wayland. To support both Wayland and X11,
add `features = ["x11"]` to the `roomkit-gui` dependency at a revision that
includes the feature. The host can omit a direct `rune` dependency.

Create a bounded connection with `roomkit_tui::connection`. Service its
`Host` endpoint on your application's thread or runtime, publish an initial
`Event::Snapshot`, and pass the `Client` to the GUI on the main thread.

```rust
use roomkit_tui::{Client, SessionObserver};

fn open_window(client: Client, observer: SessionObserver) -> std::io::Result<()> {
    roomkit_gui::run("My assistant", client, observer, Default::default())
}
```

The host receives user requests and publishes the resulting events. Closing
the window returns control to the application, which can finish its work and
release the conversation. Choose the entry point for the controls you supply.

| Entry point | Host integration |
| --- | --- |
| `run` | A connected conversation, session observer and optional tool presentations supplied in the renderer map. |
| `run_with_history` | Adds a searchable catalogue supplied by a nonblocking history loader. Selecting an entry requests `resume`. |
| `Workspace::with_conversation_tabs` | Requires a history loader and a host that accepts conversation IDs as `resume` arguments. Only one conversation is attached at a time. The plus button uses `new` when offered. |
| `run_with_workspace` | Also accepts a host callback for confirmed deletion. The host checks access and removes the data. |
| `Workspace::with_choice_roles` | Lets the host distinguish existing profiles, creation, selection and deletion in catalogues. Other choices use the standard picker. |

Build a conversation-only window with `Workspace::default().with_history(loader)`.
`with_navigation` selects the command catalogue, settings and details separately.
Slash commands continue to follow the protocol commands advertised by the host.

`with_welcome` receives the available width and the connected composer. Return a
Rune element to arrange the empty page. Required host setup still takes precedence.
`with_sidebar` accepts an expanded width and a renderer. Use `SidebarView::button`
to bind new, history and conversation actions. The sidebar adapts to narrow windows
independently of the standard rail's saved layout. `with_composer` supplies the
native editor and send control to a host layout. `with_light_theme` applies to
the window, transcript and built-in pages. Hosts can provide a square PNG with
`Workspace::with_app_icon`. A custom composer can place `ComposerView::attach_image`
where it accepts image attachments. The picker reads PNG and JPEG files, turns
a phone's photo upright and reduces it to the attachment limits.
`with_interface_labels` words the composer, voice controls, notices, run status,
conversation list and image errors in the host's language.

## Crate layout

This repository contains one library crate. Its public API is in
[src/lib.rs](src/lib.rs). The conversation view, composer, history, menus,
forms and details panel are internal modules.

RoomKit TUI maintains separate crates for the protocol, in-process transport,
terminal frontend and engine adapter. The GUI uses the `Session` projection
and tool presentations from `roomkit-tui`, along with its re-exports of the
protocol and transport. Both views can consume the same events and send the
same requests. [RoomKit TUI crate layout](https://github.com/roomkit-live/roomkit-tui#crates)

## Development

Clone the repository and run the library tests. Rustup selects the pinned
toolchain. Tests run without a display, model or credentials. On Linux, install
the native build dependencies listed in the [contributing guide](CONTRIBUTING.md).

```sh
git clone https://github.com/roomkit-live/roomkit-gui
cd roomkit-gui
cargo test --locked
cargo doc --locked --no-deps --open
```

For a RoomKit Code checkout that includes the desktop edition, run `make gui`
there and launch `./desktop/target/debug/roomkit-code --gui /path/to/project`.
On Linux the desktop edition supports X11 and Wayland and needs a working graphics driver.

See the [changelog](CHANGELOG.md) for changes, the [contributing guide](CONTRIBUTING.md)
for local checks, the [security policy](SECURITY.md) for private reports and the
[code of conduct](CODE_OF_CONDUCT.md) for community guidelines.

RoomKit GUI is [MIT licensed](LICENSE). The embedded artwork and palette come
from [RoomKit Media](https://github.com/roomkit-live/roomkit-media). The original
artwork license is included in [assets/LICENSE](assets/LICENSE).

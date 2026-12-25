# Changelog

User-visible changes and changes for host applications are recorded here.
RoomKit GUI is currently consumed through pinned Git commits.

## Unreleased

- On Windows, the file explorer refuses to delete or rename a file that another program replaced since it was listed, as it does on macOS and Linux.

- Scroll up to read older messages. The window keeps the current entry in place and counts whole tool groups and spoken turns when paging. Hosts can provide a timeline reader for history preceding the initial snapshot.

- The mode chooser marks the current choice and uses the same icons as the toolbar. It keeps **Close** visible while the options scroll.
- The reply area separates activity, elapsed time and **Interrupt**. Hosts that construct every field of `StatusLabels` should provide `stopping` for the pending stop request.
- Agent questions distinguish single and multiple choices and accept written answers. A compact card keeps the buttons visible on small screens.
- Hosts can use `Workspace::with_permission_review` to show the agent’s reason, impact, reply deadline and exact operation in separate sections.
- Hosts that provide a file explorer can start on **Menu** with `Workspace::with_menu_on_startup()`.

- Hosts can enable `Workspace::with_conversation_tabs()` to keep visited conversations above the chat. Switch between idle conversations, reorder tabs by dragging and close a tab without deleting its history. The GUI restores each text draft and reading position when the host confirms a switch.

- Permission reviews now explain what **Deny** and **Allow once** mean. The scope stays next to the controls when scrolling through the full action.

- File tabs fit their titles, shrink as the pane narrows and scroll when they reach their minimum width. Resizing keeps the active tab in view.

- Long Markdown replies and tables render the visible portion plus nearby blocks as they stream. Scrolling up pauses automatic following.

- Rune `6e57ad7` formats streamed replies and scrolls long conversations with less work per frame. Wrapped code lines keep their indentation, and selected text can be dragged into another field or application.

- Rune uses native Metal on macOS and Vulkan on Linux. Remove the [six Rune workspace patches](docs/rune.md#updating-an-embedding-application). **Settings → Font licenses** shows the notices for Inter and IBM Plex Mono. Custom navigation can use `roomkit_gui::FONT_LICENSES`.

- Linux hosts can enable the `x11` feature on `roomkit-gui` to support X11 alongside Wayland without declaring Rune directly.

- Long labels in a panel's details, such as environment variable names, no longer run into their values. Their column widens, or the section stacks each label above its value.

- The MCP server form groups environment variables and HTTP headers under their own headings, one field per variable.

- Hosts can use `Workspace::with_file_explorer` to share one left sidebar between **Menu** and **Files**. Switch with Cmd/Ctrl+Shift+E while the conversation and reorderable preview tabs stay open. The expanded sidebar shows the full RoomKit logo above the switch in both themes. Icon mode keeps the folder button below the RoomKit mark. Drag the divider to resize the conversation and preview. Custom navigation gets the same switch and can add shortcuts with `SidebarView::files_button`.

- File previews wrap long lines of text and code in a centered reading area up to 800 points wide. Each tab remembers its vertical scroll position.

- `Workspace::with_file_actions` adds creation, renaming and confirmed permanent deletion of individual files from the tree. The standalone example enables these actions. Try `cargo run --locked --example files -- .` in a scratch checkout.

- A photo from a phone's camera now attaches. The picker accepts PNG and JPEG files up to 32 MiB and 64 megapixels, turns a JPEG as its Exif orientation says, and reduces any image over the protocol's 4 MiB and 16 megapixel limits until it fits.

- Hosts can word the conversation workspace in their own language with `Workspace::with_interface_labels`: the composer, voice controls, notices, run status, conversation list, image errors and the session's refusals. Settings, commands, forms and tool panels keep their English text.

- Conversation thumbnails follow each photo’s aspect ratio. Open one to inspect it in a modal and save the full stored PNG through the native file picker. Hosts can translate the viewer with `Workspace::with_image_preview_labels`.

- Hosts upgrading from before Rune `ea50a8f` should remove the four AccessKit overrides and migrate `on_press_tx` handlers. See the [upgrade notes](docs/rune.md). On macOS, clicking to move the cursor finishes the current text composition, including an accent entered with a dead key.

- Hosts can select their desktop icon and add a native image file picker to the message composer. JPEGs are converted to the protocol’s bounded PNG format.

- Hosts can supply native welcome, sidebar and message composer views, select a light theme and choose which built-in navigation controls to show.

- Opening history, confirming a close or dismissing a notification preserves the identity of the surrounding workspace controls.

- Reasoning disclosures align with the left edge of the conversation while streaming and after completion.

- The background process monitor groups running and finished commands, with a responsive inspector for execution details and selectable, copyable output streams.

- Voice, MCP, Skills and Diagnostics have dedicated navigation and responsive settings pages. Structured reports support status indicators and copying the displayed diagnostics.

- Consecutive spoken fragments from the same call share a transcript entry. Dictation uses the same text size as spoken replies.
- Model catalogues can group source actions, present model lists and show transfer details. Provider forms keep assigned IDs hidden.

- Providers keeps setup actions above the search field and displays bundled service logos on shortcuts and saved connections.

- Agents and providers highlight the full row on hover. Provider rows show the endpoint and authentication method, with direct edit, model and removal actions. The editor shows the credential fields for the selected method.

- The agent directory groups profiles by scope, with model and connection columns on wide windows and stacked details on narrow ones.

- Agent replies format Markdown as it arrives. Agent and provider lists use Rune’s native list rows with separate edit and action targets. Recipient suggestions remain clickable up to the right edge.

- The left navigation can follow the window width, stay as icons or expand over the conversation on hover. Choose a mode from **Sidebar layout** at the bottom of the rail.

- Task rooms open from the desktop Details sidebar. The task overview keeps navigation in a fixed header and preserves its scroll position across updates. Delegated rooms offer a Back to conversation button.

- Copy individual code blocks, patches and shell commands from the conversation. Hosts can expose edit, activation and removal directly on the profile card. The agent editor hides preassigned IDs, groups multiline delegation fields and can search the selected connection’s models without losing draft changes. Provider settings group connection details and credentials, and the configuration pages keep navigation and actions in view.

- The sidebar logo sits clear of the macOS window controls and aligns with the Workspace heading.

- The message editor uses the same text size as agent replies. Sent user messages use the compact text style.

- The macOS Dock icon has an opaque navy background and padding around the RoomKit mark. A partial model response now shows its stop reason in the conversation status.

- The agent editor groups GGUF sampling and thinking controls supplied by the host under **Model → Advanced GGUF settings**.

### Added

- A host's live search opens as a search field with results below it. Results
  follow the typing after a short pause, with a spinner while the host answers,
  "No results." when nothing matches and the host's error when it refuses.
  The field opens with the host's query already typed.

- Choice lists highlight an entry: Up and Down move the highlight and Enter
  opens it, without leaving the filter or search field.

- Hosts can provide a grouped tool catalogue with `Workspace::with_agent_tools`. The full-page agent editor offers searchable checkboxes, model settings and profile details.

- Desktop replies start on one line and grow to six as you type. The single-line toolbar groups conversation settings on the left and voice controls on the right, with a centered AI reminder. The waveform animates during speech.

- Hosts offering the voice command get call and settings controls in both composers. Ctrl+G starts or ends a call, speech previews preserve the typed draft, and spoken or interrupted replies are identified in the transcript.

- Open and copy Markdown links. Review a delegated permission in its originating conversation and see who requested and decided each action.
- Complete slash commands and arguments, recall earlier inputs, see shell and image labels, and use Escape to dismiss a list or interrupt work. The native editor recognizes the send-now shortcut.
- Finished reasoning folds to its duration. Details retain the last context report on refusal and distinguish cache usage, conversation cost and the cost of related tasks.

- Typing a host completion prefix such as `@` opens a filterable list by the message editor. Click a recipient or use the arrows and Tab or Enter. Message and executor task forms support Ctrl+S.

- The running window uses the RoomKit mark as its native application icon, including in the macOS Dock.
- Scrolling up reveals **Back to bottom**. Execution outcomes and durations remain visible after work ends, and the background status opens the host's process or task list.
- Messages sent to a running turn show when the agent receives or reads them. **Send now** and **Answer now** share the terminal's interruption and retry behavior, also available with Ctrl+S or Ctrl+Enter.

- A Rune desktop window for the RoomKit conversation protocol with streamed
  responses, a multiline composer, clipboard image attachments and host-defined
  tool presentations.
- A branded welcome screen, searchable conversation history, per-conversation
  drafts and confirmed deletion through the host.
- Agent and provider catalogues, forms, command search and quick controls for
  the active mode, model and reasoning effort.
- Expandable groups of tool calls, elapsed working time and a session details
  panel that opens beside an active conversation in wide windows.

### Changed

- The native build omits unused Ogg playback codecs.

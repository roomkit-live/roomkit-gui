# Rune integration

This checkout updates Rune from [`ea50a8f`](https://github.com/anomalyco/rune/tree/ea50a8f3227a95d7dbbe3b8792b519f5c5bad5b0)
to [`5accbbc`](https://github.com/anomalyco/rune/tree/5accbbc233d8106f3ce9565ea34665e083d5409e).

## Conversation rendering

The transcript opts into `Markdown::windowed(true)`. For more than 32 top-level
blocks or more than 32 table body rows, Rune lays out the visible range and a
buffer on each side. The timeline follows streaming replies while pinned to the
bottom. Scroll up to read earlier rows and use **Back to bottom** to resume.
The host still controls voice calls. Rune's optional speech synthesis stays off.

## What Files uses

Rune's [adaptive tabs](https://github.com/anomalyco/rune/pull/6781) use
`TabOverflow::ShrinkThenScroll` and `intrinsic_widths(true)`. Each tab starts
at its title width, between 96 and 224 points at the default text size. Longer
titles give up more space as the pane narrows. Once the tabs reach their
minimum, the strip scrolls. Resizing the pane reveals the active file.

The [previous kit](https://github.com/anomalyco/rune/blob/7dcd352858a84d93346fc734a16d71c33c8e5bb2/crates/rune-kit/src/lib.rs)
already exposed `Tree`, `TreeModel`, `FileNode`, `TabStrip`, `CodeView` and
`CodeEditor`. Rune handles virtual rows, tree navigation, tab gestures, text
selection and line numbers. RoomKit opens a host-selected directory handle,
lists one folder at a time, tracks tabs by relative path and preserves each
tab's scroll position. Each read belongs to its tab. Closing or reloading a
tab drops its pending reply.

A `SegmentedControl` switches the left sidebar between navigation and
the project tree. Rune’s `Tx::read_anchor` saves the top visible row and
its offset before the tree unmounts. `Tx::scroll_key_to` restores that
position when switching back. `SplitPane` lets the user resize the
conversation and file preview.
The tree’s secondary-click handler and the **…** button open the same
`Menu`. A `Dialog` collects a name or confirms permanent deletion. File
operations run on a worker with a handle to the parent directory. Creation
and rename refuse to overwrite an existing path. Apple platforms, Linux and
Android use a no-replace rename. Other platforms need hard-link support and
may retain both names if removing the original fails.

Three upstream changes are particularly useful here.

- [Code view scrolling](https://github.com/anomalyco/rune/pull/6467) lets
  the outer viewport scroll the source and line numbers together vertically
  with `internal_scroll(false)`. The viewer uses `wrap_anywhere(true)` to fit
  even long tokens within the available width, up to 800 points.
- [Syntax fallback](https://github.com/anomalyco/rune/pull/6041) gives
  unrecognized code extensions a generic highlighter. The viewer asks
  `syntax::lang_for_path` for the language and keeps plain text readable.
- [Raster format probing](https://github.com/anomalyco/rune/pull/6717)
  checks the file header and dimensions before decoding. The explorer
  accepts PNG and JPEG by content and reuses the attachment picker's
  orientation handling. It never stages an attachment.

## Updating an embedding application

1. Use the GUI checkout or a Git revision containing Files. Match the GUI's
   `roomkit-tui` revision so the host and GUI share protocol types.
2. Copy the six overrides from [Cargo.toml](../Cargo.toml) into the host
   workspace root. For Linux hosts that support X11 alongside Wayland,
   enable `features = ["x11"]` on `roomkit-gui` and remove any direct
   `rune` dependency used only for X11. Custom views can import
   `roomkit_gui::rune` and `roomkit_gui::rune_kit`. Cargo reads the
   [patches from the workspace root](https://doc.rust-lang.org/cargo/reference/overriding-dependencies.html#the-patch-section)
   even when Rune is a transitive dependency. Remove the four old `accesskit_*` overrides.
   [Rune now includes those adapters directly](https://github.com/anomalyco/rune/pull/4613).
3. In host-rendered controls, replace [`on_press_tx` with `on_press`](https://github.com/anomalyco/rune/pull/4893).
   A two-argument closure needs an explicit `tx: &mut rune::Tx`. Use
   `rune::TxHandler::any` for a state-independent handler. The
   [kit now re-exports its core](https://github.com/anomalyco/rune/pull/5485)
   and the existing `roomkit_gui::rune_kit` import still works.
4. Pass the resolved local project directory to
   `workspace.with_file_explorer(project_root)` before `run`. The host
   must provide this path explicitly. A conversation title or an agent
   message cannot choose it. Add `.with_file_actions()` only if the user
   may create, rename and delete files in that directory. See the
   [example](../examples/files.rs).
5. Refresh the host lockfile. The new `wgpu` override joins `wgpu-hal` and
   `naga`. A lockfile with registry `wgpu` 30.0.2 can leave the patch unused.
   Run `cargo update -p wgpu --precise 30.0.1` and verify that
   `cargo tree --locked -p wgpu --depth 0` shows Rune's Git revision.
   GUI enables the wgpu presenter on macOS, GLES fallback on Linux and
   `cpu-boot` for software rendering and pixel tests.
6. The pinned `rune-text` declares `MIT AND OFL-1.1`. The default Settings
   menu shows [the font notices](../assets/font-licenses.txt). Hosts with a
   custom sidebar can include `roomkit_gui::FONT_LICENSES` in their notices.
   Run the host's desktop checks and review the [remaining maintenance
   advisories](../SECURITY.md#dependency-advisories).

## Further options

| Use case | Available support | Work remaining |
| --- | --- | --- |
| Review agent changes | [DiffView](https://github.com/anomalyco/rune/pull/5292) now reports visible rows and scrolling. | Have the host supply the original and proposed contents. Show the comparison in a separate tab. |
| Edit a file | [CodeEditor](https://github.com/anomalyco/rune/pull/6467) supports editable buffers and a gutter. | Define save permissions, detect external edits and confirm closing unsaved tabs before enabling content edits. |
| Open a PDF | [PdfPreview](https://github.com/anomalyco/rune/pull/5628) renders a page at a time on macOS. | Enable `pdf-preview`, add page controls and choose a fallback for other platforms. This checkout leaves the feature disabled. |

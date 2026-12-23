# Rune integration

RoomKit GUI pins Rune and Rune Kit together in [Cargo.toml](../Cargo.toml).
The [upgrade from 34b6bde to 6e57ad7](https://github.com/anomalyco/rune/compare/34b6bde9f484065b21a17a328407e989bd1b86b3...6e57ad774e94b3409cd24ba138678b43e7e9ff5a)
tracks Rune’s default branch, `dev`. It needs no change in RoomKit GUI or
in a host that already uses 34b6bde.

- The macOS window uses [AppKit](https://github.com/anomalyco/rune/pull/7638)
  and native Metal. Rune fixes [stalls during live resize](https://github.com/anomalyco/rune/pull/7927)
  and [idle text repaint loops](https://github.com/anomalyco/rune/pull/9444).
  A window also recovers after [minimizing and restoring](https://github.com/anomalyco/rune/pull/9890)
  and receives [Ctrl+Tab](https://github.com/anomalyco/rune/pull/11157).
- Linux uses [native Wayland and optional X11](https://github.com/anomalyco/rune/pull/7649)
  with Vulkan. The old GLES fallback is gone. Keep `cpu-boot` enabled
  for startup frames and pixel tests.
- The composer benefits from [IME corrections](https://github.com/anomalyco/rune/pull/8979)
  and [reuse of unchanged rows on paste](https://github.com/anomalyco/rune/pull/9339).

## Conversation rendering

The transcript opts into `Markdown::windowed(true)`. For more than 32 top-level
blocks or more than 32 table body rows, Rune lays out the visible range and a
buffer on each side. Rune also [chunks long lists](https://github.com/anomalyco/rune/pull/9274)
during streaming and [recomputes the visible rows](https://github.com/anomalyco/rune/pull/8665)
when a sibling changes the viewport. Wrapped code lines
[keep their indentation](https://github.com/anomalyco/rune/pull/10986), and a table can
[follow a paragraph without a blank line](https://github.com/anomalyco/rune/pull/9666). The timeline follows streaming replies
while pinned to the bottom. Scroll up to read earlier rows and use **Back to bottom** to resume.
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

1. Match the GUI’s `roomkit-tui` revision so the host and GUI share protocol
   types. Remove the six Rune overrides for `winit`, `sctk-adwaita`,
   `parley_engine`, `wgpu`, `wgpu-hal` and `naga` from the host workspace.
   Older hosts should also remove the four `accesskit_*` overrides.
2. Enable `features = ["x11"]` on `roomkit-gui` for X11 alongside Wayland.
   Custom views can import `roomkit_gui::rune` and `roomkit_gui::rune_kit`.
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
5. Refresh the host lockfile. Verify that `cargo tree --locked -p rune --depth 0`
   and `cargo tree --locked -p rune-kit --depth 0` show the same Git revision.
   On macOS, remove any explicit `GpuBackend::Wgpu` selection.
6. The pinned `rune-text-fonts` declares `MIT AND OFL-1.1`. The default Settings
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

# Contributing to RoomKit GUI

Bug reports, documentation improvements and pull requests are welcome. For a
change to the public API or the interaction model, describe the use case in
an issue so that host applications can weigh in.

## Build and test

Install Rust with [rustup](https://rustup.rs). The repository pins Rust 1.99.1
and the rustfmt and Clippy components in [rust-toolchain.toml](rust-toolchain.toml).
On Ubuntu, install the native development libraries used by CI.

```sh
sudo apt-get install libfontconfig1-dev libxkbcommon-dev libwayland-dev
```

From the repository root, run the same checks as CI on Linux and macOS.

```sh
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
```

Unit tests use local session events and need no credentials or display. For a
visible change, also open a native window through a host. In a RoomKit Code
checkout with the desktop edition, `make gui-check` exercises the real window
on an isolated Linux display. The command and its system dependencies belong
to that checkout.

## Where a change belongs

- Keep desktop interactions, layout, keyboard navigation and accessibility in
  this crate. The public entry points and host callbacks live in [src/lib.rs](src/lib.rs).
- The shared session projection, request types and transport live in
  [roomkit-tui](https://github.com/roomkit-live/roomkit-tui). Changes to what
  both interfaces can express belong there.
- Hosts decide which commands to offer and authorize, which tools run and
  which conversations can be loaded or deleted. Keep the window responsive
  while the host processes a request.
- Use immutable Git revisions for Rune and RoomKit TUI. When updating Rune,
  align the Rune and Rune Kit revisions in [Cargo.toml](Cargo.toml), update
  `Cargo.lock`, and check the [dependency advisories](SECURITY.md#dependency-advisories).

## Submitting a change

Describe what someone using the window or embedding the library will observe.
Include the checks you ran. For a layout change, a screenshot at the affected
window size helps reviewers, especially when the same control moves in a narrow
window. Use fictional conversations and redact credentials and private paths.

Keep code, examples and repository documentation in English. Document public
API and user-visible changes under **Unreleased** in the [changelog](CHANGELOG.md).
Use a conventional commit subject such as `fix(gui): preserve the conversation filter`.

Contributions follow the [MIT license](LICENSE) and the [code of conduct](CODE_OF_CONDUCT.md).
Report security issues through the private channel in [SECURITY.md](SECURITY.md).

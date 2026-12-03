//! Native controls for hosts advertising the voice command.
use crate::{state::State, theme::*, view::invoke};
use roomkit_tui::protocol::{BackgroundStatus, Snapshot};
use rune::{El, Icon, Key, KeyEvent, Tx, row};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, glyphs};

pub(crate) static WAVE: Icon = Icon {
    name: "roomkit-voice-wave",
    view: 20.0,
    body: r#"<path d="M3 9v2m3.5-5v8m3.5-11v14m3.5-11v8m3.5-5v2" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
};

pub(crate) fn status(s: &State) -> Option<&BackgroundStatus> {
    s.session.background().filter(|b| b.command == "voice")
}

pub(crate) fn partial(s: &State) -> Option<&str> {
    status(s)?
        .label
        .strip_prefix("Mic › ")
        .filter(|t| !t.is_empty())
}

fn offered(snap: &Snapshot) -> bool {
    snap.commands.iter().any(|cmd| cmd.name == "voice")
}

pub(crate) fn shortcut(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let g = matches!(key.key, Key::Command('g'))
        || matches!(&key.key, Key::Text(t) if t.eq_ignore_ascii_case("g"));
    if !g
        || !key.mods.ctrl
        || key.mods.alt
        || key.mods.shift
        || key.mods.logo
        || !s.session.snapshot().is_some_and(offered)
    {
        return false;
    }
    // An open sheet may cover the composer. Hanging up is always available.
    let active = status(s).is_some();
    if !active && (s.modal() || s.closing) {
        return false;
    }
    if !tx.key_repeat() {
        s.send(invoke("voice", if active { "stop" } else { "start" }));
    }
    true
}

pub(crate) fn end_button(snap: &Snapshot, k: &Kit) -> El {
    let room = snap.conversation.clone();
    Button::new("End voice")
        .variant(ButtonVariant::Outline)
        .icon(&WAVE)
        .help("End voice (Ctrl+G)")
        .on_press(move |s: &mut State| {
            if status(s).is_some() && s.session.snapshot().is_some_and(|v| v.conversation == room) {
                s.send(invoke("voice", "stop"));
            }
        })
        .build(k)
        .key("voice-stop")
}

pub(crate) fn controls(s: &State, snap: &Snapshot, k: &Kit) -> Option<El> {
    if !offered(snap) {
        return None;
    }
    let mut group = row().center_y().gap(2.0);
    let room = snap.conversation.clone();
    if let Some(active) = status(s) {
        let label = match active.label.as_str() {
            "Mic · connecting" => "Connecting…",
            "Mic · listening" => "Listening",
            s if s.starts_with("Mic › ") => "Listening",
            other => other,
        };
        group = group
            .child(caption(label).color(*CYAN))
            .child(end_button(snap, k));
    } else {
        group = group.child(
            IconButton::new(&glyphs::MIC)
                .label("Start voice")
                .help("Start voice (Ctrl+G)")
                .variant(IconButtonVariant::Ghost)
                .on_press_tx(move |s: &mut State, tx| {
                    if !s.modal()
                        && !s.closing
                        && s.session.snapshot().is_some_and(|v| v.conversation == room)
                    {
                        s.send(invoke("voice", "start"));
                        tx.focus_when_shown("composer", false);
                    }
                })
                .build(k)
                .key("voice-start"),
        );
    }
    let room = snap.conversation.clone();
    Some(
        group.child(
            IconButton::new(&glyphs::CHEVRON_DOWN)
                .label("Voice settings")
                .help("Voice agent, microphone and speaker")
                .variant(IconButtonVariant::GhostMuted)
                .on_press(move |s: &mut State| {
                    if !s.modal()
                        && !s.closing
                        && s.session.snapshot().is_some_and(|v| v.conversation == room)
                    {
                        s.send(invoke("voice", "settings"));
                    }
                })
                .build(k)
                .key("voice-settings"),
        ),
    )
}

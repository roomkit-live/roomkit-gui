//! Native controls for hosts advertising the voice command.
use crate::{state::State, theme::*, view::invoke};
use roomkit_tui::protocol::{BackgroundStatus, Snapshot};
use rune::{Beat, Color, El, Icon, Key, KeyEvent, Sequence, Tx, el, row, text};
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

// The renderer animates the five strokes without re-laying out the composer or polling the mic.
// A repeating sequence holds its first pose when the system requests reduced motion.
fn waveform(active: bool, ink: Color) -> El {
    const BREATH: &[Beat] = &[
        Beat::new(0.0).scale(0.78),
        Beat::new(0.34).scale(1.1),
        Beat::new(0.83).scale(0.78),
    ];
    let mut wave = row().size(18.0, 16.0).center().gap(1.5).a11y_hidden();
    for (height, delay) in [
        (4.0, 0.08),
        (8.0, 0.23),
        (12.0, 0.0),
        (8.0, 0.14),
        (4.0, 0.3),
    ] {
        let bar = el().size(2.0, height).radius(1.0).fill(ink);
        wave = wave.child(if active {
            bar.sequence(Sequence::new(BREATH).delay(delay).repeating())
        } else {
            bar
        });
    }
    wave.key("voice-wave")
}

pub(crate) fn end_button(s: &State, snap: &Snapshot, k: &Kit) -> El {
    let room = snap.conversation.clone();
    let speaking = status(s)
        .is_some_and(|b| b.label.starts_with("Mic › ") || b.label.ends_with(" · speaking"));
    Button::new("End voice")
        .variant(ButtonVariant::GhostMuted)
        .label_with(move |font, ink| {
            row()
                .center_y()
                .gap(5.0)
                .child(waveform(speaking, if speaking { *LIGHT } else { ink }))
                .child(text("End voice").font(font).color(ink))
        })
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
            s if s.starts_with("Mic › ") => "You are speaking",
            other => other,
        };
        group = group.child(caption(label)).child(end_button(s, snap, k));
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

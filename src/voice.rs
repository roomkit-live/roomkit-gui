//! Native controls for hosts advertising the voice command.
use crate::{state::State, theme::*, view::invoke};
use roomkit_tui::protocol::{BackgroundStatus, Snapshot};
use rune::{Beat, Color, El, Icon, Key, KeyEvent, Sequence, Tx, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, glyphs};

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

fn activity_label<'a>(s: &State, label: &'a str) -> &'a str {
    let words = &s.labels.voice;
    match label {
        "Mic · connecting" => words.connecting,
        "Mic · listening" => words.listening,
        l if l.starts_with("Mic › ") => words.speaking,
        other => other,
    }
}

pub(crate) fn end_button(s: &State, snap: &Snapshot, k: &Kit, compact: bool) -> El {
    let room = snap.conversation.clone();
    let speaking = status(s)
        .is_some_and(|b| b.label.starts_with("Mic › ") || b.label.ends_with(" · speaking"));
    let words = s.labels.voice;
    let mut button = Button::new(words.end);
    if compact {
        button = button.pressed(true).control_size(ControlSize::Small);
    }
    let help = status(s).map(|b| format!("{} · {}", activity_label(s, &b.label), words.end_help));
    button
        .variant(ButtonVariant::GhostMuted)
        .label_with(move |font, ink| {
            let wave = waveform(speaking, if speaking { *LIGHT } else { ink });
            if compact {
                return wave;
            }
            row()
                .center_y()
                .gap(5.0)
                .child(text(words.end).font(font).color(ink))
                .child(wave)
        })
        .help(help.unwrap_or_else(|| words.end_help.into()))
        .on_press(move |s: &mut State| {
            if status(s).is_some() && s.session.snapshot().is_some_and(|v| v.conversation == room) {
                s.send(invoke("voice", "stop"));
            }
        })
        .build(k)
        .key("voice-stop")
}

pub(crate) fn controls(s: &State, snap: &Snapshot, k: &Kit, compact: bool) -> Option<El> {
    if !offered(snap) {
        return None;
    }
    let room = snap.conversation.clone();
    let settings = IconButton::new(&glyphs::CHEVRON_DOWN)
        .label(s.labels.voice.settings)
        .help(s.labels.voice.settings_help)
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
        .key("voice-settings");

    let mut group = row().center_y().gap(2.0);
    let call = if let Some(active) = status(s) {
        if !compact {
            let label = activity_label(s, &active.label);
            group = group.child(caption(label).max_w(130.0).truncate_middle().help(label));
        }
        end_button(s, snap, k, compact)
    } else {
        let room = snap.conversation.clone();
        IconButton::new(&WAVE)
            .label(s.labels.voice.start)
            .help(s.labels.voice.start_help)
            .variant(IconButtonVariant::Ghost)
            .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                if !s.modal()
                    && !s.closing
                    && s.session.snapshot().is_some_and(|v| v.conversation == room)
                {
                    s.send(invoke("voice", "start"));
                    tx.focus_when_shown("composer", false);
                }
            })
            .build(k)
            .key("voice-start")
    };
    Some(group.child(settings).child(call))
}

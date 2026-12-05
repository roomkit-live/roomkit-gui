//! Draw the host's semantic tool output as native, selectable monospace text.
use crate::{state::State, theme::*};
use roomkit_tui::{
    content,
    protocol::ToolCall,
    render::{Line, Span, Tone},
};
use rune::{Color, El, Family, Span as RichSpan, TextStyle, col, rich, row};
use rune_kit::Kit;

pub(super) fn body(s: &State, call: &ToolCall, expanded: bool, k: &Kit) -> Option<El> {
    let lines = match s.tools.get(call.name.as_str()) {
        Some(tool) => tool.render_styled(call, expanded),
        None => generic(call, expanded),
    };
    let limit = if expanded { 100 } else { 4 };
    // Use the protocol renderer's sanitation and per-line bounds. Rune handles
    // wrapping at the actual pixel width, which can change as the window resizes.
    let mut rows = lines
        .iter()
        .flat_map(|line| content::wrap(std::slice::from_ref(line), 8192, false))
        .peekable();
    rows.peek()?;
    let visible: Vec<_> = rows.by_ref().take(limit).collect();
    let command = matches!(call.name.as_str(), "shell" | "process_start")
        .then(|| call.arguments.get("command")?.as_str())
        .flatten();
    let copy = if let Some(command) = command {
        crate::copy::button("Copy command", command.to_owned(), k)
    } else {
        let output = visible
            .iter()
            .map(|line| {
                line.iter()
                    .map(|span| span.text.as_str())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        crate::copy::button("Copy displayed output", output, k)
    };
    let mut body = col().min_w(0.).grow(1.);
    for line in visible {
        let row = styled_line(line, k);
        body = body.child(if expanded {
            row.wrap_anywhere()
        } else {
            row.truncate()
        });
    }
    if expanded && rows.next().is_some() {
        body = body.child(caption("Showing the first 100 lines"));
    }
    Some(
        row()
            .w_full()
            .min_w(0.)
            .px(20.)
            .gap(4.)
            .child(body)
            .child(copy),
    )
}

fn styled_line(line: Line, k: &Kit) -> El {
    let mut value = String::new();
    let mut strikes = Vec::new();
    let mut spans = Vec::with_capacity(line.len());
    for part in line {
        let start = value.len();
        value.push_str(&part.text);
        if part.emphasis.strike {
            strikes.push((start, value.len(), None));
        }
        spans.push(style(start, value.len(), &part, k));
    }
    rich(value, spans)
        .strikes(strikes)
        .min_w(0.0)
        .w_full()
        .selectable(true)
        .font(TextStyle::new(12.0, 400.0).family(Family::Mono))
        .color(*MUTED)
}

fn generic(call: &ToolCall, expanded: bool) -> Vec<Line> {
    let mut lines = vec![vec![Span::new(
        format!("args: {}", call.arguments),
        Tone::Muted,
    )]];
    if !call.text.is_empty() {
        lines.extend(content::json_or_plain(&call.text));
    }
    if let Some(data) = &call.data
        && (expanded || call.text.is_empty())
    {
        lines.extend(content::json_or_plain(&data.to_string()));
    }
    lines
}

fn style(start: usize, end: usize, part: &Span, k: &Kit) -> RichSpan {
    let color = ink(part.tone, k);
    let mut span = RichSpan::new(start, end).color(color);
    if part.emphasis.bold {
        span = span.weight(650.0);
    }
    if part.emphasis.italic {
        span = span.italic();
    }
    if part.emphasis.underline {
        span = span.underline(color);
    }
    span
}

fn ink(tone: Tone, k: &Kit) -> Color {
    match tone {
        Tone::Success | Tone::String => k.c.success.fg,
        Tone::Error => k.c.danger.fg,
        Tone::Warning | Tone::Number => k.c.warning.fg,
        Tone::Code | Tone::Link | Tone::Accent => *CYAN,
        Tone::Keyword | Tone::Primary | Tone::Heading => *LIGHT,
        Tone::Muted | Tone::Comment | Tone::Border | Tone::Placeholder => *MUTED,
        _ => *INK,
    }
}

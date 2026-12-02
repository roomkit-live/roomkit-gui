//! Native context gauges use measured occupancy and preserve estimated parts in their legends.
use super::metric;
use crate::{state::State, theme::*};
use roomkit_tui::protocol::{MeterColor, MeterSegment};
use rune::{Color, El, TextStyle, col, el, row, text};
use rune_kit::Kit;

pub(super) fn usage(s: &State, parts: &[MeterSegment], remainder: Option<&str>, k: &Kit) -> El {
    let ctx = s.session.context();
    let mut block = col().w_full().gap(6.0);
    let mut segments = parts.to_vec();
    if let Some(ctx) = ctx {
        let capacity = ctx.capacity.filter(|n| *n > 0);
        let count = amount(ctx.tokens, ctx.estimated);
        let note = capacity.map_or_else(
            || format!("{count} tokens"),
            |total| format!("{count} / {total} tokens"),
        );
        block = block.child(
            text(note)
                .color(*INK)
                .font(TextStyle::new(15.0, 600.0))
                .wrap(),
        );
        if let Some(name) = remainder {
            let mut rest = MeterSegment::new(
                name,
                ctx.tokens.saturating_sub(sum(parts)),
                MeterColor::Muted,
            );
            rest.estimated = ctx.estimated || parts.iter().any(|p| p.estimated);
            segments.push(rest);
        }
        if let Some(total) = capacity {
            let single = [MeterSegment::new("Used", ctx.tokens, MeterColor::Series(0))];
            block = block.child(bar(
                if segments.is_empty() {
                    &single
                } else {
                    &segments
                },
                total,
                k,
            ));
            block = block.child(caption(format!(
                "{:.1}% used",
                ctx.percent().unwrap_or_default()
            )));
        }
        if sum(parts) > ctx.tokens {
            block = block.child(caption("Estimates exceed measured usage."));
        }
    } else {
        block = block.child(caption("Awaiting context measurement"));
    }
    consumption(legend(block, &segments, k), s)
}

fn consumption(mut block: El, s: &State) -> El {
    if let Some(usage) = s.session.usage() {
        let count = |n: Option<u64>| n.map_or_else(|| "—".into(), |n| n.to_string());
        block = block.child(metric(
            if usage.complete {
                "Last turn"
            } else {
                "Last turn (partial)"
            },
            &format!(
                "{} in / {} out",
                count(usage.input_tokens),
                count(usage.output_tokens)
            ),
            *INK,
        ));
    }
    if let Some(cost) = s.session.total_cost() {
        let value = format!(
            "≈ {:.4} {}",
            cost.micros as f64 / 1_000_000.0,
            cost.currency
        );
        block = block.child(metric(
            if cost.complete {
                "Total cost"
            } else {
                "Partial cost"
            },
            &value,
            *INK,
        ));
    }
    block
}

pub(super) fn meter(segments: &[MeterSegment], capacity: Option<u64>, k: &Kit) -> El {
    let scale = capacity.unwrap_or_default().max(sum(segments));
    let block = col().w_full().gap(6.0).child(bar(segments, scale, k));
    legend(block, segments, k)
}

fn sum(parts: &[MeterSegment]) -> u64 {
    parts
        .iter()
        .fold(0_u64, |total, p| total.saturating_add(p.value))
}

fn amount(value: u64, estimated: bool) -> String {
    if estimated {
        format!("≈ {value}")
    } else {
        value.to_string()
    }
}

fn color(slot: MeterColor, k: &Kit) -> Color {
    match slot {
        MeterColor::Series(n) => [
            *INDIGO,
            *CYAN,
            k.c.success.fg,
            k.c.warning.fg,
            *LIGHT,
            k.c.danger.fg,
            *INK,
            *MUTED,
        ][usize::from(n % 8)],
        _ => *MUTED,
    }
}

fn bar(segments: &[MeterSegment], capacity: u64, k: &Kit) -> El {
    let mut track = row()
        .w_full()
        .h(6.0)
        .fill(*LINE)
        .clip_rounded(3.0)
        .a11y_hidden();
    let scale = capacity.max(sum(segments)).max(1) as f64;
    for p in segments.iter().filter(|p| p.value > 0) {
        track = track.child(
            el().h(6.0)
                .w_frac((p.value as f64 / scale) as f32)
                .fill(color(p.color, k)),
        );
    }
    track
}

fn legend(mut content: El, parts: &[MeterSegment], k: &Kit) -> El {
    for p in parts {
        content = content.child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    el().size(7.0, 7.0)
                        .radius(2.0)
                        .fill(color(p.color, k))
                        .a11y_hidden(),
                )
                .child(caption(&p.label).grow(1.0).min_w(0.0).wrap_anywhere())
                .child(caption(amount(p.value, p.estimated)).color(*INK)),
        );
    }
    content
}

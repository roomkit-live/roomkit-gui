//! A notification occupies its own row above whichever view is open.
use crate::typography::FontRole;
use crate::{settings::close_button, state::State, theme::INK};
use rune::{El, LiveRegion, ScrollSpec, TextStyle, col, icon, row, text};
use rune_kit::{Kit, glyphs};

pub(super) fn banner(s: &State, height: f32, k: &Kit) -> Option<El> {
    let message = s.session.notice();
    if message.is_empty() {
        return None;
    }
    let (title, glyph, colors, role, live) = if s.session.error().is_some() {
        (
            s.labels.status.error,
            &glyphs::WARNING,
            &k.c.danger,
            "alert",
            LiveRegion::Assertive,
        )
    } else {
        (
            s.labels.status.notice,
            &glyphs::INFO,
            &k.c.info,
            "status",
            LiveRegion::Polite,
        )
    };
    let content = col()
        .min_w(0.)
        .grow(1.)
        .gap(3.)
        .child(
            text(title)
                .font(FontRole::Emphasis.or(TextStyle::new(14., 650.)))
                .color(colors.fg),
        )
        .child(
            k.scroll_bar(
                col()
                    .key("notification-body")
                    .w_full()
                    .max_h((height * 0.24).clamp(42., 180.))
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(
                        text(message)
                            .w_full()
                            .min_w(0.)
                            .wrap_anywhere()
                            .font(FontRole::Label.or(TextStyle::new(14., 450.)))
                            .color(*INK)
                            .selectable(true),
                    ),
            ),
        );
    let card = row()
        .w_full()
        .min_w(0.)
        .gap(10.)
        .px(12.)
        .py(10.)
        .radius(8.)
        .fill(colors.bg)
        .border(1., colors.border)
        .role(role)
        .live_region(live)
        .child(
            icon(glyph, 18.)
                .color(colors.icon)
                .shrink_by(0.)
                .a11y_hidden(),
        )
        .child(content)
        .child(
            close_button(k)
                .label(s.labels.status.dismiss)
                .help(s.labels.status.dismiss)
                .on_press(|s: &mut State| s.session.dismiss_notice())
                .build(k)
                .key("dismiss-notification")
                .shrink_by(0.),
        );
    Some(
        col()
            .w_full()
            .min_w(0.)
            .shrink_by(0.)
            .px(16.)
            .py(8.)
            .child(card),
    )
}

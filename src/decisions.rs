//! A compact prompt with a scrolling body and actions that stay within reach.
use crate::theme::*;
use rune::{El, Icon, ScrollSpec, TextStyle, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

pub(super) fn header(glyph: &'static Icon, label: &str, hint: Option<El>) -> El {
    row()
        .w_full()
        .min_w(0.)
        .center_y()
        .gap(9.)
        .flex_wrap()
        .child(
            row()
                .min_w(0.)
                .gap(8.)
                .center_y()
                .child(icon(glyph, 17.).color(*LIGHT).a11y_hidden())
                .child(
                    text(label)
                        .font(FontRole::Emphasis.or(TextStyle::new(13., 600.)))
                        .color(*LIGHT)
                        .wrap_anywhere(),
                ),
        )
        .justify_between()
        .children(hint)
}

pub(super) fn action(label: &str, primary: bool) -> Button {
    Button::new(label)
        .control_size(ControlSize::ExtraLarge)
        .variant(if primary {
            ButtonVariant::Submit
        } else {
            ButtonVariant::Outline
        })
}

pub(super) fn prompt(key: String, content: El, footer: El, k: &Kit) -> El {
    let viewport = col()
        .key(key)
        .w_full()
        .min_h(0.)
        .shrink_by(1.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content.w_full().min_w(0.).padding(22.));
    let card = col()
        .key("decision-card")
        .w_full()
        .max_w(712.)
        .min_w(0.)
        .min_h(0.)
        .shrink_by(1.)
        .fill(*RAIL)
        .radius(15.)
        .border(1., *LINE)
        .child(k.scroll_bar(viewport))
        .child(
            footer
                .w_full()
                .min_w(0.)
                .shrink_by(0.)
                .px(22.)
                .py(16.)
                .border_sides([1., 0., 0., 0.], *LINE),
        );
    col()
        .w_full()
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .center()
        .px(16.)
        .py(12.)
        .child(card)
}

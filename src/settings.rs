//! Shared page layout for the desktop configuration screens.
pub(crate) mod pages;
use crate::{
    navigation::{AGENT, CONNECT, MODELS},
    theme::*,
    view::heading,
};
use rune::{El, Icon, ScrollSpec, TextStyle, col, row, text};
use rune_kit::Kit;

pub(crate) fn glyph(command: &str) -> Option<&'static Icon> {
    match command {
        "agents" => Some(&AGENT),
        "providers" => Some(&CONNECT),
        "models" => Some(&MODELS),
        "voice" => Some(&rune_kit::glyphs::MIC),
        "mcp" => Some(&crate::navigation::SERVERS),
        "skills" => Some(&crate::navigation::SKILLS),
        "diagnostics" => Some(&crate::navigation::DIAGNOSTICS),
        _ => None,
    }
}

pub(crate) fn page(
    title: &str,
    glyph: &'static Icon,
    actions: El,
    toolbar: Option<El>,
    content: El,
    key: String,
    k: &Kit,
) -> El {
    let (title, scope) = title.split_once(" · ").unwrap_or((title, ""));
    let mut name = col()
        .min_w(0.)
        .grow(1.)
        .gap(2.)
        .child(heading(title).max_lines(2));
    if !scope.is_empty() {
        name = name.child(caption(scope).wrap_anywhere());
    }
    let mut header = col()
        .w_full()
        .gap(12.)
        .px(18.)
        .py(14.)
        .border_sides([0., 0., 1., 0.], *LINE)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.)
                .child(tile(glyph))
                .child(name)
                .child(actions),
        );
    if let Some(toolbar) = toolbar {
        header = header.child(toolbar);
    }
    let scroll = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .key(key)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content);
    col()
        .w_full()
        .min_w(0.)
        .grow(1.)
        .min_h(0.)
        .child(header)
        .child(k.scroll_bar(scroll))
}

pub(crate) fn group(title: &str, content: El) -> El {
    let surface = col()
        .w_full()
        .min_w(0.0)
        .gap(14.0)
        .padding(16.0)
        .radius(10.0)
        .fill(*RAIL)
        .border(1.0, *LINE);
    let surface = if title.is_empty() {
        surface
    } else {
        surface.child(text(title).color(*INK).font(TextStyle::new(16.0, 600.0)))
    };
    surface.child(content)
}

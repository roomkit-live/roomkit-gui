//! RoomKit's media palette and shared desktop components.
pub(crate) use crate::typography::FontRole;
use crate::{Typography, state::State};
use rune::{
    Color, El, Icon, Image, ImageCache, SurfaceFit, TextStyle, Tx, col, el, icon, row, text,
};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, PaletteFocus, PaletteSeed};

use std::sync::LazyLock;

fn swatch(rgb: u32) -> Color {
    let channel = |shift: u32| rune::color::srgb_decode(((rgb >> shift) & 255) as f32 / 255.0);
    Color {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.0,
    }
}

// Rendering is synchronous. Scope the tokens to this window, including nested renders.
thread_local! {
    static WINDOW_THEME: std::cell::Cell<(bool, Option<Typography>)> = const { std::cell::Cell::new((false, None)) };
}

pub(crate) fn typography() -> Option<Typography> {
    WINDOW_THEME.get().1
}

pub(crate) fn with_theme<T>(
    light: bool,
    fonts: Option<Typography>,
    render: impl FnOnce() -> T,
) -> T {
    struct Restore((bool, Option<Typography>));
    impl Drop for Restore {
        fn drop(&mut self) {
            WINDOW_THEME.set(self.0);
        }
    }
    let _restore = Restore(WINDOW_THEME.replace((light, fonts)));
    render()
}

pub(crate) struct Swatch(LazyLock<[Color; 2]>);
impl std::ops::Deref for Swatch {
    type Target = Color;
    fn deref(&self) -> &Color {
        &self.0[usize::from(WINDOW_THEME.get().0)]
    }
}

macro_rules! swatches {
    ($($name:ident: $dark:literal, $light:literal;)*) => {$(
        pub(crate) static $name: Swatch = Swatch(LazyLock::new(|| [swatch($dark), swatch($light)]));
    )*};
}

swatches! {
    AMBER: 0xf9bf68, 0x92480c;
    ROSE: 0xfda4af, 0xb42342;
    NAVY: 0x0f172a, 0xf9fafb;
    RAIL: 0x111c31, 0xffffff;
    SLATE: 0x1e293b, 0xf1f2f7;
    LINE: 0x334155, 0xe2e4ea;
    INK: 0xf1f5f9, 0x14151d;
    MUTED: 0x94a3b8, 0x60677c;
    INDIGO: 0x6366f1, 0x5045d8;
    LIGHT: 0xa5b4fc, 0x4e42d2;
    CYAN: 0x06b6d4, 0x167289;
    ACTIVE: 0x263153, 0xeeedfa;
}

pub fn kit() -> Kit {
    let mut k = Kit::from_palette_focus(
        PaletteSeed {
            bg: *NAVY,
            fg: *INK,
            accent: *INDIGO,
        },
        PaletteFocus::Custom(swatch(0x818cf8)),
    );
    if let Some(fonts) = typography() {
        fonts.apply(&mut k);
    }
    k.c.layer_01 = *SLATE;
    k.c.bg_button_neutral = *SLATE;
    k.c.bg_icon_button_contrast = swatch(0x4f46e5);
    k.c.submit_fg = Color::WHITE;
    k.c.submit_icon = Color::WHITE;
    k.metrics.checkbox = Some(rune_kit::CheckboxColors {
        fill: *INDIGO,
        border: *LIGHT,
        mark: Color::WHITE,
        ..rune_kit::CheckboxColors::kit(&k)
    });
    k.c.text_muted = *MUTED;
    k.c.border_base = *LINE;
    k
}

pub struct Brand {
    logo: Image,
    mark: Image,
    providers: std::collections::BTreeMap<&'static str, Image>,
}

impl Brand {
    pub fn load(cache: &ImageCache, light: bool) -> Self {
        let marks: &[(&str, &[u8])] = &[
            ("openai", include_bytes!("../assets/providers/openai.svg")),
            ("google", include_bytes!("../assets/providers/google.png")),
            ("gemini", include_bytes!("../assets/providers/gemini.png")),
            (
                "opencode-go",
                include_bytes!("../assets/providers/opencode-go.svg"),
            ),
            (
                "openrouter",
                include_bytes!("../assets/providers/openrouter.svg"),
            ),
            (
                "anthropic",
                include_bytes!("../assets/providers/anthropic.png"),
            ),
            (
                "llamacpp",
                include_bytes!("../assets/providers/llamacpp.svg"),
            ),
            (
                "huggingface",
                include_bytes!("../assets/providers/huggingface.svg"),
            ),
            ("uzu", include_bytes!("../assets/providers/mirai.png")),
        ];
        // The bundled SVG uses light lettering. Keep the purple mark in either theme.
        let logo = include_str!("../assets/roomkit-logo-for-dark.svg");
        let logo = if light {
            cache.svg(logo.replace("#f1f5f9", "#14151d").into_bytes(), 340., 3.)
        } else {
            cache.svg(logo.as_bytes(), 340., 3.)
        };
        Self {
            providers: marks
                .iter()
                .map(|&(id, bytes)| (id, cache.load_scaled(bytes, 24., 3.)))
                .collect(),
            logo,
            mark: cache.svg(&include_bytes!("../assets/roomkit-mark.svg")[..], 58.0, 3.0),
        }
    }

    pub fn provider(&self, id: &str) -> Option<&Image> {
        self.providers
            .get(if id == "chatgpt" { "openai" } else { id })
    }

    pub fn image(&self, mark: bool, width: f32) -> El {
        let (image, height) = if mark {
            (&self.mark, width)
        } else {
            (&self.logo, width * 32.0 / 128.11)
        };
        el().size(width, height)
            .pixels_fit(image.pixels(), SurfaceFit::Fit)
            .role("img")
            .label("RoomKit")
    }
}

pub(crate) fn caption_font() -> TextStyle {
    FontRole::Caption.or(TextStyle::new(12.0, 450.0))
}

pub fn caption(value: impl Into<String>) -> El {
    text(value.into()).color(*MUTED).font(caption_font()).wrap()
}

/// A non-interactive collection placeholder. Keep the explanation readable in narrow sidebars too.
pub(crate) fn empty_state(mark: &'static Icon, title: &str, explanation: &str) -> El {
    row()
        .w_full()
        .min_w(0.)
        .gap(12.)
        .padding(16.)
        .radius(10.)
        .fill(*RAIL)
        .border(1., *LINE)
        .role("group")
        .child(tile(mark).shrink_by(0.).a11y_hidden())
        .child(
            col()
                .min_w(0.)
                .grow(1.)
                .gap(4.)
                .child(
                    text(title)
                        .font(FontRole::Emphasis.or(TextStyle::new(15., 600.)))
                        .color(*INK)
                        .wrap_anywhere(),
                )
                .child(
                    text(explanation)
                        .font(FontRole::Label.or(TextStyle::new(14., 450.)))
                        .color(*MUTED)
                        .wrap_anywhere(),
                ),
        )
}

pub(crate) fn no_matches(title: &str, k: &Kit) -> El {
    empty_state(
        k.glyph.search,
        title,
        "Try a different search term or clear the search field.",
    )
}

pub fn panel() -> El {
    col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .padding(16.0)
        .radius(12.0)
        .fill(*SLATE)
        .border(1.0, *LINE)
}

/// One focusable target for the label, description and disclosure arrow.
pub fn list_row(
    label: &str,
    detail: &str,
    selected: bool,
    k: &Kit,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    styled_row(label, detail, selected, selected, k, action)
}

/// A list row highlighted by the keyboard, without the check of a current value.
pub fn highlighted_row(
    label: &str,
    detail: &str,
    highlighted: bool,
    k: &Kit,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    styled_row(label, detail, false, highlighted, k, action)
}

fn styled_row(
    label: &str,
    detail: &str,
    checked: bool,
    selected: bool,
    k: &Kit,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let mut copy = col().grow(1.0).min_w(0.0).gap(3.0).child(
        text(label)
            .color(if selected { *LIGHT } else { *INK })
            .font(FontRole::Emphasis.or(TextStyle::new(14.0, 600.0)))
            .wrap(),
    );
    if !detail.is_empty() {
        copy = copy.child(caption(detail));
    }
    let glyph = if checked {
        k.glyph.check
    } else {
        k.glyph.caret_right
    };
    k.interactive(
        row()
            .w_full()
            .min_w(0.0)
            .center_y()
            .gap(10.0)
            .px(14.0)
            .py(10.0)
            .radius(8.0)
            .fill(if selected { *ACTIVE } else { *SLATE })
            .border(1.0, if selected { *INDIGO } else { *LINE }),
    )
    .role("button")
    .label(label)
    .description(detail)
    .focusable(true)
    .on_press(action)
    .child(copy.a11y_hidden())
    .child(
        icon(glyph, 16.0)
            .color(if selected { *LIGHT } else { *MUTED })
            .a11y_hidden(),
    )
}

pub fn primary(label: &str) -> Button {
    Button::new(label)
        .variant(ButtonVariant::Submit)
        .control_size(ControlSize::Large)
}

pub(crate) fn tile(glyph: &'static Icon) -> El {
    el().size(36.0, 36.0)
        .radius(9.0)
        .fill(*ACTIVE)
        .center()
        .child(icon(glyph, 19.0).color(*LIGHT).a11y_hidden())
}

pub(crate) fn section_label(value: &str) -> El {
    text(value)
        .font(FontRole::Emphasis.or(TextStyle::new(13.0, 650.0)))
        .color(*INK)
        .wrap()
}

/// Fit readable 300-point cards into the workspace after accounting for the sheet and list insets.
pub(crate) fn choice_columns(workspace_width: f32) -> usize {
    ((workspace_width - 68.0 + 8.0) / (300.0 + 8.0))
        .floor()
        .max(1.0) as usize
}

pub(crate) fn choice_grid(columns: usize) -> El {
    el().w_full().min_w(0.0).equal_columns(columns).gap(8.0)
}

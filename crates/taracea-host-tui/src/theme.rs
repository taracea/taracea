//! Semantic theme tokens resolved to terminal colors.
//!
//! Apps name roles and states; they never choose a color. The palette maps the
//! ten contract tokens through the resolved theme and the terminal color
//! profile. Mono degrades to attributes, 16 and 256 use indexed ANSI colors and
//! truecolor uses RGB.

use taracea_core::{ColorProfile, Theme};
use taracea_host_core::Token;

use crate::cell::{Attrs, Color, Style};

/// One resolved palette for a theme and color profile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Palette {
    theme: Theme,
    profile: ColorProfile,
    tokens: [Color; 10],
}

impl Palette {
    /// Resolves every semantic token for a theme and color profile.
    #[must_use]
    pub fn resolve(theme: Theme, profile: ColorProfile) -> Self {
        let tokens = if profile == ColorProfile::Mono {
            [Color::Default; 10]
        } else if theme == Theme::Terminal {
            terminal()
        } else {
            match (theme, profile) {
                (Theme::Light, ColorProfile::Ansi16) => light_ansi16(),
                (Theme::Light, ColorProfile::Ansi256) => light_ansi256(),
                (Theme::Light, _) => light_rgb(),
                (Theme::Dark, ColorProfile::Ansi16) => dark_ansi16(),
                (Theme::Dark, ColorProfile::Ansi256) => dark_ansi256(),
                _ => dark_rgb(),
            }
        };
        Self {
            theme,
            profile,
            tokens,
        }
    }

    /// The resolved theme.
    #[must_use]
    pub const fn theme(self) -> Theme {
        self.theme
    }

    /// The resolved color profile.
    #[must_use]
    pub const fn profile(self) -> ColorProfile {
        self.profile
    }

    /// The color resolved for one token.
    #[must_use]
    pub const fn color(self, token: Token) -> Color {
        self.tokens[token.index()]
    }

    /// The page background.
    #[must_use]
    pub const fn surface(self) -> Style {
        Style::colors(Color::Default, self.color(Token::Surface))
    }

    /// A raised panel background.
    #[must_use]
    pub const fn raised(self) -> Style {
        Style::colors(Color::Default, self.color(Token::SurfaceRaised))
    }

    /// Primary text.
    #[must_use]
    pub const fn text(self) -> Style {
        Style::foreground(self.color(Token::Text))
    }

    /// Secondary text.
    #[must_use]
    pub const fn muted(self) -> Style {
        if self.is_mono() {
            Style::new(Attrs::DIM)
        } else {
            Style::foreground(self.color(Token::TextMuted))
        }
    }

    /// A section heading.
    #[must_use]
    pub const fn heading(self) -> Style {
        self.text().with_attrs(Attrs::BOLD)
    }

    /// Transient status text.
    #[must_use]
    pub const fn status(self) -> Style {
        self.muted()
    }

    /// A tab, selected or not.
    #[must_use]
    pub const fn tab(self, selected: bool) -> Style {
        if !selected {
            return self.text().with_attrs(Attrs::BOLD);
        }
        if self.is_mono() {
            Style::new(Attrs::REVERSE.union(Attrs::BOLD))
        } else {
            Style::colors(self.color(Token::AccentText), self.color(Token::Accent))
                .with_attrs(Attrs::BOLD)
        }
    }

    /// The focus ring drawn over a node.
    #[must_use]
    pub const fn focus(self) -> Style {
        if self.is_mono() {
            Style::new(Attrs::REVERSE)
        } else {
            Style::colors(self.color(Token::AccentText), self.color(Token::Focus))
        }
    }

    /// A selected text range.
    #[must_use]
    pub const fn selection(self) -> Style {
        if self.is_mono() {
            Style::new(Attrs::REVERSE)
        } else {
            Style::colors(self.color(Token::Text), self.color(Token::Selection))
        }
    }

    /// Disabled content.
    #[must_use]
    pub const fn disabled(self) -> Style {
        if self.is_mono() {
            Style::new(Attrs::DIM)
        } else {
            Style::foreground(self.color(Token::Disabled))
        }
    }

    /// Errors and destructive actions.
    #[must_use]
    pub const fn danger(self) -> Style {
        if self.is_mono() {
            Style::new(Attrs::BOLD)
        } else {
            Style::foreground(self.color(Token::Danger))
        }
    }

    /// Gives a style the page background when it has none of its own.
    #[must_use]
    pub const fn on_surface(self, style: Style) -> Style {
        if style.bg.is_default() {
            style.with_bg(self.color(Token::Surface))
        } else {
            style
        }
    }

    const fn is_mono(self) -> bool {
        matches!(self.profile, ColorProfile::Mono)
    }
}

const fn terminal() -> [Color; 10] {
    [
        Color::Default,
        Color::Default,
        Color::Default,
        Color::Indexed(8),
        Color::Indexed(12),
        Color::Indexed(0),
        Color::Indexed(9),
        Color::Indexed(12),
        Color::Indexed(8),
        Color::Indexed(8),
    ]
}

const fn light_ansi16() -> [Color; 10] {
    [
        Color::Default,
        Color::Default,
        Color::Indexed(0),
        Color::Indexed(8),
        Color::Indexed(4),
        Color::Indexed(15),
        Color::Indexed(1),
        Color::Indexed(4),
        Color::Indexed(7),
        Color::Indexed(8),
    ]
}

const fn dark_ansi16() -> [Color; 10] {
    [
        Color::Default,
        Color::Default,
        Color::Indexed(15),
        Color::Indexed(7),
        Color::Indexed(12),
        Color::Indexed(0),
        Color::Indexed(9),
        Color::Indexed(12),
        Color::Indexed(8),
        Color::Indexed(7),
    ]
}

const fn light_ansi256() -> [Color; 10] {
    [
        Color::Indexed(255),
        Color::Indexed(231),
        Color::Indexed(235),
        Color::Indexed(243),
        Color::Indexed(33),
        Color::Indexed(231),
        Color::Indexed(160),
        Color::Indexed(33),
        Color::Indexed(153),
        Color::Indexed(245),
    ]
}

const fn dark_ansi256() -> [Color; 10] {
    [
        Color::Indexed(234),
        Color::Indexed(236),
        Color::Indexed(255),
        Color::Indexed(247),
        Color::Indexed(75),
        Color::Indexed(234),
        Color::Indexed(203),
        Color::Indexed(75),
        Color::Indexed(24),
        Color::Indexed(242),
    ]
}

const fn light_rgb() -> [Color; 10] {
    [
        Color::Rgb(246, 247, 249),
        Color::Rgb(255, 255, 255),
        Color::Rgb(28, 33, 40),
        Color::Rgb(90, 102, 114),
        Color::Rgb(11, 99, 206),
        Color::Rgb(255, 255, 255),
        Color::Rgb(180, 35, 24),
        Color::Rgb(11, 99, 206),
        Color::Rgb(207, 227, 255),
        Color::Rgb(152, 162, 173),
    ]
}

const fn dark_rgb() -> [Color; 10] {
    [
        Color::Rgb(15, 20, 25),
        Color::Rgb(23, 29, 36),
        Color::Rgb(230, 237, 243),
        Color::Rgb(154, 167, 179),
        Color::Rgb(76, 154, 255),
        Color::Rgb(8, 17, 26),
        Color::Rgb(255, 123, 114),
        Color::Rgb(76, 154, 255),
        Color::Rgb(31, 58, 95),
        Color::Rgb(92, 103, 115),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_uses_the_host_palette() {
        for profile in [
            ColorProfile::Ansi16,
            ColorProfile::Ansi256,
            ColorProfile::Truecolor,
        ] {
            let palette = Palette::resolve(Theme::Terminal, profile);
            assert_eq!(palette.color(Token::Surface), Color::Default);
            assert_eq!(palette.color(Token::Text), Color::Default);
            assert_eq!(palette.color(Token::Accent), Color::Indexed(12));
        }
    }

    #[test]
    fn mono_has_no_colors_and_uses_attributes() {
        let palette = Palette::resolve(Theme::Dark, ColorProfile::Mono);
        for token in Token::ALL {
            assert_eq!(palette.color(token), Color::Default);
        }
        assert_eq!(palette.muted().attrs, Attrs::DIM);
        assert_eq!(palette.focus(), Style::new(Attrs::REVERSE));
        assert!(palette.heading().attrs.contains(Attrs::BOLD));
    }

    #[test]
    fn sixteen_and_256_stay_inside_their_palette() {
        for theme in [Theme::Light, Theme::Dark] {
            let ansi16 = Palette::resolve(theme, ColorProfile::Ansi16);
            for token in Token::ALL {
                match ansi16.color(token) {
                    Color::Default | Color::Indexed(0..=15) => {}
                    other => panic!("{token:?} left the 16-color palette: {other:?}"),
                }
            }
            let ansi256 = Palette::resolve(theme, ColorProfile::Ansi256);
            for token in Token::ALL {
                assert!(matches!(
                    ansi256.color(token),
                    Color::Default | Color::Indexed(_)
                ));
            }
        }
    }

    #[test]
    fn truecolor_light_and_dark_differ() {
        let light = Palette::resolve(Theme::Light, ColorProfile::Truecolor);
        let dark = Palette::resolve(Theme::Dark, ColorProfile::Truecolor);
        assert_eq!(light.color(Token::Surface), Color::Rgb(246, 247, 249));
        assert_eq!(dark.color(Token::Surface), Color::Rgb(15, 20, 25));
        assert_ne!(light.color(Token::Text), dark.color(Token::Text));
    }

    #[test]
    fn a_selected_tab_uses_accent_and_accent_text() {
        let palette = Palette::resolve(Theme::Dark, ColorProfile::Truecolor);
        let style = palette.tab(true);
        assert_eq!(style.fg, palette.color(Token::AccentText));
        assert_eq!(style.bg, palette.color(Token::Accent));
    }
}

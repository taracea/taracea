//! The environment a host gives an app.

use std::fmt;

/// The medium an app runs in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Platform {
    /// A terminal.
    #[default]
    Tui,
    /// A browser document.
    Web,
    /// A native window.
    Desktop,
    /// A host used for tests and conformance.
    Headless,
}

impl Platform {
    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tui => "tui",
            Self::Web => "web",
            Self::Desktop => "desktop",
            Self::Headless => "headless",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A theme resolved by the host.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Theme {
    /// Light surfaces.
    #[default]
    Light,
    /// Dark surfaces.
    Dark,
    /// The terminal palette.
    Terminal,
}

impl Theme {
    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Terminal => "terminal",
        }
    }
}

/// The color depth the host can render.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ColorProfile {
    /// Monochrome.
    Mono,
    /// Sixteen ANSI colors.
    Ansi16,
    /// 256 ANSI colors.
    Ansi256,
    /// 24-bit terminal color.
    Truecolor,
    /// sRGB on a pixel host.
    #[default]
    Srgb,
}

impl ColorProfile {
    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Ansi16 => "ansi16",
            Self::Ansi256 => "ansi256",
            Self::Truecolor => "truecolor",
            Self::Srgb => "srgb",
        }
    }
}

/// Optional abilities of the medium.
///
/// These are not platform grants: identity, operation grants and signatures
/// belong to the embedder. A feature is a promise; a host that sets one must
/// implement it or fail its conformance suite.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HostFeatures {
    /// Pointer enter/leave transitions.
    pub hover: bool,
    /// Pointer position and movement.
    pub pointer: bool,
    /// Write text and host-owned paste.
    pub clipboard: bool,
    /// Host-owned modal dialogs.
    pub dialogs: bool,
    /// An accessibility tree is exposed.
    pub screen_reader: bool,
}

impl HostFeatures {
    /// The default feature set for a platform.
    ///
    /// TUI clipboard stays `false` until the host verifies OSC 52 support.
    #[must_use]
    pub const fn for_platform(platform: Platform) -> Self {
        match platform {
            Platform::Web | Platform::Desktop => Self {
                hover: true,
                pointer: true,
                clipboard: true,
                dialogs: true,
                screen_reader: true,
            },
            Platform::Tui => Self {
                hover: true,
                pointer: true,
                clipboard: false,
                dialogs: false,
                screen_reader: false,
            },
            Platform::Headless => Self {
                hover: false,
                pointer: false,
                clipboard: false,
                dialogs: false,
                screen_reader: false,
            },
        }
    }
}

/// A size in logical units.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Size {
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Size {
    /// Creates a size.
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// The advance and height of one terminal cell.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CellMetrics {
    /// Cell width in logical units.
    pub width: f32,
    /// Cell height in logical units.
    pub height: f32,
}

impl CellMetrics {
    /// Creates cell metrics.
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// The environment passed to `init` and every `dispatch`.
#[derive(Clone, PartialEq, Debug)]
pub struct Context {
    /// The medium.
    pub platform: Platform,
    /// The content viewport, excluding a TUI status line.
    pub viewport: Size,
    /// Logical-to-physical scale; `1.0` in a terminal.
    pub scale: f32,
    /// Resolved theme.
    pub theme: Theme,
    /// Abilities of the medium.
    pub host_features: HostFeatures,
    /// Color depth the host can render.
    pub color: ColorProfile,
    /// Present exactly on a terminal.
    pub cell: Option<CellMetrics>,
    /// The user asked for reduced motion.
    pub reduced_motion: bool,
}

impl Context {
    /// Creates a context with the platform defaults.
    #[must_use]
    pub fn new(platform: Platform, viewport: Size) -> Self {
        let (theme, color, cell) = match platform {
            Platform::Tui => (
                Theme::Terminal,
                ColorProfile::Ansi256,
                Some(CellMetrics::new(8.0, 16.0)),
            ),
            Platform::Web | Platform::Desktop => (Theme::Light, ColorProfile::Srgb, None),
            Platform::Headless => (Theme::Light, ColorProfile::Mono, None),
        };
        Self {
            platform,
            viewport,
            scale: 1.0,
            theme,
            host_features: HostFeatures::for_platform(platform),
            color,
            cell,
            reduced_motion: false,
        }
    }

    /// Whether the medium is a terminal.
    #[must_use]
    pub const fn is_tui(&self) -> bool {
        matches!(self.platform, Platform::Tui)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tui_uses_terminal_defaults() {
        let context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
        assert_eq!(context.theme, Theme::Terminal);
        assert_eq!(context.color, ColorProfile::Ansi256);
        assert!(context.cell.is_some());
        assert!(context.host_features.pointer);
        assert!(context.host_features.hover);
        assert!(!context.host_features.clipboard);
        assert!(context.is_tui());
    }

    #[test]
    fn web_enables_pointer_features() {
        let context = Context::new(Platform::Web, Size::new(800.0, 600.0));
        assert!(context.host_features.hover);
        assert!(context.host_features.pointer);
        assert!(context.host_features.screen_reader);
        assert_eq!(context.color, ColorProfile::Srgb);
        assert!(context.cell.is_none());
    }

    #[test]
    fn headless_is_not_a_degraded_tui() {
        let context = Context::new(Platform::Headless, Size::new(80.0, 24.0));
        assert_eq!(context.platform, Platform::Headless);
        assert!(!context.is_tui());
        assert!(context.cell.is_none());
    }
}

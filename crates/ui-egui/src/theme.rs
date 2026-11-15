//! Colours for every panel. Widgets take their colours from [`Tokens`] and never hard-code one.

use egui::Color32;

/// The palette one theme (light or dark) paints with.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    /// The window behind the panels.
    pub bg: Color32,
    /// Ribbon, tree and properties panels.
    pub panel: Color32,
    /// Behind the style drawing.
    pub canvas: Color32,
    pub text: Color32,
    /// Secondary text: hints, units, disabled items.
    pub muted: Color32,
    /// The selection and the active ribbon tab.
    pub accent: Color32,
    pub error: Color32,
    pub border: Color32,
}

impl Tokens {
    pub const fn light() -> Self {
        Tokens {
            dark: false,
            bg: Color32::from_rgb(0xEE, 0xF0, 0xF3),
            panel: Color32::from_rgb(0xF8, 0xF9, 0xFA),
            canvas: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            text: Color32::from_rgb(0x1F, 0x23, 0x28),
            muted: Color32::from_rgb(0x6A, 0x73, 0x7D),
            accent: Color32::from_rgb(0x1F, 0x6F, 0xEB),
            error: Color32::from_rgb(0xCF, 0x22, 0x2E),
            border: Color32::from_rgb(0xD0, 0xD7, 0xDE),
        }
    }

    pub const fn dark() -> Self {
        Tokens {
            dark: true,
            bg: Color32::from_rgb(0x16, 0x1B, 0x22),
            panel: Color32::from_rgb(0x1E, 0x24, 0x2C),
            canvas: Color32::from_rgb(0x0D, 0x11, 0x17),
            text: Color32::from_rgb(0xE6, 0xED, 0xF3),
            muted: Color32::from_rgb(0x8B, 0x94, 0x9E),
            accent: Color32::from_rgb(0x4C, 0x9A, 0xFF),
            error: Color32::from_rgb(0xF8, 0x51, 0x49),
            border: Color32::from_rgb(0x30, 0x36, 0x3D),
        }
    }
}

impl Default for Tokens {
    fn default() -> Self {
        Self::light()
    }
}

impl Tokens {
    /// Install these colours as egui's visuals for their theme, and pick that theme.
    pub fn apply(&self, ctx: &egui::Context) {
        let theme = if self.dark { egui::Theme::Dark } else { egui::Theme::Light };
        let mut v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = self.panel;
        v.window_fill = self.panel;
        v.extreme_bg_color = self.canvas;
        v.faint_bg_color = self.bg;
        v.hyperlink_color = self.accent;
        v.error_fg_color = self.error;
        v.selection.bg_fill = self.accent.gamma_multiply(0.35);
        v.widgets.noninteractive.bg_stroke.color = self.border;
        ctx.set_visuals_of(theme, v);
        ctx.set_theme(theme);
    }

    /// The elevation drawing's colours for this theme. In the dark theme the outlines, symbols and
    /// dimensions turn light so they stay readable on the dark canvas.
    pub fn palette(&self) -> framecraft_render::Palette {
        use framecraft_render::Color;
        let rgb = |c: Color32| Color::rgb(c.r(), c.g(), c.b());
        let light = framecraft_render::Palette::default();
        if !self.dark {
            return framecraft_render::Palette { selection: rgb(self.accent), ..light };
        }
        framecraft_render::Palette {
            frame: Color::rgb(0x4a, 0x51, 0x5a),
            sash: Color::rgb(0x5c, 0x64, 0x6e),
            bead: Color::rgb(0x6c, 0x74, 0x7e),
            outline: Color::rgb(0xc9, 0xd1, 0xd9),
            glass: Color::rgb(0x2b, 0x4a, 0x63),
            symbol: Color::rgb(0xc9, 0xd1, 0xd9),
            dimension: rgb(self.text),
            selection: rgb(self.accent),
        }
    }
}

#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;

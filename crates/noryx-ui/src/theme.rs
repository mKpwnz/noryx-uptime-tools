use crate::*;
use gpui::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Blue,
    Lime,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Typography {
    #[default]
    Exo2,
    System,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub dark: bool,
    pub accent: Accent,
    pub typography: Typography,
    pub islands: bool,
}
impl Global for Theme {}

impl Theme {
    pub fn new(dark: bool, accent: Accent) -> Self {
        Self {
            dark,
            accent,
            typography: Typography::Exo2,
            islands: false,
        }
    }
    pub fn with_typography(mut self, typography: Typography) -> Self {
        self.typography = typography;
        self
    }
    pub fn font_family(self) -> &'static str {
        self.font_profile().family
    }
    pub fn font_profile(self) -> crate::fonts::FontProfile {
        match self.typography {
            Typography::Exo2 => crate::fonts::EXO2,
            Typography::System => crate::fonts::SYSTEM,
        }
    }
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>()
            .copied()
            .unwrap_or(Self::new(true, Accent::Blue))
    }
    pub fn canvas(self) -> u32 {
        if self.dark { 0x0C0E12 } else { 0xECEEF3 }
    }
    pub fn foreground(self) -> u32 {
        if self.dark { 0xF2F4F8 } else { 0x20242C }
    }
    pub fn input(self) -> u32 {
        if self.dark { 0x272B34 } else { 0xFFFFFF }
    }
    pub fn resolve(self, token: u32) -> u32 {
        if self.accent == Accent::Lime {
            match token {
                0x1FA0F8 => return 0xB6FF59,
                0x066CB2 => return 0x3F7B00,
                ACCENT => return if self.dark { 0xA1FB1A } else { 0x3E7E00 },
                ACCENT_TEXT => return if self.dark { 0xB6FF59 } else { 0x356A00 },
                ACCENT_BG => return if self.dark { 0x23360D } else { 0xE9F7D8 },
                _ => {}
            }
        }
        if self.dark {
            match token {
                BG => 0x191C22,
                ACCENT_TEXT => 0x60C1FF,
                SIDEBAR => self.canvas(),
                SURFACE => 0x272B34,
                BORDER => 0x414854,
                TEXT => self.foreground(),
                MUTED => 0xA9B3C2,
                HOVER if self.islands => 0x303845,
                0x30313B if self.islands => 0x282f39,
                0x2C2C32 => 0x343A45,
                0x26272F | 0x30313B => 0x292E37,
                0x535566 => 0x777F90,
                ACCENT_BG => 0x1D3B53,
                0x06351D | 0x042113 => 0x0F3021,
                0x400706 | 0x290404 => 0x371D24,
                0x352700 => 0x493D24,
                0x5BEBA3 => 0x8DE4B3,
                0xF59290 => 0xFFB4BA,
                _ => token,
            }
        } else {
            match token {
                BG => 0xFFFFFF,
                SIDEBAR => self.canvas(),
                SURFACE => 0xF2F4F8,
                BORDER => 0xD4D9E3,
                TEXT => self.foreground(),
                MUTED => 0x556173,
                0x2C2C32 => 0xDCE3ED,
                0x26272F | 0x30313B => 0xDCE3ED,
                0x535566 => 0x8B93A2,
                ACCENT => 0x0675C1,
                ACCENT_TEXT => 0x0566A9,
                ACCENT_BG => 0xDEEFFB,
                0x06351D | 0x042113 => 0xDDF2E5,
                0x5BEBA3 => 0x17643A,
                0x400706 | 0x290404 => 0xFBE2E6,
                0xF59290 => 0xA2293A,
                0x352700 => 0xFFF0CB,
                0xFFDB7E => 0x775600,
                _ => token,
            }
        }
    }
    pub fn color(self, token: u32) -> Hsla {
        let value = self.resolve(token);
        if value > 0xFFFFFF {
            rgba(value).into()
        } else {
            gpui::rgb(value).into()
        }
    }
    pub fn rgb(self, token: u32) -> Hsla {
        self.color(token)
    }
}

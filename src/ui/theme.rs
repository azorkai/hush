use egui::{Color32, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(0x3a, 0x76, 0xf0);

pub struct Palette {
    pub sidebar: Color32,
    pub canvas: Color32,
    pub header: Color32,
    pub bubble_in: Color32,
    pub bubble_out: Color32,
    pub text_in: Color32,
    pub text_out: Color32,
    pub muted: Color32,
    pub selected: Color32,
    pub hover: Color32,
    pub divider: Color32,
}

pub fn palette(visuals: &Visuals) -> Palette {
    if visuals.dark_mode {
        Palette {
            sidebar: Color32::from_rgb(0x1b, 0x1c, 0x1f),
            canvas: Color32::from_rgb(0x12, 0x13, 0x15),
            header: Color32::from_rgb(0x1b, 0x1c, 0x1f),
            bubble_in: Color32::from_rgb(0x2b, 0x2d, 0x31),
            bubble_out: ACCENT,
            text_in: Color32::from_rgb(0xe9, 0xe9, 0xeb),
            text_out: Color32::WHITE,
            muted: Color32::from_rgb(0x8e, 0x90, 0x96),
            selected: Color32::from_rgb(0x2e, 0x31, 0x38),
            hover: Color32::from_rgb(0x25, 0x27, 0x2b),
            divider: Color32::from_rgb(0x2a, 0x2b, 0x2f),
        }
    } else {
        Palette {
            sidebar: Color32::from_rgb(0xf6, 0xf6, 0xf7),
            canvas: Color32::WHITE,
            header: Color32::from_rgb(0xfb, 0xfb, 0xfc),
            bubble_in: Color32::from_rgb(0xe9, 0xe9, 0xeb),
            bubble_out: ACCENT,
            text_in: Color32::from_rgb(0x1b, 0x1b, 0x1d),
            text_out: Color32::WHITE,
            muted: Color32::from_rgb(0x6b, 0x6d, 0x72),
            selected: Color32::from_rgb(0xdd, 0xe3, 0xf0),
            hover: Color32::from_rgb(0xec, 0xed, 0xf0),
            divider: Color32::from_rgb(0xe3, 0xe3, 0xe6),
        }
    }
}

/// A stable, readable avatar color per name.
pub fn avatar_color(seed: u64) -> Color32 {
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(0xc8, 0x55, 0x4a),
        Color32::from_rgb(0xb0, 0x6a, 0x1f),
        Color32::from_rgb(0x5a, 0x8a, 0x2e),
        Color32::from_rgb(0x1f, 0x86, 0x7a),
        Color32::from_rgb(0x2f, 0x6f, 0xb8),
        Color32::from_rgb(0x6a, 0x55, 0xc2),
        Color32::from_rgb(0xa8, 0x4b, 0x99),
        Color32::from_rgb(0x5d, 0x6b, 0x7a),
    ];
    COLORS[(seed % COLORS.len() as u64) as usize]
}

/// Color for a sender's name inside group chats.
pub fn name_color(seed: u64, dark: bool) -> Color32 {
    let c = avatar_color(seed);
    if dark {
        c.gamma_multiply(1.0).lerp_to_gamma(Color32::WHITE, 0.35)
    } else {
        c
    }
}

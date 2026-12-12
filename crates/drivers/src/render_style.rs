use serde::{Deserialize, Serialize};
use skia_safe::Color4f;

pub const DEFAULT_RENDER_PRESET: &str = "editorial_light";
pub const DEFAULT_BODY_LAYOUT: &str = "editorial";
pub const DEFAULT_CANVAS_WIDTH_PX: u32 = 440;
pub const MIN_CANVAS_WIDTH_PX: u32 = 340;
pub const MAX_CANVAS_WIDTH_PX: u32 = 560;
pub const DEFAULT_CARD_RADIUS: u32 = 12;
pub const DEFAULT_FONT_SIZE: u32 = 16;
pub const DEFAULT_WATERMARK_OPACITY: f32 = 0.06;
pub const DEFAULT_WATERMARK_FONT_SIZE: u32 = 30;
pub const DEFAULT_WATERMARK_ANGLE: f32 = -24.0;
pub const DEFAULT_WATERMARK_TILE: u32 = 280;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RenderStyleConfig {
    /// 主题预设: editorial_light | sunset_warm | mint_fresh | midnight_glass | classic
    pub preset: String,
    /// 正文排版风格: editorial (刊物直排，去气泡套娃) | bubble (精致浅底气泡)
    pub body_layout: String,
    /// 画布逻辑宽度（340..=560，默认 440）
    pub canvas_width_px: u32,
    /// 背景起点色 (#RRGGBB)，留空按预设
    pub bg_start_color: String,
    /// 背景终点色 (#RRGGBB)，留空按预设
    pub bg_end_color: String,
    /// 主卡片背景色 (#RRGGBB)，留空按预设
    pub card_bg_color: String,
    /// 内容衬底/气泡背景色 (#RRGGBB)，留空按预设
    pub bubble_bg_color: String,
    /// 主题强调色 (#RRGGBB)，留空按预设
    pub accent_color: String,
    /// 正文文字色 (#RRGGBB)，留空按预设
    pub text_color: String,
    /// 辅助信息色 (#RRGGBB)，留空按预设
    pub meta_color: String,
    /// 卡片圆角（0..=24，默认 12）
    pub card_radius: u32,
    /// 正文字号（13..=22，默认 16）
    pub font_size: u32,
    /// 是否显示主卡片顶部极细强调线（默认关闭，保持纯净）
    pub show_accent_bar: bool,
    /// 是否显示右上角极简身份标（实名/匿名）
    pub show_header_badge: bool,
    /// 是否显示卡片底部刊物落款栏
    pub show_footer: bool,
    /// 自定义页脚落款文案（留空时回退到水印文本或 OQQWall）
    pub footer_text: String,
    /// 水印透明度（0.02..=0.40，默认 0.06）
    pub watermark_opacity: f32,
    /// 水印字号（16..=64，默认 30）
    pub watermark_font_size: u32,
    /// 水印角度（-60..=60，默认 -24）
    pub watermark_angle: f32,
    /// 水印平铺间距（140..=480，默认 280）
    pub watermark_tile: u32,
}

impl Default for RenderStyleConfig {
    fn default() -> Self {
        Self {
            preset: DEFAULT_RENDER_PRESET.to_string(),
            body_layout: DEFAULT_BODY_LAYOUT.to_string(),
            canvas_width_px: DEFAULT_CANVAS_WIDTH_PX,
            bg_start_color: String::new(),
            bg_end_color: String::new(),
            card_bg_color: String::new(),
            bubble_bg_color: String::new(),
            accent_color: String::new(),
            text_color: String::new(),
            meta_color: String::new(),
            card_radius: DEFAULT_CARD_RADIUS,
            font_size: DEFAULT_FONT_SIZE,
            show_accent_bar: false,
            show_header_badge: true,
            show_footer: true,
            footer_text: String::new(),
            watermark_opacity: DEFAULT_WATERMARK_OPACITY,
            watermark_font_size: DEFAULT_WATERMARK_FONT_SIZE,
            watermark_angle: DEFAULT_WATERMARK_ANGLE,
            watermark_tile: DEFAULT_WATERMARK_TILE,
        }
    }
}

impl RenderStyleConfig {
    pub fn normalized(&self) -> Self {
        let preset = normalize_preset_name(&self.preset).to_string();
        let body_layout = normalize_body_layout(&self.body_layout).to_string();
        let canvas_width_px = if self.canvas_width_px == 0 {
            DEFAULT_CANVAS_WIDTH_PX
        } else {
            self.canvas_width_px
                .clamp(MIN_CANVAS_WIDTH_PX, MAX_CANVAS_WIDTH_PX)
        };
        let card_radius = self.card_radius.clamp(0, 24);
        let font_size = if self.font_size == 0 {
            DEFAULT_FONT_SIZE
        } else {
            self.font_size.clamp(13, 22)
        };
        let watermark_opacity =
            if !self.watermark_opacity.is_finite() || self.watermark_opacity <= 0.0 {
                DEFAULT_WATERMARK_OPACITY
            } else {
                self.watermark_opacity.clamp(0.02, 0.40)
            };
        let watermark_font_size = if self.watermark_font_size == 0 {
            DEFAULT_WATERMARK_FONT_SIZE
        } else {
            self.watermark_font_size.clamp(16, 64)
        };
        let watermark_angle = if !self.watermark_angle.is_finite() {
            DEFAULT_WATERMARK_ANGLE
        } else {
            self.watermark_angle.clamp(-60.0, 60.0)
        };
        let watermark_tile = if self.watermark_tile == 0 {
            DEFAULT_WATERMARK_TILE
        } else {
            self.watermark_tile.clamp(140, 480)
        };
        Self {
            preset,
            body_layout,
            canvas_width_px,
            bg_start_color: normalize_optional_hex(&self.bg_start_color),
            bg_end_color: normalize_optional_hex(&self.bg_end_color),
            card_bg_color: normalize_optional_hex(&self.card_bg_color),
            bubble_bg_color: normalize_optional_hex(&self.bubble_bg_color),
            accent_color: normalize_optional_hex(&self.accent_color),
            text_color: normalize_optional_hex(&self.text_color),
            meta_color: normalize_optional_hex(&self.meta_color),
            card_radius,
            font_size,
            show_accent_bar: self.show_accent_bar,
            show_header_badge: self.show_header_badge,
            show_footer: self.show_footer,
            footer_text: self.footer_text.trim().chars().take(48).collect(),
            watermark_opacity,
            watermark_font_size,
            watermark_angle,
            watermark_tile,
        }
    }

    pub fn resolve_palette(&self) -> ResolvedRenderPalette {
        let normalized = self.normalized();
        let base = preset_base_palette(&normalized.preset);
        let bg_start = parse_hex_color(&normalized.bg_start_color).unwrap_or(base.bg_start);
        let bg_end = parse_hex_color(&normalized.bg_end_color).unwrap_or(base.bg_end);
        let card_bg = parse_hex_color(&normalized.card_bg_color).unwrap_or(base.card_bg);
        let bubble_bg = parse_hex_color(&normalized.bubble_bg_color).unwrap_or(base.bubble_bg);
        let accent = parse_hex_color(&normalized.accent_color).unwrap_or(base.accent);
        let text = parse_hex_color(&normalized.text_color).unwrap_or(base.text);
        let meta = parse_hex_color(&normalized.meta_color).unwrap_or(base.meta);
        let is_dark = relative_luminance(card_bg) < 0.35;

        let border = if is_dark {
            Color4f::new(1.0, 1.0, 1.0, 0.10)
        } else {
            Color4f::new(0.09, 0.09, 0.10, 0.08)
        };
        let divider = if is_dark {
            Color4f::new(1.0, 1.0, 1.0, 0.08)
        } else {
            Color4f::new(0.09, 0.09, 0.10, 0.07)
        };
        let muted = mix_color(meta, card_bg, 0.24);
        let comment_bg = if is_dark {
            mix_color(card_bg, Color4f::new(1.0, 1.0, 1.0, 1.0), 0.04)
        } else {
            mix_color(card_bg, text, 0.03)
        };
        let comment_border = with_alpha(accent, if is_dark { 0.55 } else { 0.45 });
        let badge_bg = if is_dark {
            Color4f::new(1.0, 1.0, 1.0, 0.04)
        } else {
            Color4f::new(0.09, 0.09, 0.10, 0.03)
        };
        let badge_border = if is_dark {
            Color4f::new(1.0, 1.0, 1.0, 0.16)
        } else {
            Color4f::new(0.09, 0.09, 0.10, 0.14)
        };
        let watermark_color = if is_dark {
            Color4f::new(1.0, 1.0, 1.0, normalized.watermark_opacity)
        } else {
            Color4f::new(0.10, 0.10, 0.12, normalized.watermark_opacity)
        };

        ResolvedRenderPalette {
            is_classic: normalized.preset == "classic",
            is_editorial_body: normalized.preset != "classic"
                && normalized.body_layout == "editorial",
            is_dark,
            bg_start,
            bg_end,
            card_bg,
            bubble_bg,
            accent,
            accent_soft: mix_color(accent, card_bg, 0.35),
            border,
            divider,
            text,
            meta,
            muted,
            comment_bg,
            comment_border,
            badge_bg,
            badge_border,
            watermark_color,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ResolvedRenderPalette {
    pub is_classic: bool,
    pub is_editorial_body: bool,
    pub is_dark: bool,
    pub bg_start: Color4f,
    pub bg_end: Color4f,
    pub card_bg: Color4f,
    pub bubble_bg: Color4f,
    pub accent: Color4f,
    pub accent_soft: Color4f,
    pub border: Color4f,
    pub divider: Color4f,
    pub text: Color4f,
    pub meta: Color4f,
    pub muted: Color4f,
    pub comment_bg: Color4f,
    pub comment_border: Color4f,
    pub badge_bg: Color4f,
    pub badge_border: Color4f,
    pub watermark_color: Color4f,
}

struct PresetColors {
    bg_start: Color4f,
    bg_end: Color4f,
    card_bg: Color4f,
    bubble_bg: Color4f,
    accent: Color4f,
    text: Color4f,
    meta: Color4f,
}

pub fn normalize_body_layout(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "bubble" | "card" => "bubble",
        _ => DEFAULT_BODY_LAYOUT,
    }
}

pub fn normalize_preset_name(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "mint_fresh" | "mint" | "celadon" => "mint_fresh",
        "sunset_warm" | "sunset" | "ivory" => "sunset_warm",
        "midnight_glass" | "midnight" | "dark" | "obsidian" => "midnight_glass",
        "classic" => "classic",
        _ => DEFAULT_RENDER_PRESET,
    }
}

fn preset_base_palette(preset: &str) -> PresetColors {
    match normalize_preset_name(preset) {
        // 青瓷素雅：克制的灰绿石面与黛青墨色
        "mint_fresh" => PresetColors {
            bg_start: hex_color(0xEDF1EF),
            bg_end: hex_color(0xE6ECE9),
            card_bg: hex_color(0xFFFFFF),
            bubble_bg: hex_color(0xF5F7F6),
            accent: hex_color(0x2D5D53),
            text: hex_color(0x14201D),
            meta: hex_color(0x647570),
        },
        // 宣纸暖调：温润书页纸感与沉稳赤陶墨色
        "sunset_warm" => PresetColors {
            bg_start: hex_color(0xF4EFE7),
            bg_end: hex_color(0xECE5DA),
            card_bg: hex_color(0xFCFBF8),
            bubble_bg: hex_color(0xF5F1E9),
            accent: hex_color(0x8B5A3C),
            text: hex_color(0x1F1B17),
            meta: hex_color(0x7B7166),
        },
        // 深墨画廊：高级哑光石墨黑与冷银灰层级
        "midnight_glass" => PresetColors {
            bg_start: hex_color(0x0B0C0E),
            bg_end: hex_color(0x111317),
            card_bg: hex_color(0x16181D),
            bubble_bg: hex_color(0x1E2128),
            accent: hex_color(0xD4D4D8),
            text: hex_color(0xF4F4F5),
            meta: hex_color(0x8E929B),
        },
        // 经典气泡：保持原版风格兼容
        "classic" => PresetColors {
            bg_start: hex_color(0xF2F2F2),
            bg_end: hex_color(0xF2F2F2),
            card_bg: hex_color(0xF2F2F2),
            bubble_bg: hex_color(0xFFFFFF),
            accent: hex_color(0x3F3F46),
            text: hex_color(0x111111),
            meta: hex_color(0x666666),
        },
        // 素白刊物（默认）：极简石膏浅灰衬托纯粹白纸与深墨排版
        _ => PresetColors {
            bg_start: hex_color(0xF3F3F1),
            bg_end: hex_color(0xECECE9),
            card_bg: hex_color(0xFFFFFF),
            bubble_bg: hex_color(0xF7F7F5),
            accent: hex_color(0x18181B),
            text: hex_color(0x111113),
            meta: hex_color(0x71717A),
        },
    }
}

pub fn hex_color(hex: u32) -> Color4f {
    let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
    let b = (hex & 0xFF) as f32 / 255.0;
    Color4f::new(r, g, b, 1.0)
}

pub fn with_alpha(color: Color4f, alpha: f32) -> Color4f {
    Color4f::new(color.r, color.g, color.b, alpha.clamp(0.0, 1.0))
}

pub fn mix_color(a: Color4f, b: Color4f, t: f32) -> Color4f {
    let t = t.clamp(0.0, 1.0);
    Color4f::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

fn relative_luminance(c: Color4f) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

pub fn parse_hex_color(raw: &str) -> Option<Color4f> {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let hex = u32::from_str_radix(trimmed, 16).ok()?;
    Some(hex_color(hex))
}

fn normalize_optional_hex(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!("#{}", trimmed.to_ascii_uppercase())
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_preset_and_clamps_ranges() {
        let cfg = RenderStyleConfig {
            preset: "DARK".to_string(),
            body_layout: "BUBBLE".to_string(),
            canvas_width_px: 999,
            bg_start_color: "112233".to_string(),
            bg_end_color: "invalid".to_string(),
            card_radius: 40,
            font_size: 40,
            watermark_opacity: 2.0,
            watermark_font_size: 4,
            watermark_angle: -120.0,
            watermark_tile: 20,
            ..RenderStyleConfig::default()
        }
        .normalized();

        assert_eq!(cfg.preset, "midnight_glass");
        assert_eq!(cfg.body_layout, "bubble");
        assert_eq!(cfg.canvas_width_px, MAX_CANVAS_WIDTH_PX);
        assert_eq!(cfg.bg_start_color, "#112233");
        assert_eq!(cfg.bg_end_color, "");
        assert_eq!(cfg.card_radius, 24);
        assert_eq!(cfg.font_size, 22);
        assert!((cfg.watermark_opacity - 0.40).abs() < 1e-6);
        assert_eq!(cfg.watermark_font_size, 16);
        assert!((cfg.watermark_angle - (-60.0)).abs() < 1e-6);
        assert_eq!(cfg.watermark_tile, 140);
    }

    #[test]
    fn dark_preset_resolves_light_watermark_and_dark_flag() {
        let palette = RenderStyleConfig {
            preset: "midnight_glass".to_string(),
            ..RenderStyleConfig::default()
        }
        .resolve_palette();
        assert!(palette.is_dark);
        assert!(!palette.is_classic);
        assert!(palette.watermark_color.r > 0.9);
    }
}

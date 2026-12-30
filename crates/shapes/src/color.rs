//! Colours: the accent taken from the wallpaper and the palettes built from it.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: ((hex >> 16) & 255) as f32 / 255.0, g: ((hex >> 8) & 255) as f32 / 255.0, b: (hex & 255) as f32 / 255.0, a: 1.0 }
}

impl Color {
    pub const WHITE: Color = rgb(0xffffff);
    pub const BLACK: Color = rgb(0);
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
    pub fn luminance(self) -> f32 {
        let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn hsl(self) -> (f32, f32, f32) {
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        let (l, d) = ((mx + mn) / 2.0, mx - mn);
        if d < 1e-5 {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let h = if mx == self.r {
            ((self.g - self.b) / d).rem_euclid(6.0)
        } else if mx == self.g {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };
        (h * 60.0, s.min(1.0), l)
    }
    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r, g, b) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        Color { r: r + m, g: g + m, b: b + m, a: 1.0 }
    }
    pub fn hex(self) -> String {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", q(self.r), q(self.g), q(self.b))
    }
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.trim().trim_start_matches('#');
        (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(rgb)
    }
}

/// The hue covering the most of an image, weighted towards colours that read as colours.
/// `None` for a grey image.
pub fn accent(rgba: &[u8]) -> Option<Color> {
    let mut w = [0f32; 36];
    let mut sum = [(0f32, 0f32, 0f32); 36];
    let mut n = 0f32;
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
        let c = Color { r: p[0] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[2] as f32 / 255.0, a: 1.0 };
        let (h, s, l) = c.hsl();
        n += 1.0;
        let k = s * (1.0 - (2.0 * l - 1.0).abs()).powf(0.7);
        if k < 0.06 {
            continue;
        }
        let i = (h / 10.0) as usize % 36;
        w[i] += k;
        sum[i].0 += c.r * k;
        sum[i].1 += c.g * k;
        sum[i].2 += c.b * k;
    }
    let smooth = |i: usize| w[i] + 0.6 * (w[(i + 1) % 36] + w[(i + 35) % 36]);
    let i = (0..36).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b)))?;
    if w[i] < n * 0.004 || w[i] == 0.0 {
        return None;
    }
    let c = Color { r: sum[i].0 / w[i], g: sum[i].1 / w[i], b: sum[i].2 / w[i], a: 1.0 };
    Some(vivid(c))
}

/// Same hue, in the range where it works as an accent on dark and light glass.
pub fn vivid(c: Color) -> Color {
    let (h, s, l) = c.hsl();
    readable(Color::from_hsl(h, s.clamp(0.55, 0.85), l.clamp(0.58, 0.68)))
}
/// Same colour, only lighter where it would be lost on dark glass. A grey one stays grey.
pub fn readable(mut out: Color) -> Color {
    // Blues and violets look darker than their lightness says.
    for _ in 0..8 {
        if out.contrast(rgb(0x131318)) >= 5.0 {
            break;
        }
        out = out.mix(Color::WHITE, 0.08);
    }
    out
}

/// The amber of the smoked look, used until another accent is chosen.
pub const AMBER: Color = rgb(0xffab3d);

/// What the glass is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    /// Clear, with bright edges: it takes its colour from what is behind.
    Liquid,
    /// Dark, warm and clear.
    Smoke,
    /// Black and almost opaque, with a hairline for an edge.
    Black,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub card: Color,
    /// Buttons and the empty part of sliders, rings and switches.
    pub track: Color,
    /// What fields and pickers sit in, and what lies on top there: the chosen item.
    pub well: Color,
    pub raised: Color,
    /// Under the pointer.
    pub glow: Color,
    pub line: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// Glass tint, from the top down, and where each colour sits.
    pub tint: [(f32, Color); 3],
    /// The opaque fallback when Windows' transparency effects are off.
    pub solid: Color,
    /// The edge of the glass, from the top left corner, which catches the light, to the bottom right one.
    pub rim: [(f32, Color); 4],
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
    /// How colourful what is behind the glass becomes, by how much it is darkened, and what is added to it after that.
    pub life: f32,
    pub slope: f32,
    pub lift: f32,
    /// How much of it is gone where it is bright, 0–1; 0 darkens all of it alike.
    pub fade: f32,
    /// Whether the glass bends what is behind it.
    pub bends: bool,
    /// How much what is behind it is blurred, in units of the interface. 0: as much as Windows does, which is a lot.
    pub blur: f32,
    /// The light inside the edge, 0–1.
    pub gloss: f32,
    /// How dark its shadow is, 0–1.
    pub shade: f32,
}

impl Palette {
    pub fn new(skin: Skin, accent: Color, strength: f32) -> Self {
        let (h, s, _) = accent.hsl();
        let strength = strength.clamp(0.3, 0.95);
        // Nearly black, with a trace of the accent.
        let ink = Color::from_hsl(h, s, 0.06);
        let on_accent = if accent.contrast(ink) >= accent.contrast(Color::WHITE) { ink } else { Color::WHITE };
        if skin == Skin::Black {
            // The wallpaper is hardly more than a hint here, however clear the glass is set.
            let ink = rgb(0x0b0b0d).alpha((0.8 + strength * 0.16).min(0.97));
            let edge = Color::WHITE.alpha(0.12);
            return Self {
                dark: true,
                text: rgb(0xf5f5f7),
                dim: rgb(0xa6a6ad),
                faint: rgb(0xa6a6ad).alpha(0.66),
                card: Color::WHITE.alpha(0.06),
                track: Color::WHITE.alpha(0.14),
                well: Color::WHITE.alpha(0.07),
                raised: Color::WHITE.alpha(0.16),
                glow: Color::WHITE.alpha(0.09),
                line: Color::WHITE.alpha(0.09),
                accent,
                on_accent,
                tint: [(0.0, ink), (0.45, ink), (1.0, ink)],
                solid: rgb(0x0d0d0f),
                rim: [(0.0, edge), (0.35, edge), (0.65, edge), (1.0, edge)],
                good: rgb(0x4ade80),
                warn: rgb(0xff7f50),
                bad: rgb(0xff4f64),
                life: 1.55,
                slope: 1.0,
                lift: 0.0,
                fade: 0.0,
                bends: false,
                blur: 0.0,
                gloss: 0.18,
                shade: 1.0,
            };
        }
        if skin == Skin::Liquid {
            // Hardly any colour of its own. Bright things behind are darkened instead, or nothing could be read on it.
            let ink = rgb(0x0c0f15).alpha((strength - 0.3) * 0.4);
            return Self {
                dark: true,
                text: rgb(0xffffff),
                dim: rgb(0xdfe3ea).alpha(0.86),
                faint: rgb(0xdfe3ea).alpha(0.6),
                card: Color::WHITE.alpha(0.09),
                track: Color::WHITE.alpha(0.2),
                well: Color::WHITE.alpha(0.1),
                raised: Color::WHITE.alpha(0.24),
                glow: Color::WHITE.alpha(0.13),
                line: Color::WHITE.alpha(0.13),
                accent,
                on_accent,
                tint: [(0.0, ink), (0.45, ink), (1.0, ink)],
                solid: rgb(0x191c22),
                // One thin line, a little brighter where it catches the light.
                rim: [(0.0, Color::WHITE.alpha(0.46)), (0.35, Color::WHITE.alpha(0.28)), (0.65, Color::WHITE.alpha(0.26)), (1.0, Color::WHITE.alpha(0.42))],
                good: rgb(0x4ade80),
                warn: rgb(0xff8a5c),
                bad: rgb(0xff6577),
                life: 1.15,
                slope: 0.93,
                lift: 0.0,
                fade: 0.52,
                bends: true,
                blur: 12.0,
                gloss: 0.0,
                shade: 0.8,
            };
        }
        let dark = skin == Skin::Smoke;
        // The glass is smoked and warm whatever the accent is.
        if dark {
            let (base, deep) = (rgb(0x3c342e), rgb(0x141110));
            let low = deep.alpha((strength + 0.16).min(0.97));
            Self {
                dark,
                text: rgb(0xf6f1ea),
                dim: rgb(0xb9b0a5),
                faint: rgb(0xb9b0a5).alpha(0.66),
                card: Color::WHITE.alpha(0.075),
                track: Color::WHITE.alpha(0.15),
                well: Color::WHITE.alpha(0.075),
                raised: Color::WHITE.alpha(0.17),
                glow: Color::WHITE.alpha(0.09),
                line: Color::WHITE.alpha(0.09),
                accent,
                on_accent,
                tint: [(0.0, base.alpha(strength)), (0.45, low), (1.0, low)],
                solid: rgb(0x211c19),
                rim: [(0.0, rgb(0xffe2be).alpha(0.65)), (0.35, Color::WHITE.alpha(0.1)), (0.65, Color::WHITE.alpha(0.06)), (1.0, rgb(0xffbe6e).alpha(0.5))],
                good: rgb(0x4ade80),
                // Coral and crimson: a yellow would be lost next to amber.
                warn: rgb(0xff7f50),
                bad: rgb(0xff4f64),
                life: 1.55,
                slope: 1.0,
                lift: 0.0,
                fade: 0.0,
                bends: false,
                blur: 0.0,
                gloss: 0.4,
                shade: 1.0,
            }
        } else {
            // White glass needs more body than black, or a dark wallpaper makes it look dirty.
            let strength = 1.0 - (1.0 - strength) * 0.62;
            let (base, deep) = (rgb(0xfffdfa), rgb(0xfff0e2));
            let low = deep.alpha((strength + 0.06).min(0.97));
            // Darker, but as colourful as before: amber mixed with black would be mud.
            let mut accent = accent;
            while accent.contrast(Color::WHITE) < 4.5 {
                let (h, s, l) = accent.hsl();
                accent = Color::from_hsl(h, s, l * 0.96);
            }
            Self {
                dark,
                text: rgb(0x2a1a10),
                dim: rgb(0x6f5a4b),
                faint: rgb(0x6f5a4b).alpha(0.75),
                card: Color::WHITE.alpha(0.55),
                track: rgb(0x3c1e0a).alpha(0.12),
                well: rgb(0x3c1e0a).alpha(0.07),
                raised: Color::WHITE.alpha(0.88),
                glow: rgb(0x5a2d0a).alpha(0.08),
                line: rgb(0x3c1e0a).alpha(0.1),
                accent,
                on_accent: Color::WHITE,
                tint: [(0.0, base.alpha(strength)), (0.45, low), (1.0, low)],
                solid: rgb(0xfbf4ec),
                rim: [(0.0, Color::WHITE), (0.4, Color::WHITE.alpha(0.4)), (0.65, Color::WHITE.alpha(0.3)), (1.0, Color::WHITE)],
                good: rgb(0x16a34a),
                warn: rgb(0xc93a12),
                bad: rgb(0xb80f3a),
                life: 1.35,
                slope: 1.0,
                lift: 0.0,
                fade: 0.0,
                bends: false,
                blur: 0.0,
                gloss: 0.5,
                shade: 0.6,
            }
        }
    }
    /// The same with denser glass, for panels: there is more to read on them than on the bar.
    pub fn panel(mut self) -> Self {
        // Clear glass is of one colour from top to bottom.
        let more = if self.blur > 0.0 { [0.02; 3] } else { [0.18, 0.08, 0.08] };
        for ((_, c), more) in self.tint.iter_mut().zip(more) {
            c.a = (c.a + more).min(0.97);
        }
        self
    }
    /// What lies under the chosen one of a list on clear glass: the accent, dark enough for white words.
    pub fn chosen(&self) -> Color {
        let (h, s, mut l) = self.accent.hsl();
        while l > 0.05 && Color::from_hsl(h, s, l).contrast(Color::WHITE) < 4.5 {
            l *= 0.97;
        }
        Color::from_hsl(h, s, l)
    }
}

/// How much black a picture needs over it for white words to be read on it, 0–1. The brightest parts decide, not the middle.
pub fn veil(rgba: &[u8]) -> f32 {
    const READS: f32 = 0.4;
    let mut light: Vec<u8> = rgba.as_chunks::<4>().0.iter().step_by(23).map(|p| ((p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8) as u8).collect();
    light.sort_unstable();
    let Some(high) = light.get(light.len() * 9 / 10) else { return 0.0 };
    (1.0 - READS / (*high as f32 / 255.0).max(0.01)).clamp(0.42, 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SKINS: [Skin; 4] = [Skin::Liquid, Skin::Smoke, Skin::Black, Skin::Light];
    #[test]
    fn a_bright_picture_is_darkened_until_white_words_are_read_on_it() {
        let flat = |v: u8| veil(&[v, v, v, 255].repeat(4000));
        assert_eq!(flat(20), 0.42);
        assert!(flat(220) > flat(190));
        for v in [120u8, 180, 255] {
            assert!(v as f32 / 255.0 * (1.0 - flat(v)) <= 0.401, "{v}");
        }
        assert_eq!(veil(&[]), 0.0);
    }
    #[test]
    fn hsl_round_trip() {
        for c in [0x336699, 0xffcc00, 0x10ff80, 0x7f7f7f, 0xd76689] {
            let (h, s, l) = rgb(c).hsl();
            assert_eq!(Color::from_hsl(h, s, l).hex(), rgb(c).hex());
        }
    }
    #[test]
    fn a_dull_colour_becomes_readable_and_keeps_its_hue() {
        let c = readable(rgb(0x7b797d));
        assert!(c.contrast(rgb(0x131318)) >= 5.0);
        assert!(c.hsl().1 < 0.1, "grey stays grey");
        assert_eq!(readable(Color::WHITE), Color::WHITE);
    }
    #[test]
    fn accent_follows_the_image() {
        let img = |hex: u32, n: usize| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255].repeat(n);
        let mut px = img(0x808080, 600);
        px.extend(img(0xd05070, 300));
        px.extend(img(0x3060c0, 100));
        let (h, ..) = accent(&px).unwrap().hsl();
        assert!(!(20.0..=330.0).contains(&h), "{h}");
        assert_eq!(accent(&img(0x404040, 100)), None);
        assert_eq!(accent(&[]), None);
    }
    #[test]
    fn panels_are_denser_than_the_bar_and_never_opaque() {
        for skin in SKINS {
            for strength in [0.3, 0.62, 0.95] {
                let bar = Palette::new(skin, AMBER, strength);
                for (a, b) in bar.tint.iter().zip(bar.panel().tint) {
                    assert!(b.1.a >= a.1.a && b.1.a <= 0.97);
                }
            }
        }
    }
    #[test]
    fn clear_glass_keeps_dark_colours_and_makes_bright_ones_readable() {
        for strength in [0.3, 0.45, 0.95] {
            let p = Palette::new(Skin::Liquid, AMBER, strength).panel();
            let seen = |v: f32| {
                let (_, ink) = p.tint[0];
                let v = v * (p.slope - p.fade * v);
                Color { r: v + (ink.r - v) * ink.a, g: v + (ink.g - v) * ink.a, b: v + (ink.b - v) * ink.a, a: 1.0 }
            };
            for i in 0..=20 {
                assert!(p.text.contrast(seen(i as f32 / 20.0)) >= 4.5, "{strength} {i}");
            }
            assert!(strength > 0.5 || seen(0.2).r > 0.15);
        }
    }
    #[test]
    fn white_words_are_read_on_the_chosen_one() {
        for h in (0..360).step_by(15) {
            let p = Palette::new(Skin::Liquid, vivid(Color::from_hsl(h as f32, 0.9, 0.4)), 0.5);
            assert!(p.chosen().contrast(Color::WHITE) >= 4.5, "{h}");
        }
    }
    #[test]
    fn text_is_readable_on_every_accent() {
        for h in (0..360).step_by(15) {
            for skin in SKINS {
                let p = Palette::new(skin, vivid(Color::from_hsl(h as f32, 0.9, 0.4)), 0.7);
                assert!(p.text.contrast(p.solid) > 7.0);
                assert!(p.on_accent.contrast(p.accent) > 3.0, "hue {h} {skin:?}: {}", p.on_accent.contrast(p.accent));
            }
        }
    }
}

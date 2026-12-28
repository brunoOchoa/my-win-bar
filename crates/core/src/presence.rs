//! What Teams can say about its user. It gives these ways to the Windows taskbar, for its right-click menu, and the program
//! understands them as its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Available,
    Busy,
    DoNotDisturb,
    BeRightBack,
    Away,
    Offline,
    /// Whatever Teams itself makes of it.
    Reset,
}
/// The sign on Teams' icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Is(Presence),
    /// A bell, for as long as there is something new. It takes the place of the other sign, so what that was is not known.
    News,
}
impl Presence {
    pub const ALL: [Presence; 7] = [Self::Available, Self::Busy, Self::DoNotDisturb, Self::BeRightBack, Self::Away, Self::Offline, Self::Reset];
    pub const fn argument(self) -> &'static str {
        match self {
            Self::Available => "--set-presence-to-available",
            Self::Busy => "--set-presence-to-busy",
            Self::DoNotDisturb => "--set-presence-to-dnd",
            Self::BeRightBack => "--set-presence-to-be-right-back",
            Self::Away => "--set-presence-to-away",
            Self::Offline => "--set-presence-to-offline",
            Self::Reset => "--reset-presence",
        }
    }
    /// Those named in the list Teams gave to Windows. None if it is made in another way one day.
    pub fn offered(list: &[u8]) -> Vec<Presence> {
        let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        Self::ALL.into_iter().filter(|p| list.windows(p.argument().len() * 2).any(|w| w == wide(p.argument()))).collect()
    }
    /// What the sign on Teams' icon in the notification area says: the only place where Teams tells it. Both ways to be away
    /// look the same there. BGRA, multiplied or not.
    pub fn on_icon(w: usize, h: usize, bgra: &[u8]) -> Option<Sign> {
        let (mut green, mut red, mut yellow, mut grey, mut white, mut n) = (0, 0, 0, 0, 0, 0);
        // What is drawn on the sign: from where to where.
        let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
        for y in h / 2..h {
            for x in w / 2..w {
                let p = bgra.get((y * w + x) * 4..(y * w + x) * 4 + 4)?;
                let (b, g, r) = (p[0] as i32, p[1] as i32, p[2] as i32);
                n += 1;
                if p[3] < 128 {
                    continue;
                }
                if r.min(g).min(b) > 215 {
                    white += 1;
                    (left, right, top, bottom) = (left.min(x), right.max(x + 1), top.min(y), bottom.max(y + 1));
                } else if r > 150 && g > 110 && b < g - 50 && g > r / 2 {
                    yellow += 1;
                } else if g > r + 40 && g > b + 40 {
                    green += 1;
                } else if r > g + 80 && r > b + 50 {
                    red += 1;
                } else if (r - g).abs() < 26 && (g - b).abs() < 26 && r > 70 {
                    grey += 1;
                }
            }
        }
        let much = |k: i32| k * 5 >= n;
        if much(yellow) {
            Some(Sign::Is(Self::Away))
        } else if much(green) {
            Some(Sign::Is(Self::Available))
        } else if much(red) {
            // Nothing, a bar, or a bell.
            Some(match white {
                0 => Sign::Is(Self::Busy),
                _ if right - left >= 2 * (bottom - top) => Sign::Is(Self::DoNotDisturb),
                _ => Sign::News,
            })
        } else if much(grey + white) {
            Some(Sign::Is(Self::Offline))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A purple icon with a round sign in its corner, and a bar or something like a bell on that.
    fn icon(sign: Option<[u8; 3]>, bar: bool, bell: bool) -> Vec<u8> {
        let mut v = vec![];
        for y in 0..32i32 {
            for x in 0..32i32 {
                let on = (x - 23).pow(2) + (y - 23).pow(2) <= 64;
                let [r, g, b] = sign.filter(|_| on).unwrap_or([91, 95, 199]);
                let mark = bar && (22..=24).contains(&y) && (18..=28).contains(&x) || bell && (19..=27).contains(&y) && (20..=26).contains(&x);
                v.extend(if mark { [255, 255, 255, 255] } else { [b, g, r, 255] });
            }
        }
        v
    }
    #[test]
    fn the_sign_on_the_icon() {
        let see = |c: [u8; 3], bar| Presence::on_icon(32, 32, &icon(Some(c), bar, false));
        assert_eq!(see([19, 161, 14], true), Some(Sign::Is(Presence::Available)));
        assert_eq!(see([146, 195, 83], true), Some(Sign::Is(Presence::Available)));
        assert_eq!(see([197, 15, 31], false), Some(Sign::Is(Presence::Busy)));
        assert_eq!(see([197, 15, 31], true), Some(Sign::Is(Presence::DoNotDisturb)));
        assert_eq!(see([234, 163, 0], true), Some(Sign::Is(Presence::Away)));
        assert_eq!(see([253, 185, 19], false), Some(Sign::Is(Presence::Away)));
        assert_eq!(see([138, 136, 134], true), Some(Sign::Is(Presence::Offline)));
        assert_eq!(Presence::on_icon(32, 32, &icon(Some([197, 15, 31]), false, true)), Some(Sign::News));
        assert_eq!(Presence::on_icon(32, 32, &icon(None, false, false)), None);
        assert_eq!(Presence::on_icon(32, 32, &[]), None);
    }
    #[test]
    fn only_what_teams_offers() {
        let file: Vec<u8> = [7u8].into_iter().chain("Busy\0--set-presence-to-busy\0--reset-presence\0".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(Presence::offered(&file), [Presence::Busy, Presence::Reset]);
        assert!(Presence::offered(b"").is_empty());
    }
}

//! Colours and spacing.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

pub const BG: Rgb = Rgb(10, 13, 20);
pub const CARD: Rgb = Rgb(22, 28, 40);
pub const TRACK: Rgb = Rgb(40, 48, 64);
pub const FG: Rgb = Rgb(232, 236, 242);
pub const DIM: Rgb = Rgb(128, 140, 158);
pub const ACCENT: Rgb = Rgb(96, 165, 250);
pub const OK: Rgb = Rgb(74, 222, 128);
pub const WARN: Rgb = Rgb(251, 191, 36);
pub const BAD: Rgb = Rgb(248, 113, 113);
pub const BAND: Rgb = Rgb(34, 70, 52);
pub const BANNER: Rgb = Rgb(60, 46, 14);
pub const ROW_STRIPE: Rgb = Rgb(28, 35, 50);

pub const MARGIN: f32 = 28.0;
/// Vertical space between cards.
pub const GAP: f32 = 16.0;
/// Height of one metric row.
pub const ROW: f32 = 58.0;
pub const CARD_PAD: f32 = 24.0;
pub const RADIUS: f32 = 22.0;

// Live page. The fast cores are warm, the little ones cold.
pub const LITTLE_LOW: Rgb = Rgb(14, 116, 144);
pub const LITTLE_HIGH: Rgb = Rgb(103, 232, 249);
pub const BIG_LOW: Rgb = Rgb(190, 24, 93);
pub const BIG_HIGH: Rgb = Rgb(251, 146, 60);
pub const TRACK_LOW: Rgb = Rgb(30, 37, 52);
pub const DISC_INNER: Rgb = Rgb(14, 18, 28);
pub const DISC_OUTER: Rgb = Rgb(30, 48, 78);
pub const NET_DOWN: Rgb = Rgb(103, 232, 249);
pub const NET_UP: Rgb = Rgb(232, 121, 249);

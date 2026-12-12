//! Turns multitouch events into swipes and taps.

pub const EV_KEY: u16 = 1;
pub const EV_ABS: u16 = 3;
pub const BTN_TOUCH: u16 = 330;
pub const ABS_MT_POSITION_X: u16 = 0x35;
pub const ABS_MT_POSITION_Y: u16 = 0x36;
pub const ABS_MT_TRACKING_ID: u16 = 0x39;

/// Pixels of movement still counted as a tap.
const TAP_MAX: f32 = 30.0;
/// Fraction of the screen width.
const SWIPE_MIN: f32 = 0.18;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// +1 to the right, -1 to the left.
    Swipe(i8),
    Tap(f32, f32),
}

pub struct Touch {
    /// Touch units to screen pixels, per axis.
    scale: [f32; 2],
    width: f32,
    start: [Option<f32>; 2],
    last: [Option<f32>; 2],
}

impl Touch {
    pub fn new(scale: [f32; 2], screen_width: u32) -> Self {
        Self {
            scale,
            width: screen_width as f32,
            start: [None; 2],
            last: [None; 2],
        }
    }

    /// Returns a gesture when the finger lifts.
    pub fn feed(&mut self, kind: u16, code: u16, value: i32) -> Option<Gesture> {
        if kind == EV_ABS && (code == ABS_MT_POSITION_X || code == ABS_MT_POSITION_Y) {
            let axis = usize::from(code == ABS_MT_POSITION_Y);
            let position = value as f32 * self.scale[axis];
            self.start[axis].get_or_insert(position);
            self.last[axis] = Some(position);
            return None;
        }
        let lifted = (kind == EV_ABS && code == ABS_MT_TRACKING_ID && value == -1)
            || (kind == EV_KEY && code == BTN_TOUCH && value == 0);
        if !lifted {
            return None;
        }
        let (start, last) = (
            std::mem::take(&mut self.start),
            std::mem::take(&mut self.last),
        );
        let (dx, dy) = (last[0]? - start[0]?, last[1]? - start[1]?);
        if dx.abs() >= self.width * SWIPE_MIN && dx.abs() > dy.abs() {
            Some(Gesture::Swipe(if dx > 0.0 { 1 } else { -1 }))
        } else if dx.abs() <= TAP_MAX && dy.abs() <= TAP_MAX {
            Some(Gesture::Tap(last[0]?, last[1]?))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(from: (i32, i32), to: (i32, i32)) -> Option<Gesture> {
        let mut touch = Touch::new([1.0, 1.0], 720);
        for (x, y) in [from, to] {
            assert_eq!(touch.feed(EV_ABS, ABS_MT_POSITION_X, x), None);
            assert_eq!(touch.feed(EV_ABS, ABS_MT_POSITION_Y, y), None);
        }
        touch.feed(EV_ABS, ABS_MT_TRACKING_ID, -1)
    }

    #[test]
    fn gestures() {
        assert_eq!(stroke((500, 700), (200, 720)), Some(Gesture::Swipe(-1)));
        assert_eq!(stroke((100, 700), (300, 700)), Some(Gesture::Swipe(1)));
        assert_eq!(
            stroke((100, 700), (110, 710)),
            Some(Gesture::Tap(110.0, 710.0))
        );
        assert_eq!(stroke((100, 100), (130, 900)), None);
    }

    #[test]
    fn second_lift_is_silent() {
        let mut touch = Touch::new([1.0, 1.0], 720);
        touch.feed(EV_ABS, ABS_MT_POSITION_X, 5);
        touch.feed(EV_ABS, ABS_MT_POSITION_Y, 5);
        assert!(touch.feed(EV_ABS, ABS_MT_TRACKING_ID, -1).is_some());
        assert_eq!(touch.feed(EV_KEY, BTN_TOUCH, 0), None);
    }
}

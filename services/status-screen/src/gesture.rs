//! Turns multitouch events into horizontal drags and taps.

use std::collections::VecDeque;

pub const EV_SYN: u16 = 0;
pub const EV_KEY: u16 = 1;
pub const EV_ABS: u16 = 3;
pub const SYN_REPORT: u16 = 0;
pub const BTN_TOUCH: u16 = 330;
pub const ABS_MT_POSITION_X: u16 = 0x35;
pub const ABS_MT_POSITION_Y: u16 = 0x36;
pub const ABS_MT_TRACKING_ID: u16 = 0x39;

/// Pixels of movement still counted as a tap.
const SLOP: f32 = 24.0;
/// Fraction of the screen width past which a slow drag turns the page.
const COMMIT: f32 = 0.33;
/// Pixels per second past which the finger's last movement decides.
const FLICK: f64 = 500.0;
/// Seconds of movement used to measure that speed.
const RECENT: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// The finger is down and has moved this far horizontally since it landed.
    Drag(f32),
    /// The finger lifted after a drag; `commit` turns the page.
    Drop {
        dx: f32,
        commit: bool,
    },
    Tap(f32, f32),
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Horizontal,
    Vertical,
}

pub struct Touch {
    /// Touch units to screen pixels, per axis.
    scale: [f32; 2],
    width: f32,
    /// Last known position. The kernel only reports an axis when it changes,
    /// even across touches.
    position: [Option<f32>; 2],
    down: bool,
    start: Option<[f32; 2]>,
    direction: Option<Direction>,
    /// (time, x) of the recent reports.
    trail: VecDeque<(f64, f32)>,
}

impl Touch {
    pub fn new(scale: [f32; 2], screen_width: u32) -> Self {
        Self {
            scale,
            width: screen_width as f32,
            position: [None; 2],
            down: false,
            start: None,
            direction: None,
            trail: VecDeque::new(),
        }
    }

    /// `time` is the one of the event, in seconds.
    pub fn feed(&mut self, kind: u16, code: u16, value: i32, time: f64) -> Option<Gesture> {
        match (kind, code) {
            (EV_ABS, ABS_MT_POSITION_X | ABS_MT_POSITION_Y) => {
                let axis = usize::from(code == ABS_MT_POSITION_Y);
                self.position[axis] = Some(value as f32 * self.scale[axis]);
                self.down = true;
                None
            }
            (EV_ABS, ABS_MT_TRACKING_ID) if value >= 0 => {
                self.down = true;
                None
            }
            (EV_ABS, ABS_MT_TRACKING_ID) => self.lift(time),
            (EV_KEY, BTN_TOUCH) if value == 0 => self.lift(time),
            (EV_SYN, SYN_REPORT) => self.report(time),
            _ => None,
        }
    }

    /// Both axes are up to date: see where the finger is.
    fn report(&mut self, time: f64) -> Option<Gesture> {
        if !self.down {
            return None;
        }
        let [x, y] = [self.position[0]?, self.position[1]?];
        self.trail.push_back((time, x));
        while self.trail.len() > 2 && self.trail[1].0 <= time - RECENT + 1e-6 {
            self.trail.pop_front();
        }
        let start = *self.start.get_or_insert([x, y]);
        let (dx, dy) = (x - start[0], y - start[1]);
        if self.direction.is_none() && dx.abs().max(dy.abs()) > SLOP {
            self.direction = Some(if dx.abs() > dy.abs() {
                Direction::Horizontal
            } else {
                Direction::Vertical
            });
        }
        (self.direction == Some(Direction::Horizontal)).then_some(Gesture::Drag(dx))
    }

    /// Horizontal speed of the finger when it lifted, pixels per second.
    fn speed(&self, time: f64) -> f64 {
        match (self.trail.front(), self.trail.back()) {
            (Some(&(t0, x0)), Some(&(t1, x1))) if t1 > t0 && time - t1 <= RECENT => {
                f64::from(x1 - x0) / (t1 - t0)
            }
            _ => 0.0, // the finger had stopped
        }
    }

    fn lift(&mut self, time: f64) -> Option<Gesture> {
        if !std::mem::take(&mut self.down) {
            return None;
        }
        let speed = self.speed(time);
        self.trail.clear();
        let direction = self.direction.take();
        let start = self.start.take()?;
        let [x, y] = [self.position[0]?, self.position[1]?];
        match direction {
            None => Some(Gesture::Tap(x, y)),
            Some(Direction::Vertical) => None,
            Some(Direction::Horizontal) => {
                let dx = x - start[0];
                // Speed in the direction of the drag.
                let onwards = speed * f64::from(dx.signum());
                let commit = dx != 0.0
                    && onwards > -FLICK
                    && (onwards >= FLICK || dx.abs() >= self.width * COMMIT);
                Some(Gesture::Drop { dx, commit })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A finger going through `points`, one report every `interval` seconds.
    fn stroke(touch: &mut Touch, points: &[(i32, i32)], interval: f64) -> Vec<Gesture> {
        let mut time = 1.0;
        let mut seen = Vec::new();
        seen.extend(touch.feed(EV_ABS, ABS_MT_TRACKING_ID, 1, time));
        for &(x, y) in points {
            seen.extend(touch.feed(EV_ABS, ABS_MT_POSITION_X, x, time));
            seen.extend(touch.feed(EV_ABS, ABS_MT_POSITION_Y, y, time));
            seen.extend(touch.feed(EV_SYN, SYN_REPORT, 0, time));
            time += interval;
        }
        seen.extend(touch.feed(EV_ABS, ABS_MT_TRACKING_ID, -1, time - interval));
        seen.extend(touch.feed(EV_KEY, BTN_TOUCH, 0, time - interval));
        seen.extend(touch.feed(EV_SYN, SYN_REPORT, 0, time - interval));
        seen
    }

    fn touch() -> Touch {
        Touch::new([1.0, 1.0], 720)
    }

    #[test]
    fn drag_follows_the_finger() {
        let points = [(500, 700), (490, 700), (400, 705), (200, 710)];
        assert_eq!(
            stroke(&mut touch(), &points, 0.5),
            [
                Gesture::Drag(-100.0),
                Gesture::Drag(-300.0),
                Gesture::Drop {
                    dx: -300.0,
                    commit: true
                },
            ]
        );
    }

    fn drop_of(points: &[(i32, i32)], interval: f64) -> Gesture {
        *stroke(&mut touch(), points, interval).last().unwrap()
    }

    #[test]
    fn speed_and_distance_decide() {
        let drop = |dx, commit| Gesture::Drop { dx, commit };
        // Short and slow: back.
        assert_eq!(drop_of(&[(100, 700), (200, 700)], 0.5), drop(100.0, false));
        // Short but fast: turns the page.
        let flick = [(100, 700), (150, 700), (200, 700)];
        assert_eq!(drop_of(&flick, 0.02), drop(100.0, true));
        // Far, then thrown back towards the start: stays.
        let regret = [(100, 700), (500, 700), (400, 700)];
        assert_eq!(drop_of(&regret, 0.05), drop(300.0, false));
    }

    #[test]
    fn taps_and_vertical_moves() {
        let seen = stroke(&mut touch(), &[(100, 700), (110, 710)], 0.05);
        assert_eq!(seen, [Gesture::Tap(110.0, 710.0)]);
        assert!(stroke(&mut touch(), &[(100, 100), (130, 900)], 0.05).is_empty());
    }

    #[test]
    fn unchanged_axes_are_remembered() {
        let mut touch = touch();
        stroke(&mut touch, &[(100, 700)], 0.05);
        // Same spot again: the kernel sends no position at all.
        touch.feed(EV_ABS, ABS_MT_TRACKING_ID, 2, 2.0);
        touch.feed(EV_SYN, SYN_REPORT, 0, 2.0);
        assert_eq!(
            touch.feed(EV_ABS, ABS_MT_TRACKING_ID, -1, 2.1),
            Some(Gesture::Tap(100.0, 700.0))
        );
        // And a drag that only reports x.
        touch.feed(EV_ABS, ABS_MT_TRACKING_ID, 3, 3.0);
        touch.feed(EV_SYN, SYN_REPORT, 0, 3.0);
        touch.feed(EV_ABS, ABS_MT_POSITION_X, 400, 3.5);
        assert_eq!(
            touch.feed(EV_SYN, SYN_REPORT, 0, 3.5),
            Some(Gesture::Drag(300.0))
        );
    }
}

//! When to wake, sleep, turn the page and open the power menu. Pure state
//! machine: the caller feeds events and the clock, then applies the action.

use crate::canvas::Rect;
use crate::gesture::{ABS_MT_TRACKING_ID, EV_ABS, EV_KEY, Gesture};
use crate::theme::MARGIN;

pub const KEY_VOLUMEDOWN: u16 = 114;
pub const KEY_VOLUMEUP: u16 = 115;
pub const KEY_POWER: u16 = 116;

pub const PAGES: usize = 3;
/// Seconds between two redraws of a page.
const REFRESH: f64 = 1.0;
/// Seconds between two animation frames.
const FRAME: f64 = 1.0 / 30.0;
/// Seconds on the power button to open the power menu.
const LONG_PRESS: f64 = 2.5;
/// The power menu closes itself after this idle time.
const MENU_TIMEOUT: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Poweroff,
    Reboot,
    Cancel,
}

impl Choice {
    pub const ALL: [Choice; 3] = [Choice::Poweroff, Choice::Reboot, Choice::Cancel];
}

/// The menu opens on "cancel" so that a stray short press can't power off.
const CANCEL: usize = 2;

/// Screen boxes of the power menu buttons, in `Choice::ALL` order.
pub fn menu_boxes(width: f32, height: f32) -> [Rect; 3] {
    let top = (height / 2.0).floor() - 150.0;
    [0.0, 1.0, 2.0].map(|i| {
        Rect::new(
            MARGIN + 40.0,
            top + i * 140.0,
            width - MARGIN - 40.0,
            top + i * 140.0 + 112.0,
        )
    })
}

pub fn power_icon_box(width: f32, height: f32) -> Rect {
    let (cx, cy, r) = (width - MARGIN - 34.0, height - 60.0, 30.0);
    Rect::new(cx - r, cy - r, cx + r, cy + r)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// The panel is off, or a shutdown is under way: nothing to draw.
    Idle,
    /// Turn the panel off and forget the frame.
    Sleep,
    /// Power off or reboot.
    Shutdown(Choice),
    /// Show the menu over the current frame, at full brightness.
    Menu { selected: usize },
    /// Slide to another page.
    Turn {
        page: usize,
        direction: i8,
        remaining: f64,
    },
    /// The page `from` follows the finger, `dx` pixels away from its place, and
    /// `page` comes in behind it. `prepare` asks to draw that page first,
    /// `redraw` to bring both up to date.
    Drag {
        from: usize,
        page: usize,
        dx: f32,
        prepare: bool,
        redraw: Redraw,
    },
    /// The finger lifted: finish the slide to `page` if `commit`, else go back.
    Settle {
        page: usize,
        dx: f32,
        commit: bool,
        prepare: bool,
        remaining: f64,
    },
    /// Show the current page, `menu` keeps the menu on top of it.
    Show {
        page: usize,
        redraw: Redraw,
        menu: Option<usize>,
        remaining: f64,
    },
}

/// How much of the page needs fresh data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redraw {
    /// Only the sleep countdown changed.
    Nothing,
    /// The processor gauges.
    Gauges,
    Page,
}

/// What happened since the last step.
#[derive(Default)]
struct Events {
    activity: bool,
    short_power: bool,
    turn: i8,
    tap: Option<(f32, f32)>,
    drag: Option<f32>,
    /// (dx, commit).
    drop: Option<(f32, bool)>,
    menu_move: i8,
}

pub struct Ui {
    width: f32,
    height: f32,
    screen_timeout: f64,
    dim_before: f64,
    screen_on: bool,
    page: usize,
    has_frame: bool,
    deadline: f64,
    last_render: f64,
    last_gauges: f64,
    /// The page is following the finger.
    /// The page coming in and the finger offset, while a finger drags.
    dragging: Option<(usize, f32)>,
    /// The current touch woke the screen up, so it does nothing else.
    ignore_touch: bool,
    /// Time the power button went down, while held.
    power_down_at: Option<f64>,
    long_fired: bool,
    woke_by_press: bool,
    /// Selected item while the power menu is open.
    menu: Option<usize>,
    menu_since: f64,
    shutting_down: bool,
    events: Events,
}

impl Ui {
    pub fn new(width: u32, height: u32, screen_timeout: f64, dim_before: f64) -> Self {
        Self {
            width: width as f32,
            height: height as f32,
            screen_timeout,
            dim_before,
            screen_on: false,
            page: 0,
            has_frame: false,
            deadline: 0.0,
            last_render: 0.0,
            last_gauges: 0.0,
            dragging: None,
            ignore_touch: false,
            power_down_at: None,
            long_fired: false,
            woke_by_press: false,
            menu: None,
            menu_since: 0.0,
            shutting_down: false,
            events: Events::default(),
        }
    }

    pub fn screen_on(&self) -> bool {
        self.screen_on
    }

    /// Whether the backlight should be reduced.
    pub fn dimmed(&self, now: f64) -> bool {
        self.screen_on && self.menu.is_none() && self.deadline - now <= self.dim_before
    }

    /// A raw input event from any device.
    pub fn event(&mut self, kind: u16, code: u16, value: i32, now: f64) {
        if kind == EV_ABS {
            self.events.activity = true;
            if code == ABS_MT_TRACKING_ID && value >= 0 {
                self.ignore_touch = !self.screen_on;
            }
        }
        if kind != EV_KEY || value == 2 {
            return; // autorepeat is ignored
        }
        if code == KEY_POWER {
            if value == 1 {
                self.events.activity = true;
                self.power_down_at = Some(now);
                self.long_fired = false;
                self.woke_by_press = !self.screen_on;
            } else if self.power_down_at.take().is_some() {
                self.events.short_power = !self.long_fired;
            }
        } else if value == 1 {
            self.events.activity = true;
            let direction = match code {
                KEY_VOLUMEDOWN => 1,
                KEY_VOLUMEUP => -1,
                _ => return,
            };
            if self.menu.is_some() {
                self.events.menu_move = direction;
            } else if self.screen_on && self.events.turn == 0 {
                self.events.turn = direction;
            }
        }
    }

    pub fn gesture(&mut self, gesture: Gesture) {
        if self.ignore_touch {
            return;
        }
        match gesture {
            Gesture::Drag(dx) => self.events.drag = Some(dx),
            Gesture::Drop { dx, commit } => self.events.drop = Some((dx, commit)),
            Gesture::Tap(x, y) => self.events.tap = Some((x, y)),
        }
    }

    /// Whether a page is visible and animated.
    fn live_gauges(&self) -> bool {
        self.screen_on && self.has_frame && self.menu.is_none()
    }

    /// The page before (`-1`) or after (`1`) the current one.
    fn neighbour(&self, step: i8) -> usize {
        (self.page as isize + isize::from(step)).rem_euclid(PAGES as isize) as usize
    }

    /// How long the caller may wait for input, in seconds.
    pub fn timeout(&self, now: f64, until_next_sample: f64) -> f64 {
        let mut timeout = if self.screen_on {
            let remaining = self.deadline - now;
            // Wake up for the next redraw, the dim threshold and the deadline;
            // the countdown needs at least one redraw per second.
            let step = if remaining <= self.dim_before {
                REFRESH.min(1.0)
            } else {
                REFRESH.min(remaining - self.dim_before)
            };
            step.min(remaining).max(0.05)
        } else {
            until_next_sample.max(1.0)
        };
        if let Some(down) = self.power_down_at
            && !self.long_fired
        {
            timeout = timeout.min(LONG_PRESS - (now - down)).max(0.05);
        }
        if self.live_gauges() {
            // Counted from the last redraw, so that drawing does not slow it down.
            timeout = timeout.min(self.last_gauges + FRAME - now).max(0.002);
        }
        timeout
    }

    fn open_menu(&mut self, now: f64) {
        self.menu = Some(CANCEL);
        self.dragging = None;
        self.menu_since = now;
    }

    fn sleep(&mut self) -> Action {
        self.screen_on = false;
        self.page = 0;
        self.has_frame = false;
        self.menu = None;
        self.dragging = None;
        Action::Sleep
    }

    /// Consume the events received since the previous call.
    pub fn step(&mut self, now: f64) -> Action {
        let mut events = std::mem::take(&mut self.events);
        if self.shutting_down {
            return Action::Idle;
        }

        // Long press: open the power menu (and light the panel if needed).
        if let Some(down) = self.power_down_at
            && !self.long_fired
            && now - down >= LONG_PRESS
        {
            self.long_fired = true;
            self.screen_on = true;
            self.open_menu(now);
            self.deadline = now + self.screen_timeout;
        }
        if events.activity {
            self.deadline = now + self.screen_timeout; // any touch or key restarts the timer
            if self.menu.is_some() {
                self.menu_since = now;
            }
            if !self.screen_on {
                self.screen_on = true;
                // The wake-up gesture must not act as well.
                (events.turn, events.tap) = (0, None);
                (events.drag, events.drop) = (None, None);
            }
        }

        if let Some(mut selected) = self.menu {
            let count = Choice::ALL.len() as i8;
            selected = (selected as i8 + events.menu_move).rem_euclid(count) as usize;
            self.menu = Some(selected);
            let mut choice = events.short_power.then_some(Choice::ALL[selected]);
            if let Some((x, y)) = events.tap {
                let hit = menu_boxes(self.width, self.height)
                    .iter()
                    .position(|b| b.contains(x, y));
                choice = Some(hit.map_or(Choice::Cancel, |i| Choice::ALL[i]));
            }
            if now - self.menu_since >= MENU_TIMEOUT {
                choice = Some(Choice::Cancel);
            }
            match choice {
                Some(Choice::Cancel) => self.menu = None,
                Some(choice) => {
                    self.shutting_down = true;
                    return Action::Shutdown(choice);
                }
                None if self.screen_on && self.has_frame => return Action::Menu { selected },
                None => {}
            }
        } else if events.short_power && self.screen_on && !self.woke_by_press {
            return self.sleep();
        } else if let Some((x, y)) = events.tap
            && self.screen_on
            && power_icon_box(self.width, self.height).contains(x, y)
        {
            self.open_menu(now);
            return if self.has_frame {
                Action::Menu { selected: CANCEL }
            } else {
                Action::Idle
            };
        }

        if self.screen_on && now >= self.deadline {
            return self.sleep();
        }
        if !self.screen_on {
            return Action::Idle;
        }
        let remaining = self.deadline - now;
        // A finger moving left brings the next page in, right the previous one.
        let side = |dx: f32| if dx < 0.0 { 1 } else { -1 };
        if let Some((dx, commit)) = events.drop
            && self.has_frame
        {
            let other = self.neighbour(side(dx));
            let prepare = self.dragging.take().is_none_or(|(page, _)| page != other);
            if commit {
                self.page = other;
                // The new page is rendered by the slide itself.
                (self.last_render, self.last_gauges) = (now, now);
            }
            return Action::Settle {
                page: other,
                dx,
                commit,
                prepare,
                remaining,
            };
        }
        if let Some(dx) = events.drag
            && self.has_frame
        {
            let other = self.neighbour(side(dx));
            let before = self.dragging.replace((other, dx));
            let prepare = before.is_none_or(|(page, _)| page != other);
            // A finger on the move is not interrupted by a full redraw, unless
            // the figures are getting really old.
            let moving = before.is_none_or(|(_, old)| (dx - old).abs() > 2.0);
            return Action::Drag {
                from: self.page,
                page: other,
                dx,
                prepare,
                redraw: self.due(now, moving),
            };
        }
        // A finger holding still: both pages go on living around it.
        if let Some((other, dx)) = self.dragging {
            return match self.due(now, false) {
                Redraw::Nothing => Action::Idle,
                redraw => Action::Drag {
                    from: self.page,
                    page: other,
                    dx,
                    prepare: false,
                    redraw,
                },
            };
        }
        if events.turn != 0 && self.has_frame {
            self.page = self.neighbour(events.turn);
            (self.last_render, self.last_gauges) = (now, now);
            return Action::Turn {
                page: self.page,
                // The next page comes from the right, as with a finger.
                direction: -events.turn,
                remaining,
            };
        }
        // Redraw the data at its pace; in between (countdown ticks) only the
        // overlay changes.
        let redraw = if self.has_frame {
            self.due(now, false)
        } else {
            self.has_frame = true;
            (self.last_render, self.last_gauges) = (now, now);
            Redraw::Page
        };
        Action::Show {
            page: self.page,
            redraw,
            menu: self.menu,
            remaining,
        }
    }

    /// What is old enough to be drawn again. `busy` puts the full redraw off.
    fn due(&mut self, now: f64, busy: bool) -> Redraw {
        let patience = if busy { 3.0 * REFRESH } else { REFRESH };
        if now - self.last_render >= patience - 0.05 {
            (self.last_render, self.last_gauges) = (now, now);
            Redraw::Page
        } else if self.live_gauges() && now - self.last_gauges >= FRAME - 0.004 {
            self.last_gauges = now;
            Redraw::Gauges
        } else {
            Redraw::Nothing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui() -> Ui {
        Ui::new(720, 1560, 30.0, 10.0)
    }

    fn press(ui: &mut Ui, code: u16, now: f64) -> Action {
        ui.event(EV_KEY, code, 1, now);
        let down = ui.step(now);
        ui.event(EV_KEY, code, 0, now + 0.1);
        let up = ui.step(now + 0.1);
        if code == KEY_POWER { up } else { down }
    }

    fn awake() -> Ui {
        let mut ui = ui();
        press(&mut ui, KEY_POWER, 100.0);
        assert!(ui.screen_on());
        ui
    }

    #[test]
    fn sleeps_after_the_timeout() {
        let mut ui = awake();
        assert!(!ui.dimmed(110.0));
        assert!(ui.dimmed(120.0));
        assert!(matches!(
            ui.step(129.0),
            Action::Show {
                redraw: Redraw::Page,
                ..
            }
        ));
        assert_eq!(ui.step(130.0), Action::Sleep);
        assert!(!ui.screen_on());
        assert_eq!(ui.step(131.0), Action::Idle);
    }

    #[test]
    fn power_toggles_on_release() {
        let mut ui = awake();
        assert_eq!(press(&mut ui, KEY_POWER, 105.0), Action::Sleep);
    }

    fn redraw_at(ui: &mut Ui, now: f64) -> Redraw {
        match ui.step(now) {
            Action::Show { redraw, .. } => redraw,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn countdown_ticks_do_not_reload_data() {
        let mut ui = awake();
        assert_eq!(redraw_at(&mut ui, 100.05), Redraw::Nothing);
        assert_eq!(redraw_at(&mut ui, 101.0), Redraw::Page);
    }

    #[test]
    fn every_page_runs_at_thirty_frames() {
        let mut ui = awake();
        for page in 0..PAGES {
            let start = 103.0 + 3.0 * page as f64;
            if page > 0 {
                press(&mut ui, KEY_VOLUMEDOWN, start - 1.5);
            }
            assert_eq!(redraw_at(&mut ui, start), Redraw::Page);
            assert!((ui.timeout(start, 60.0) - FRAME).abs() < 1e-9);
            let frames = (1..=28)
                .filter(|&i| redraw_at(&mut ui, start + f64::from(i) * 0.0334) == Redraw::Gauges)
                .count();
            assert_eq!(frames, 28);
        }
        // Not under the power menu.
        ui.event(EV_ABS, ABS_MT_TRACKING_ID, -1, 112.0);
        ui.gesture(Gesture::Tap(652.0, 1500.0));
        ui.step(112.0);
        assert!(ui.timeout(112.0, 60.0) > 0.5);
    }

    #[test]
    fn volume_keys_turn_pages() {
        let mut ui = awake();
        // (key, page reached, side the new page comes from)
        let turns = [
            (KEY_VOLUMEDOWN, 1, -1),
            (KEY_VOLUMEDOWN, 2, -1),
            (KEY_VOLUMEDOWN, 0, -1),
            (KEY_VOLUMEUP, 2, 1),
        ];
        for (i, (key, expected, side)) in turns.into_iter().enumerate() {
            let action = press(&mut ui, key, 101.0 + i as f64);
            assert!(
                matches!(action, Action::Turn { page, direction, .. }
                    if page == expected && direction == side),
                "{action:?}"
            );
        }
    }

    #[test]
    fn a_finger_changing_side_shows_the_other_neighbour() {
        let mut ui = awake();
        let drag = |page, dx, prepare| Action::Drag {
            from: 0,
            page,
            dx,
            prepare,
            redraw: Redraw::Gauges,
        };
        let left = finger(&mut ui, Gesture::Drag(-60.0), 101.0);
        assert_eq!(left, drag(1, -60.0, true));
        let right = finger(&mut ui, Gesture::Drag(60.0), 101.1);
        assert_eq!(right, drag(2, 60.0, true));
        let further = finger(&mut ui, Gesture::Drag(90.0), 101.2);
        assert_eq!(further, drag(2, 90.0, false));
    }

    fn finger(ui: &mut Ui, gesture: Gesture, now: f64) -> Action {
        ui.event(EV_ABS, 0x35, 1, now);
        ui.gesture(gesture);
        ui.step(now)
    }

    #[test]
    fn page_follows_the_finger() {
        let mut ui = awake();
        let drag = |prepare, dx| Action::Drag {
            from: 0,
            page: 1,
            dx,
            prepare,
            redraw: Redraw::Gauges,
        };
        let first = finger(&mut ui, Gesture::Drag(-40.0), 101.0);
        assert_eq!(first, drag(true, -40.0));
        let next = finger(&mut ui, Gesture::Drag(-90.0), 101.1);
        assert_eq!(next, drag(false, -90.0));
        // Holding still, the two pages go on being animated and refreshed.
        // The figures are a second old: redrawn at once.
        assert!(matches!(
            ui.step(101.11),
            Action::Drag {
                redraw: Redraw::Page,
                ..
            }
        ));
        let redraws: Vec<Redraw> = (1..=30)
            .map(|i| match ui.step(101.11 + f64::from(i) * 0.0334) {
                Action::Drag {
                    redraw, prepare, ..
                } => {
                    assert!(!prepare);
                    redraw
                }
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(redraws.iter().filter(|&&r| r == Redraw::Page).count(), 1);
        assert_eq!(redraws.iter().filter(|&&r| r == Redraw::Gauges).count(), 29);
        let release = Gesture::Drop {
            dx: -90.0,
            commit: false,
        };
        assert!(matches!(
            finger(&mut ui, release, 103.1),
            Action::Settle {
                commit: false,
                prepare: false,
                ..
            }
        ));
        assert!(matches!(ui.step(104.2), Action::Show { page: 0, .. }));
        // A flick read in one go has no drag before the drop.
        let flick = Gesture::Drop {
            dx: 120.0,
            commit: true,
        };
        assert!(matches!(
            finger(&mut ui, flick, 105.0),
            Action::Settle {
                page: 2,
                commit: true,
                prepare: true,
                ..
            }
        ));
        assert!(matches!(ui.step(106.1), Action::Show { page: 2, .. }));
    }

    #[test]
    fn wake_up_touch_does_not_act() {
        let mut ui = ui();
        ui.event(EV_ABS, ABS_MT_TRACKING_ID, 7, 100.0);
        assert!(matches!(ui.step(100.0), Action::Show { menu: None, .. }));
        // The same finger keeps moving once the screen is on.
        let moving = finger(&mut ui, Gesture::Drag(200.0), 100.1);
        assert!(matches!(moving, Action::Show { .. }));
        let lifted = finger(&mut ui, Gesture::Tap(652.0, 1500.0), 100.2);
        assert!(matches!(lifted, Action::Show { menu: None, .. }));
        // The next one works.
        ui.event(EV_ABS, ABS_MT_TRACKING_ID, 8, 101.0);
        let next = finger(&mut ui, Gesture::Drag(200.0), 101.0);
        assert!(matches!(next, Action::Drag { .. }));
    }

    #[test]
    fn long_press_opens_the_menu_on_cancel() {
        let mut ui = ui();
        ui.event(EV_KEY, KEY_POWER, 1, 100.0);
        ui.step(100.0);
        // The next wake-up is in time for the long press.
        ui.step(102.45);
        assert!(ui.timeout(102.45, 60.0) <= 0.05 + 1e-9);
        assert_eq!(ui.step(102.5), Action::Menu { selected: CANCEL });
        ui.event(EV_KEY, KEY_POWER, 0, 103.0);
        assert_eq!(ui.step(103.0), Action::Menu { selected: CANCEL });
        // Up from "cancel" is "reboot", then the power button confirms.
        assert_eq!(
            press(&mut ui, KEY_VOLUMEUP, 104.0),
            Action::Menu { selected: 1 }
        );
        assert_eq!(
            press(&mut ui, KEY_POWER, 105.0),
            Action::Shutdown(Choice::Reboot)
        );
        assert_eq!(ui.step(200.0), Action::Idle);
    }

    #[test]
    fn menu_tap_and_timeout() {
        let mut ui = awake();
        ui.event(EV_ABS, 0x39, -1, 101.0);
        ui.gesture(Gesture::Tap(652.0, 1500.0));
        assert_eq!(ui.step(101.0), Action::Menu { selected: CANCEL });
        assert!(!ui.dimmed(125.0));
        assert!(matches!(ui.step(121.0), Action::Show { menu: None, .. }));

        ui.event(EV_ABS, 0x39, -1, 122.0);
        ui.gesture(Gesture::Tap(652.0, 1500.0));
        ui.step(122.0);
        ui.event(EV_ABS, 0x39, -1, 123.0);
        ui.gesture(Gesture::Tap(360.0, 690.0)); // first button
        assert_eq!(ui.step(123.0), Action::Shutdown(Choice::Poweroff));
    }

    #[test]
    fn idle_wait_follows_the_history_sampling() {
        let ui = ui();
        assert_eq!(ui.timeout(0.0, 42.0), 42.0);
        assert_eq!(ui.timeout(0.0, -3.0), 1.0);
    }
}

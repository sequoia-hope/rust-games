//! The Touch controllers' state in a frame, as plain data: the headset fills
//! it in (`headset::Headset::touch`); a game maps it to its own inputs, and
//! can test that mapping anywhere.

use glam::Vec2;

use crate::view::Pose;

/// The buttons, as bits of [`Touch::buttons`].
pub mod button {
    /// Right hand.
    pub const A: u32 = 1 << 0;
    pub const B: u32 = 1 << 1;
    /// Left hand.
    pub const X: u32 = 1 << 2;
    pub const Y: u32 = 1 << 3;
    /// The left controller's menu button (the right's is the system's).
    pub const MENU: u32 = 1 << 4;
    /// The sticks' clicks.
    pub const LEFT_STICK: u32 = 1 << 5;
    pub const RIGHT_STICK: u32 = 1 << 6;
}

pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

/// One controller.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// The thumbstick, -1..1 each way (+Y pushed away).
    pub stick: Vec2,
    /// The index trigger and the grip (squeeze), 0..1.
    pub trigger: f32,
    pub squeeze: f32,
    /// Where the hand holds it (the grip pose), in the space it was located
    /// in; `None` while it is not tracked.
    pub pose: Option<Pose>,
}

/// Both controllers in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    /// [`LEFT`], [`RIGHT`].
    pub hands: [Hand; 2],
    /// [`button`] bits held down.
    pub buttons: u32,
}

impl Touch {
    pub fn held(&self, b: u32) -> bool {
        self.buttons & b != 0
    }

    /// Down now and not in `before` (the previous frame's).
    pub fn pressed(&self, before: &Touch, b: u32) -> bool {
        self.held(b) && !before.held(b)
    }

    /// The stick pushed past `threshold` along one axis now, and not in
    /// `before`: a flick, for snap turns and menus. -1, 0 or 1.
    pub fn flick(&self, before: &Touch, hand: usize, axis: usize, threshold: f32) -> i32 {
        let side = |t: &Touch| {
            let v = t.hands[hand].stick[axis];
            if v > threshold {
                1
            } else if v < -threshold {
                -1
            } else {
                0
            }
        };
        let now = side(self);
        if now != 0 && side(before) != now {
            now
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_and_flicks_are_edges() {
        let mut a = Touch::default();
        let mut b = a;
        b.buttons = button::A | button::MENU;
        assert!(b.pressed(&a, button::A) && !b.pressed(&b, button::A));
        assert!(!b.pressed(&a, button::B));
        b.hands[RIGHT].stick.x = 0.8;
        assert_eq!(b.flick(&a, RIGHT, 0, 0.6), 1);
        a = b;
        b.hands[RIGHT].stick.x = 0.9;
        assert_eq!(
            b.flick(&a, RIGHT, 0, 0.6),
            0,
            "held over is not a new flick"
        );
        b.hands[RIGHT].stick.x = -0.7;
        assert_eq!(b.flick(&a, RIGHT, 0, 0.6), -1);
    }
}

//! Recognises a double tap on one key. It knows nothing about X11.

/// Longest time a tap may be held, in milliseconds.
pub const MAX_HOLD_MS: u32 = 200;
/// Longest pause between the two taps, in milliseconds.
pub const MAX_GAP_MS: u32 = 350;

/// Input reduced to what the gesture needs. Other keys are never identified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    TapKeyDown,
    TapKeyUp,
    /// Any other key, click or scroll.
    Other,
}

#[derive(Clone, Copy, Debug, Default)]
enum State {
    #[default]
    Idle,
    FirstDown(u32),
    FirstUp(u32),
    SecondDown(u32),
}

#[derive(Debug, Default)]
pub struct DoubleTap {
    state: State,
}

impl DoubleTap {
    /// Feeds one input and returns true when it completes a double tap.
    /// `now` is the X server time, which wraps around.
    pub fn feed(&mut self, input: Input, now: u32) -> bool {
        let since = |start: u32| now.wrapping_sub(start);
        let mut fired = false;
        self.state = match (self.state, input) {
            (_, Input::Other) => State::Idle,
            // A held key repeats: keep the time of the original press.
            (state @ (State::FirstDown(_) | State::SecondDown(_)), Input::TapKeyDown) => state,
            (State::FirstUp(up), Input::TapKeyDown) if since(up) <= MAX_GAP_MS => {
                State::SecondDown(now)
            }
            (_, Input::TapKeyDown) => State::FirstDown(now),
            (State::FirstDown(down), Input::TapKeyUp) if since(down) <= MAX_HOLD_MS => {
                State::FirstUp(now)
            }
            (State::SecondDown(down), Input::TapKeyUp) => {
                fired = since(down) <= MAX_HOLD_MS;
                State::Idle
            }
            // Some sources send a second release: it carries no information.
            (state @ State::FirstUp(_), Input::TapKeyUp) => state,
            (_, Input::TapKeyUp) => State::Idle,
        };
        fired
    }
}

#[cfg(test)]
mod tests {
    use super::{DoubleTap, Input, Input::*};

    fn count(inputs: &[(Input, u32)]) -> usize {
        let mut gesture = DoubleTap::default();
        inputs.iter().filter(|(i, t)| gesture.feed(*i, *t)).count()
    }

    #[test]
    fn two_short_taps_fire_once() {
        assert_eq!(
            count(&[
                (TapKeyDown, 0),
                (TapKeyUp, 80),
                (TapKeyDown, 200),
                (TapKeyUp, 280)
            ]),
            1
        );
    }

    #[test]
    fn duplicate_release_is_ignored() {
        let keys = [
            (TapKeyDown, 0),
            (TapKeyUp, 50),
            (TapKeyUp, 140),
            (TapKeyDown, 141),
            (TapKeyUp, 190),
        ];
        assert_eq!(count(&keys), 1);
    }

    #[test]
    fn third_tap_does_not_fire_again() {
        let taps = [
            (TapKeyDown, 0),
            (TapKeyUp, 50),
            (TapKeyDown, 100),
            (TapKeyUp, 150),
            (TapKeyDown, 200),
            (TapKeyUp, 250),
        ];
        assert_eq!(count(&taps), 1);
    }

    #[test]
    fn fast_copy_then_paste_does_not_fire() {
        let keys = [
            (TapKeyDown, 0),
            (Other, 30),
            (TapKeyUp, 80),
            (TapKeyDown, 150),
            (Other, 180),
            (TapKeyUp, 230),
        ];
        assert_eq!(count(&keys), 0);
    }

    #[test]
    fn click_between_taps_cancels() {
        let keys = [
            (TapKeyDown, 0),
            (TapKeyUp, 80),
            (Other, 120),
            (TapKeyDown, 200),
            (TapKeyUp, 280),
        ];
        assert_eq!(count(&keys), 0);
    }

    #[test]
    fn long_hold_or_long_gap_does_not_fire() {
        assert_eq!(
            count(&[
                (TapKeyDown, 0),
                (TapKeyUp, 500),
                (TapKeyDown, 600),
                (TapKeyUp, 650)
            ]),
            0
        );
        assert_eq!(
            count(&[
                (TapKeyDown, 0),
                (TapKeyUp, 50),
                (TapKeyDown, 900),
                (TapKeyUp, 950)
            ]),
            0
        );
    }

    #[test]
    fn key_repeat_does_not_shorten_a_hold() {
        let keys = [
            (TapKeyDown, 0),
            (TapKeyUp, 50),
            (TapKeyDown, 100),
            (TapKeyDown, 600),
            (TapKeyUp, 650),
        ];
        assert_eq!(count(&keys), 0);
    }

    #[test]
    fn server_time_may_wrap() {
        let start = u32::MAX - 100;
        let keys = [
            (TapKeyDown, start),
            (TapKeyUp, start.wrapping_add(60)),
            (TapKeyDown, start.wrapping_add(160)),
            (TapKeyUp, start.wrapping_add(220)),
        ];
        assert_eq!(count(&keys), 1);
    }
}

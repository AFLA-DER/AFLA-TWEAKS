//! How the on/off slider of an optimization moves: where the knob is, how much
//! of the red trail shows behind it, which word is written and how far the
//! knob sinks while held. Times are fractions of an animation (0 = start,
//! 1 = done); the app turns clock time into them.

/// Time to slide from one side to the other, at 1x speed. 200 ms with no
/// bounce since 1/12/2026 (the design skills the author chose: on-screen
/// movement under 300 ms, eased in and out; it was 340 ms with a 3% bounce).
pub const MOVE_MS: f32 = 200.0;
/// Time for the knob to sink when pressed, or to come back when let go.
pub const SINK_MS: f32 = 160.0;
/// How much smaller the knob gets while held (0.12: 88% of its size).
pub const SINK: f32 = 0.12;
/// A press becomes a drag once the pointer moved this many pixels.
pub const DRAG_THRESHOLD_PX: f32 = 4.0;
/// While dragged, the trail is fully red once the knob is this many pixels from the start.
const TRAIL_FULL_PX: f32 = 6.0;

/// What the slider looks like at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Knob position along its travel: 0 on the OFF side, 1 on the ON side.
    pub knob: f32,
    /// Opacity of the red trail behind the knob, 0-1.
    pub trail: f32,
    /// The whole track is red: the slider is on and has arrived.
    pub track_red: bool,
    /// How much "ON" is written instead of "OFF", 0-1.
    pub word_on: f32,
    /// Opacity of both words: 0 while dragged, back to 1 afterwards.
    pub words: f32,
}

impl Frame {
    pub fn resting(on: bool) -> Self {
        let side = if on { 1.0 } else { 0.0 };
        Self {
            knob: side,
            trail: side,
            track_red: on,
            word_on: side,
            words: 1.0,
        }
    }

    /// Dragged to `position` (0-1). The trail grows as the knob leaves the start,
    /// so nothing red is left beside the knob when it is brought back; the words
    /// step aside because the knob crosses them.
    pub fn dragged(position: f32, travel_px: f32) -> Self {
        let position = position.clamp(0.0, 1.0);
        Self {
            knob: position,
            trail: (position * travel_px / TRAIL_FULL_PX).clamp(0.0, 1.0),
            track_red: false,
            word_on: if lands_on(position) { 1.0 } else { 0.0 },
            words: 0.0,
        }
    }
}

/// A change in progress: from how the slider looked toward on or off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub from: Frame,
    pub to_on: bool,
}

impl Move {
    /// The look at `t` (0 = start, 1 = done).
    pub fn at(&self, t: f32) -> Frame {
        let t = t.clamp(0.0, 1.0);
        let from = self.from;
        let to = if self.to_on { 1.0 } else { 0.0 };
        let knob = from.knob + (to - from.knob) * crate::easing::in_out_strong(t);
        // On: the trail appears as the knob leaves. Off: it fades while the knob
        // reaches the start, so no red is left behind it.
        let trail = if self.to_on {
            from.trail + (1.0 - from.trail) * (t / 0.2).min(1.0)
        } else {
            from.trail * (1.0 - ((t - 0.3) / 0.45).clamp(0.0, 1.0))
        };
        let words_t = ease_out((t / 0.7).min(1.0));
        Frame {
            knob,
            trail,
            // Under the trail anyway; it turns red on arrival.
            track_red: self.to_on && t >= 1.0,
            word_on: from.word_on + (to - from.word_on) * words_t,
            words: from.words + (1.0 - from.words) * words_t,
        }
    }
}

/// How far the knob has sunk (0-1), `t` after it was pressed (`held`) or let go.
pub fn sink(held: bool, t: f32) -> f32 {
    let eased = ease_out(t);
    if held { eased } else { 1.0 - eased }
}

/// Knob position while dragged: where it started plus how far the pointer moved.
pub fn drag_position(started_on: bool, dx_px: f32, travel_px: f32) -> f32 {
    let start = if started_on { 1.0 } else { 0.0 };
    if travel_px <= 0.0 {
        return start;
    }
    (start + dx_px / travel_px).clamp(0.0, 1.0)
}

/// The side a dragged knob is nearer to.
pub fn lands_on(position: f32) -> bool {
    position > 0.5
}

/// How much of the travel is enough to flip it: a short push counts.
const ENOUGH: f32 = 0.25;

/// Whether letting go flips the switch, with the pointer `dx_px` from where it
/// went down. `far`: it had gone farther than a quarter of the travel, so
/// bringing the knob back leaves the switch as it was; a press that never did
/// is a click with an unsteady hand.
pub fn drag_flips(started_on: bool, dx_px: f32, travel_px: f32, far: bool) -> bool {
    let start = if started_on { 1.0 } else { 0.0 };
    !far || (drag_position(started_on, dx_px, travel_px) - start).abs() > ENOUGH
}

/// Whether the pointer has gone far enough for `drag_flips`, either way.
pub fn went_far(dx_px: f32, travel_px: f32) -> bool {
    dx_px.abs() > ENOUGH * travel_px
}

/// 1 - (1 - t)^4: fast start, gentle landing.
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_move_ends_exactly_at_rest() {
        for to_on in [true, false] {
            let start = Frame::resting(!to_on);
            let end = Move { from: start, to_on }.at(1.0);
            let rest = Frame::resting(to_on);
            assert!(close(end.knob, rest.knob));
            assert!(close(end.trail, rest.trail));
            assert_eq!(end.track_red, rest.track_red);
            assert!(close(end.word_on, rest.word_on));
            assert!(close(end.words, 1.0));
        }
    }

    #[test]
    fn turning_off_leaves_no_red_beside_the_knob() {
        let off = Move {
            from: Frame::resting(true),
            to_on: false,
        };
        // The track is grey at once; the trail is gone before the move ends.
        assert!(!off.at(0.0).track_red);
        assert!(close(off.at(0.75).trail, 0.0));
        // Still red while the knob is far from the start.
        assert!(off.at(0.2).trail > 0.99);
    }

    #[test]
    fn turning_on_shows_the_trail_early_and_the_red_track_on_arrival() {
        let on = Move {
            from: Frame::resting(false),
            to_on: true,
        };
        assert!(close(on.at(0.2).trail, 1.0));
        assert!(!on.at(0.99).track_red);
        assert!(on.at(1.0).track_red);
    }

    #[test]
    fn a_dragged_knob_at_the_start_shows_no_red() {
        let travel = 36.0;
        assert_eq!(Frame::dragged(0.0, travel).trail, 0.0);
        assert!(close(Frame::dragged(1.0, travel).trail, 1.0));
        assert_eq!(Frame::dragged(0.5, travel).words, 0.0);
    }

    #[test]
    fn drags_follow_the_pointer_and_a_short_push_flips() {
        assert!(close(drag_position(false, 18.0, 36.0), 0.5));
        assert_eq!(drag_position(false, -10.0, 36.0), 0.0);
        assert_eq!(drag_position(true, 50.0, 36.0), 1.0);
        assert_eq!(drag_position(true, 5.0, 0.0), 1.0);
        let flips = |on, dx| drag_flips(on, dx, 36.0, went_far(dx, 36.0));
        // A short push is enough, and so is an unsteady click.
        assert!(flips(false, 10.0) && flips(true, -10.0));
        assert!(flips(false, 5.0) && flips(false, 90.0));
        // The wrong way, or brought back: nothing.
        assert!(!flips(true, 30.0) && !flips(false, -30.0));
        assert!(!drag_flips(false, 2.0, 36.0, true));
        assert!(lands_on(0.51));
        assert!(!lands_on(0.5));
    }

    #[test]
    fn a_move_after_a_drag_brings_the_words_back() {
        let from = Frame::dragged(0.8, 36.0);
        let settle = Move { from, to_on: true };
        assert_eq!(settle.at(0.0).words, 0.0);
        assert!(close(settle.at(1.0).words, 1.0));
        assert!(close(settle.at(1.0).knob, 1.0));
    }

    #[test]
    fn the_knob_never_goes_past_its_side() {
        let on = Move {
            from: Frame::resting(false),
            to_on: true,
        };
        let peak = (0..=100)
            .map(|i| on.at(i as f32 / 100.0).knob)
            .fold(0.0, f32::max);
        assert!(peak <= 1.0 + 1e-4, "{peak}");
    }

    #[test]
    fn the_knob_sinks_and_comes_back() {
        assert!(close(sink(true, 0.0), 0.0));
        assert!(close(sink(true, 1.0), 1.0));
        assert!(close(sink(false, 0.0), 1.0));
        assert!(close(sink(false, 1.0), 0.0));
    }
}

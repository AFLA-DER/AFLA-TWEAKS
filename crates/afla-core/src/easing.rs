//! Easing curves shared by the app and by the logic that times its motion
//! (the switch in `slider.rs`). Times and values go from 0 to 1.

/// A CSS cubic-bezier curve at `x` (0-1): finds the point whose x is `x`
/// (Newton's method) and gives its y.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    let along = |t: f32, a: f32, b: f32| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    let slope = |t: f32, a: f32, b: f32| {
        let u = 1. - t;
        3. * u * u * a + 6. * u * t * (b - a) + 3. * t * t * (1. - b)
    };
    let mut t = x;
    for _ in 0..12 {
        let d = slope(t, x1, x2);
        if d.abs() < 1e-6 {
            break;
        }
        t = (t - (along(t, x1, x2) - x) / d).clamp(0., 1.);
    }
    along(t, y1, y2)
}

/// Emil Kowalski's curve for something moving across the screen,
/// cubic-bezier(0.77, 0, 0.175, 1): slow at both ends, fast in the middle.
pub fn in_out_strong(t: f32) -> f32 {
    cubic_bezier(0.77, 0., 0.175, 1., t)
}

#[cfg(test)]
mod tests {
    use super::in_out_strong;

    #[test]
    fn the_in_out_curve_starts_and_ends_slowly() {
        assert!(in_out_strong(0.).abs() < 1e-3);
        assert!((in_out_strong(1.) - 1.).abs() < 1e-3);
        assert!(in_out_strong(0.1) < 0.05);
        assert!(in_out_strong(0.9) > 0.95);
        // Never past the end: no bounce.
        assert!((0..=100).all(|i| in_out_strong(i as f32 / 100.) <= 1.0 + 1e-4));
    }
}

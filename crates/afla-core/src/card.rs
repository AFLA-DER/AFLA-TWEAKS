//! The user's card: a sheet of black carbon fiber, laminated, with a drawing
//! printed on it, tilted under a red light. Only arithmetic, so it can be
//! tried anywhere.

/// The drawing, 4 bytes a pixel, red first, its colors already multiplied by
/// how solid they are: where nothing is printed the carbon shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// How the card is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Turned to its right and leaned back, in radians.
    pub yaw: f32,
    pub pitch: f32,
    /// Where the band of light crosses it: 0 the middle, about ±1.5 off it.
    pub light: f32,
}

/// The most it leans, and how near the eye is (in card widths).
pub const MAX_TILT: f32 = 0.22;
const EYE: f32 = 2.6;
/// The corners, as a share of the height.
const CORNER: f32 = 0.055;

impl Pose {
    /// Leaning towards the mouse, `x` and `y` from -1 to 1 across the card.
    pub fn towards(x: f32, y: f32) -> Self {
        let (x, y) = (x.clamp(-1., 1.), y.clamp(-1., 1.));
        Self {
            yaw: x * MAX_TILT,
            pitch: -y * MAX_TILT,
            light: x * 0.9 + y * 0.35,
        }
    }

    /// A step to `goal`, `seconds` later: quick at first, never past it.
    pub fn near(self, goal: Self, seconds: f32) -> Self {
        let share = 1. - (-seconds.max(0.) * 9.).exp();
        let step = |from: f32, to: f32| from + (to - from) * share;
        Self {
            yaw: step(self.yaw, goal.yaw),
            pitch: step(self.pitch, goal.pitch),
            light: step(self.light, goal.light),
        }
    }

    pub fn is_at(self, goal: Self) -> bool {
        let far = |a: f32, b: f32| (a - b).abs() > 0.002;
        !(far(self.yaw, goal.yaw) || far(self.pitch, goal.pitch) || far(self.light, goal.light))
    }

    /// From a pixel of the picture, both from the middle, to the card's own:
    /// `[x, y, w]`, to divide by `w`. The plane turned around both axes and
    /// seen from `eye`, the other way round.
    fn back(self, eye: f32) -> [[f32; 3]; 3] {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let there = [
            [cos_yaw, sin_pitch * sin_yaw, 0.],
            [0., cos_pitch, 0.],
            [-sin_yaw / eye, sin_pitch * cos_yaw / eye, 1.],
        ];
        inverse(there)
    }
}

fn inverse(m: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let minor = |r: [usize; 2], c: [usize; 2]| {
        m[r[0]][c[0]] * m[r[1]][c[1]] - m[r[0]][c[1]] * m[r[1]][c[0]]
    };
    let others = [[1, 2], [0, 2], [0, 1]];
    let cofactor = |r: usize, c: usize| {
        let sign = if (r + c).is_multiple_of(2) { 1. } else { -1. };
        sign * minor(others[r], others[c])
    };
    let size: f32 = (0..3).map(|c| m[0][c] * cofactor(0, c)).sum();
    std::array::from_fn(|r| std::array::from_fn(|c| cofactor(c, r) / size))
}

/// The room a tilted card needs around it, as a share of its size.
pub const ROOM: f32 = 1.12;

/// The app's red, whatever accent the user chose: the light has it.
const RED: [f32; 3] = [255., 0., 51.];
/// Where the laminate mirrors the lamp itself: almost white.
const LAMP: [f32; 3] = [255., 196., 206.];

/// How much light falls along the card, a table so that each pixel is cheap:
/// the red one the fibers catch and the lamp's own, for `LIGHT_STEPS` places.
const LIGHT_STEPS: usize = 1024;
/// The places the table covers, on each side of the light.
const LIGHT_REACH: f32 = 3.;

fn light_table() -> Vec<[f32; 2]> {
    (0..LIGHT_STEPS)
        .map(|step| {
            let at = (step as f32 / LIGHT_STEPS as f32 * 2. - 1.) * LIGHT_REACH;
            let bell = |middle: f32, width: f32| (-((at - middle) / width).powi(2)).exp();
            [
                0.80 * bell(0., 0.24) + 0.16 * bell(0., 0.75),
                0.26 * bell(0.05, 0.040) + 0.12 * bell(0.16, 0.018),
            ]
        })
        .collect()
}

/// A bundle of fibers, as a share of the card's height.
const BUNDLE: f32 = 0.0145;

/// The weave at a place of the card: how black it is not, and how much of the
/// light it catches. Each bundle passes over two others and under two, a step
/// further on every row (a "2x2 twill"), and bends as it does: the bright
/// spot on it moves with the light.
fn weave(u: f32, v: f32, bundle: f32, pose: Pose) -> (f32, f32) {
    let (x, y) = (u / bundle, v / bundle);
    let (column, row) = (x.floor(), y.floor());
    let (x, y) = (x - column, y - row);
    let step = (column as i32 + row as i32).rem_euclid(4);
    // Down the card or across it: where in the bundle, and along its bend.
    let (across, along, turned) = if step < 2 {
        (x, (step as f32 + y) / 2., pose.pitch)
    } else {
        (y, ((step - 2) as f32 + x) / 2., pose.yaw)
    };
    let round = 1. - (across * 2. - 1.).powi(4);
    let bend = along - 0.5 - turned * 1.4;
    let shine = round * (1. - bend * bend * 3.4).max(0.);
    (2. + 20. * shine, 0.04 + 0.96 * shine * shine)
}

/// The order of the colors in the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Rgba,
    Bgra,
}

/// The card in a picture of `size`, its middle in the middle: 4 bytes a pixel,
/// see-through around it. `face` is as in `Order::Rgba`.
pub fn paint(face: &Face, pose: Pose, size: (u32, u32), order: Order) -> Vec<u8> {
    let (width, height) = (size.0 as usize, size.1 as usize);
    let mut out = vec![0; width * height * 4];
    if width == 0 || height == 0 || face.width < 2 || face.height < 2 {
        return out;
    }
    let table = light_table();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let rows = height.div_ceil(threads);
    std::thread::scope(|scope| {
        for (part, rows_out) in out.chunks_mut(rows * width * 4).enumerate() {
            let table = &table;
            scope.spawn(move || paint_rows(face, pose, size, order, table, part * rows, rows_out));
        }
    });
    out
}

fn paint_rows(
    face: &Face,
    pose: Pose,
    size: (u32, u32),
    order: Order,
    table: &[[f32; 2]],
    first: usize,
    out: &mut [u8],
) {
    let (wide, high) = (face.width as f32, face.height as f32);
    let (half_x, half_y) = (wide / 2., high / 2.);
    let corner = high * CORNER;
    let edge = (high * 0.005).max(1.);
    let bundle = high * BUNDLE;
    let back = pose.back(wide * EYE);
    for (row, line) in out.chunks_mut(size.0 as usize * 4).enumerate() {
        let y = (first + row) as f32 + 0.5 - size.1 as f32 / 2.;
        for (column, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = column as f32 + 0.5 - size.0 as f32 / 2.;
            let at = |r: usize| back[r][0] * x + back[r][1] * y + back[r][2];
            let far = at(2);
            let (u, v) = (at(0) / far, at(1) / far);
            // How far outside the rounded edge, negative inside.
            let (out_x, out_y) = (u.abs() - half_x + corner, v.abs() - half_y + corner);
            let outside = out_x.max(0.).hypot(out_y.max(0.)) + out_x.max(out_y).min(0.) - corner;
            if outside >= 0.5 {
                continue;
            }
            let place = (u * 0.84 + v * 0.54) / half_x - pose.light;
            let step = (place / LIGHT_REACH + 1.) / 2. * LIGHT_STEPS as f32;
            let [glow, lamp] = table[(step.max(0.) as usize).min(LIGHT_STEPS - 1)];
            // The edge of the laminate catches it too, from the top left.
            let rim = (1. + (outside + edge) / edge).clamp(0., 1.)
                * if u / half_x + v / half_y < 0. {
                    0.75
                } else {
                    0.30
                };
            let (carbon, caught) = weave(u, v, bundle, pose);
            let ink = sample(face, u + half_x - 0.5, v + half_y - 0.5);
            let bare = 1. - ink[3] / 255.;
            // What is printed stays easy to read: it takes much less of it.
            let red = glow * (bare * caught * 0.85 + (1. - bare) * 0.10) + rim;
            for channel in 0..3 {
                let base = ink[channel] + carbon * bare;
                let under = base + (RED[channel] - base) * red.min(1.);
                let lit = under + (LAMP[channel] - under) * lamp;
                let to = match order {
                    Order::Rgba => channel,
                    Order::Bgra => 2 - channel,
                };
                pixel[to] = lit.clamp(0., 255.) as u8;
            }
            pixel[3] = ((0.5 - outside).min(1.) * 255.) as u8;
        }
    }
}

/// The drawing's color between four of its pixels.
fn sample(face: &Face, x: f32, y: f32) -> [f32; 4] {
    let x = x.clamp(0., face.width as f32 - 1.001);
    let y = y.clamp(0., face.height as f32 - 1.001);
    let (left, top) = (x as usize, y as usize);
    let (across, down) = (x - left as f32, y - top as f32);
    let start = (top * face.width as usize + left) * 4;
    let below = start + face.width as usize * 4;
    std::array::from_fn(|channel| {
        let pixel = |at: usize| f32::from(face.pixels[at + channel]);
        let above = pixel(start) + (pixel(start + 4) - pixel(start)) * across;
        let under = pixel(below) + (pixel(below + 4) - pixel(below)) * across;
        above + (under - above) * down
    })
}

/// A file's name with this name in it: without what Windows doesn't allow.
pub fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
        .collect();
    match clean.trim().trim_end_matches('.') {
        "" => "AFLA TWEAKS.png".into(),
        name => format!("AFLA TWEAKS - {name}.png"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red(width: u32, height: u32) -> Face {
        Face {
            width,
            height,
            pixels: [200, 0, 40, 255].repeat((width * height) as usize),
        }
    }

    fn pixel(picture: &[u8], width: u32, (x, y): (u32, u32)) -> [u8; 4] {
        let at = ((y * width + x) * 4) as usize;
        picture[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn flat_and_away_from_the_light_it_is_the_drawing() {
        let pose = Pose {
            light: 9.,
            ..Pose::default()
        };
        let flat = paint(&red(200, 120), pose, (240, 160), Order::Rgba);
        assert_eq!(pixel(&flat, 240, (120, 80)), [200, 0, 40, 255]);
        let other = paint(&red(200, 120), pose, (240, 160), Order::Bgra);
        assert_eq!(pixel(&other, 240, (120, 80)), [40, 0, 200, 255]);
        // Nothing around it, and its corners are round.
        assert_eq!(pixel(&flat, 240, (5, 80))[3], 0);
        assert_eq!(pixel(&flat, 240, (20, 20))[3], 0);
        assert_eq!(pixel(&flat, 240, (40, 21))[3], 255);
    }

    #[test]
    fn where_nothing_is_printed_it_is_black_carbon() {
        let bare = Face {
            pixels: vec![0; 200 * 120 * 4],
            ..red(200, 120)
        };
        let dark = Pose {
            light: 9.,
            ..Pose::default()
        };
        let picture = paint(&bare, dark, (200, 120), Order::Rgba);
        let middle: Vec<u8> = (60..140)
            .map(|x| pixel(&picture, 200, (x, 60))[1])
            .collect();
        let (low, high) = (middle.iter().min(), middle.iter().max());
        // Never gray, and its weave can be seen.
        assert!(high <= Some(&26) && low <= Some(&6), "{low:?} {high:?}");
        assert!(high >= Some(&16), "{high:?}");
    }

    #[test]
    fn the_light_shines_where_it_is() {
        let paint = |light| {
            let pose = Pose {
                light,
                ..Pose::default()
            };
            let bare = Face {
                pixels: vec![0; 200 * 120 * 4],
                ..red(200, 120)
            };
            // The red of the middle, all of it: single fibers are dark.
            let picture = paint(&bare, pose, (200, 120), Order::Rgba);
            (90..110)
                .flat_map(|x| (50..70).map(move |y| (x, y)))
                .map(|at| i32::from(pixel(&picture, 200, at)[0]))
                .sum::<i32>()
                / 400
        };
        assert!(paint(0.) > paint(1.) + 40, "{} {}", paint(0.), paint(1.));
    }

    #[test]
    fn tilted_every_way_it_stays_in_its_room() {
        let face = red(400, 250);
        let size = ((400. * ROOM) as u32, (250. * ROOM) as u32);
        for (x, y) in [
            (-1., -1.),
            (1., -1.),
            (1., 1.),
            (-1., 1.),
            (1., 0.),
            (0., 1.),
        ] {
            let picture = paint(&face, Pose::towards(x, y), size, Order::Rgba);
            for column in 0..size.0 {
                assert_eq!(pixel(&picture, size.0, (column, 0))[3], 0);
                assert_eq!(pixel(&picture, size.0, (column, size.1 - 1))[3], 0);
            }
            for row in 0..size.1 {
                assert_eq!(pixel(&picture, size.0, (0, row))[3], 0);
                assert_eq!(pixel(&picture, size.0, (size.0 - 1, row))[3], 0);
            }
        }
    }

    #[test]
    fn it_gets_there_and_stops() {
        let goal = Pose::towards(1., -1.);
        let mut pose = Pose::default();
        for _ in 0..120 {
            pose = pose.near(goal, 1. / 60.);
        }
        assert!(pose.is_at(goal));
        assert!(!Pose::default().is_at(goal));
        // A long pause between two frames doesn't throw it past.
        assert!(Pose::default().near(goal, 5.).is_at(goal));
    }

    #[test]
    fn file_names_windows_accepts() {
        assert_eq!(file_name("Anna"), "AFLA TWEAKS - Anna.png");
        assert_eq!(file_name(r"a\b:c?"), "AFLA TWEAKS - abc.png");
        assert_eq!(file_name(" .. "), "AFLA TWEAKS.png");
        assert_eq!(file_name(""), "AFLA TWEAKS.png");
    }
}

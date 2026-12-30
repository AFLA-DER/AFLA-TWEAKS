//! The New Year theme (Settings › Appearance): a sky with fireworks and a city
//! behind every page, a light for each active tweak, and the countdown to
//! midnight. It stands over the theme chosen, and when it is off nothing of it
//! is drawn or kept.
//!
//! `Shell` is the root of the main window: the sky, then the app, then the
//! sparks that fly over it. While only the fireworks move, the app under them
//! is not drawn again: its last picture is used.

mod city;
pub mod options;
mod paint;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use afla_core::party::Tint;
use afla_core::party::fireworks::{Fireworks, Layer, Rocket, Shell as Opens};
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};

use crate::motion::Motion;
use crate::pages::Page;
use crate::settings_store::settings;
use crate::theme::Palette;
use city::{City, Drones, Now};
use paint::Brush;

/// Without the mouse or the keyboard for this long, the sky stands still.
const REST_AFTER: Duration = Duration::from_secs(60);
/// How long the sky takes to stop, or to start again (seconds).
const SLOWS: f32 = 0.8;
/// Between two frames of the background, and of what the user set off.
const CALM_FRAME: Duration = Duration::from_millis(30);
const QUICK_FRAME: Duration = Duration::from_millis(15);
/// The app's own picture is drawn again at least this often.
const APP_FRAME: Duration = Duration::from_millis(300);
/// And at every frame for this long after the user touched something.
const HANDS_ON: Duration = Duration::from_millis(150);
/// Free room at a side of the page, from which it has fireworks of its own.
const SIDE: f32 = 84.;

/// Everything that moves in the party.
pub struct Stage {
    show: Fireworks,
    city: City,
    drones: Drones,
    /// Which windows are lit: one for each active tweak.
    lit: Vec<bool>,
    /// The time of the party: it goes with `pace`, so at rest it stands.
    clock: f32,
    pace: f32,
    /// The lights go on one after the other from here (seconds).
    reveal: f32,
    last: Option<Instant>,
    /// Seconds to the next rocket, and how many left.
    next: f32,
    turn: usize,
}

impl Stage {
    fn new(year: i32) -> Self {
        Self {
            show: Fireworks::new(Instant::now().elapsed().subsec_nanos() ^ 0x2027),
            city: City::new(0., 0.),
            drones: Drones::new(year),
            lit: Vec::new(),
            // A moment with the lanterns well spread.
            clock: 3.,
            pace: 0.,
            reveal: 0.,
            last: None,
            next: 0.5,
            turn: 0,
        }
    }

    /// Goes on to now; false when nothing moves any more.
    fn step(&mut self, m: Motion, live: bool, home: bool, side: f32) -> bool {
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0., |last| (now - last).as_secs_f32())
            .min(0.05)
            * m.speed;
        if !m.full() {
            self.show.clear();
            (self.pace, self.reveal, self.last) = (0., 99., None);
            return false;
        }
        let way = if live { 1. } else { -1. };
        self.pace = (self.pace + way * dt / SLOWS).clamp(0., 1.);
        self.clock += dt * self.pace;
        self.reveal += dt;
        self.next -= dt;
        if live && self.pace > 0.8 && self.next < 0. {
            self.launch(home, side);
        }
        self.show.step(dt);
        let moves = live || self.pace > 0. || !self.show.quiet();
        if !moves {
            self.last = None;
        }
        moves
    }

    /// A firework of the background, where the page leaves the sky in sight.
    fn launch(&mut self, home: bool, side: f32) {
        let [w, h] = self.city.size;
        let chance = &mut self.show.chance;
        self.next = if home {
            chance.between(0.65, 1.55)
        } else {
            chance.between(1.1, 2.4)
        };
        self.turn += 1;
        // The lights that draw figures have the other side.
        let left = if side < SIDE {
            self.turn.is_multiple_of(2)
        } else {
            home != self.turn.is_multiple_of(4)
        };
        let (edge, high) = if side > 70. {
            (
                side * chance.between(0.12, 0.98),
                chance.between(0.17, 0.62),
            )
        } else {
            (w * chance.next() * 0.4, chance.between(0.14, 0.34))
        };
        let power = if home {
            chance.between(0.85, 1.25)
        } else {
            chance.between(0.7, 1.)
        };
        let to = [if left { edge } else { w - edge }, h * high];
        let from = [to[0] + chance.around(35.), h - 120.];
        let up = chance.between(0.62, 0.88);
        let tint = chance.pick(&Tint::BRIGHT);
        self.show.rocket(
            0.,
            up,
            Rocket {
                layer: Layer::Sky,
                from,
                to,
                tint,
                bright: false,
                opens: Some(Opens {
                    tint: Some(tint),
                    ambient: true,
                    ..Opens::of(power)
                }),
            },
        );
    }
}

/// The party going on; there only while the theme is on.
struct Party(Rc<RefCell<Stage>>);
impl Global for Party {}

thread_local! {
    /// Where the page is, and how wide its column is (pixels), as last drawn.
    static AREA: Cell<Bounds<Pixels>> = const { Cell::new(Bounds {
        origin: Point { x: px(0.), y: px(0.) },
        size: Size { width: px(0.), height: px(0.) },
    }) };
    static COLUMN: Cell<Option<f32>> = const { Cell::new(None) };
    /// When the user last moved the mouse or pressed something.
    static TOUCHED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The page being drawn has a column this wide in the middle of its area.
pub fn column(width: Option<f32>) {
    COLUMN.set(width);
}

/// Notes where the page is: the sky is quiet behind it.
pub fn page_area() -> impl IntoElement {
    canvas(|_, _, _| {}, |area, _, _, _| AREA.set(area))
        .absolute()
        .size_full()
}

/// The root of the main window.
pub struct Shell {
    app: Entity<AflaApp>,
    /// This frame is only for what flies: nothing changed in the app.
    only_sky: bool,
    /// A frame is on its way.
    asked: bool,
    app_drawn: Instant,
    _active: Subscription,
}

impl Shell {
    pub fn new(app: Entity<AflaApp>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let active = cx.observe_window_activation(window, |_, _, cx| {
            touch();
            cx.notify();
        });
        Self {
            app,
            only_sky: false,
            asked: false,
            app_drawn: Instant::now(),
            _active: active,
        }
    }

    /// Asks for the next frame of the sky, not sooner than it is needed.
    fn ask(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.asked {
            return;
        }
        self.asked = true;
        let this = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let _ = this.update(cx, |shell, cx| {
                shell.asked = false;
                let Some(stage) = cx.try_global::<Party>().map(|party| party.0.clone()) else {
                    return;
                };
                let stage = stage.borrow();
                let gap = if stage.show.sparks.iter().any(|spark| !spark.ambient) {
                    QUICK_FRAME
                } else {
                    CALM_FRAME
                };
                if stage.last.is_some_and(|last| last.elapsed() < gap) {
                    drop(stage);
                    shell.ask(window, cx);
                } else {
                    shell.only_sky = true;
                    cx.notify();
                }
            });
        });
    }
}

fn touch() {
    TOUCHED.set(Some(Instant::now()));
}

fn untouched_for() -> Duration {
    TOUCHED.get().map_or(Duration::MAX, |then| then.elapsed())
}

/// Whether the window is in front. Development builds only:
/// AFLA_DEV_PARTY_FRONT=1 says so for a window tried on the other screen.
fn in_front(window: &Window) -> bool {
    window.is_window_active() || dev_env("AFLA_DEV_PARTY_FRONT").is_some()
}

/// Hears the mouse and the keyboard before the app does: they wake the sky.
fn listen(shell: WeakEntity<Shell>, window: &mut Window) {
    let heard = move |cx: &mut App| {
        let asleep = untouched_for() > REST_AFTER;
        touch();
        if asleep {
            let _ = shell.update(cx, |_, cx| cx.notify());
        }
    };
    let on = heard.clone();
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, _, cx| {
        if phase.capture() {
            on(cx);
        }
    });
    let on = heard.clone();
    window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
        if phase.capture() {
            on(cx);
        }
    });
    let on = heard.clone();
    window.on_mouse_event(move |_: &ScrollEvent, phase, _, cx| {
        if phase.capture() {
            on(cx);
        }
    });
    window.on_key_event(move |_: &KeyDownEvent, phase, _, cx| {
        if phase.capture() {
            heard(cx);
        }
    });
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let only_sky = std::mem::take(&mut self.only_sky);
        let s = settings(cx);
        if !s.party {
            if cx.has_global::<Party>() {
                cx.remove_global::<Party>();
            }
            return self.app.clone().into_any_element();
        }
        let today = chrono::Local::now();
        if !cx.has_global::<Party>() {
            let eve = afla_core::party::eve(
                chrono::Datelike::year(&today),
                chrono::Datelike::month(&today),
                chrono::Datelike::day(&today),
            );
            cx.set_global(Party(Rc::new(RefCell::new(Stage::new(eve.year)))));
            touch();
        }
        let stage = cx.global::<Party>().0.clone();
        let p = *cx.global::<Palette>();
        let m = Motion::of(cx);
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let app = self.app.read(cx);
        let home = app.page == Page::Dashboard;
        let bars = app.below_bars(s) * s.text_factor();
        let quiet: Vec<Bounds<Pixels>> = if home {
            app.quiet_home()
        } else {
            let width = COLUMN.get().map(|width| (width + 24.) * s.text_factor());
            vec![column_of(AREA.get(), width)]
        };
        let area = AREA.get();
        let side = if home {
            (f32::from(area.size.width) - 580. * s.text_factor()) / 2.
        } else {
            quiet
                .first()
                .map_or(0., |column| f32::from(column.origin.x - area.origin.x))
        };
        let lit = app
            .tweak_states()
            .into_iter()
            .map(|(_, state)| state == Ok(true))
            .collect();
        {
            let mut stage = stage.borrow_mut();
            if stage.city.size != [w, h] {
                stage.city = City::new(w, h);
            }
            stage.lit = lit;
            stage.show.no_flashes = !s.party_flashes;
            let live = in_front(window) && untouched_for() < REST_AFTER;
            // Behind the other programs nothing goes on, not even to its end.
            if !in_front(window) {
                stage.show.clear();
                stage.pace = 0.;
            }
            if stage.step(m, live, home, side) {
                self.ask(window, cx);
            }
        }
        // While the user does something, and now and then, all of it is drawn.
        let whole = !only_sky || untouched_for() < HANDS_ON || self.app_drawn.elapsed() > APP_FRAME;
        if whole {
            self.app_drawn = Instant::now();
        }
        let app = if whole {
            div().size_full().child(self.app.clone()).into_any_element()
        } else {
            div()
                .size_full()
                .child(
                    self.app
                        .clone()
                        .cached(StyleRefinement::default().size_full()),
                )
                .into_any_element()
        };
        let over = stage.clone();
        let time = {
            use chrono::Timelike as _;
            (today.hour() as f32, today.minute() as f32)
        };
        let this = cx.weak_entity();
        div()
            .size_full()
            .relative()
            .bg(p.background)
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        listen(this, window);
                        let stage = stage.borrow();
                        let brush = &mut Brush { window, p };
                        stage.paint_sky(brush, home, area, side, bars, time);
                        for part in quiet {
                            veil(brush, part, home);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(app)
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let stage = over.borrow();
                        let brush = &mut Brush { window, p };
                        brush.lights(&stage.show.glows, &stage.show.heads, Layer::Over);
                        brush.sparks(&stage.show.sparks, Layer::Over);
                    },
                )
                .absolute()
                .size_full(),
            )
            .into_any_element()
    }
}

/// The column of the page, or all of it.
fn column_of(area: Bounds<Pixels>, width: Option<f32>) -> Bounds<Pixels> {
    let width = width.map_or(area.size.width, |width| px(width).min(area.size.width));
    Bounds {
        origin: point(
            area.origin.x + (area.size.width - width) / 2.,
            area.origin.y,
        ),
        size: size(width, area.size.height),
    }
}

/// Behind the words the sky is dark, without an edge.
fn veil(brush: &mut Brush, part: Bounds<Pixels>, home: bool) {
    let strength = if home { 0.86 } else { 0.8 };
    let blur = if home { 26. } else { 18. };
    brush.window.paint_drop_shadows(
        part,
        Corners::all(px(24.)),
        &[BoxShadow {
            color: brush.p.background.opacity(strength),
            offset: point(px(0.), px(0.)),
            blur_radius: px(blur),
            spread_radius: px(if home { 14. } else { 0. }),
            inset: false,
        }],
    );
}

impl Stage {
    fn paint_sky(
        &self,
        brush: &mut Brush,
        home: bool,
        area: Bounds<Pixels>,
        side: f32,
        bars: f32,
        time: (f32, f32),
    ) {
        self.city.sky(brush, self.clock, self.pace);
        if side >= SIDE {
            let (left, wide) = (f32::from(area.origin.x), f32::from(area.size.width));
            let middle = if home {
                left + wide - side / 2.
            } else {
                left + side / 2.
            };
            let y = self.city.size[1] * if home { 0.5 } else { 0.55 };
            self.drones
                .paint(brush, [middle, y], (side * 0.42).min(116.), self.clock);
        }
        brush.lights(&self.show.glows, &self.show.heads, Layer::Sky);
        brush.sparks(&self.show.sparks, Layer::Sky);
        let now = Now {
            clock: self.clock,
            lit: &self.lit,
            reveal: self.reveal,
            dark: 0.,
            all: false,
            time,
        };
        self.city.paint(brush, &now, &self.show.glows);
        city::string_of_lights(
            brush,
            bars,
            self.city.size[0],
            self.clock,
            self.pace,
            self.reveal,
        );
    }
}

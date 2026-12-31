//! The New Year theme (Settings › Appearance): a sky with fireworks and a city
//! behind every page, a light for each active tweak, and the countdown to
//! midnight. It stands over the theme chosen, and when it is off nothing of it
//! is drawn or kept.
//!
//! `Shell` is the root of the main window: the sky, then the app, then the
//! sparks that fly over it. While only the fireworks move, the app under them
//! is not drawn again: its last picture is used.

mod city;
pub mod dress;
pub mod gala;
pub mod live;
pub mod options;
pub mod paint;
pub mod small;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use afla_core::party::fireworks::{Fireworks, Layer, Shell as Opens};
use afla_core::settings::AnimationLevel;
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};

use crate::motion::Motion;
use crate::pages::Page;
use crate::settings_store::settings;
use crate::theme::Palette;
use city::{City, Drones, Now};
use gala::{Gala, Wish};
use paint::Brush;

/// Without the mouse or the keyboard for this long, in any program, the sky
/// stands still.
const REST_AFTER: Duration = Duration::from_secs(60);
/// How often it is asked whether the window is seen, and whether the user is
/// back.
const LOOK: Duration = Duration::from_secs(1);
/// How long the sky takes to stop, or to start again (seconds).
const SLOWS: f32 = 0.8;
/// Between two frames of the background, and of what the user set off.
const CALM_FRAME: Duration = Duration::from_millis(30);
const QUICK_FRAME: Duration = Duration::from_millis(15);
/// Of the countdown, without the animations.
const STILL_FRAME: Duration = Duration::from_millis(200);
/// Without the focus all goes on, a little lighter.
const BESIDE_FRAME: Duration = Duration::from_millis(30);
/// The same where the graphics driver holds back the programs without the
/// focus: NVIDIA's can stop at 20 frames a second, and it waits by running in
/// circles inside our own thread, half a core for nothing. Asked for a little
/// less than that, it never has to wait.
const HELD_FRAME: Duration = Duration::from_millis(52);
/// A frame that takes this long to be handed over was held back; after this
/// many in a row it is the driver, not a moment of work elsewhere.
const HELD: Duration = Duration::from_millis(25);
const HELD_TIMES: u8 = 3;
/// The app's own picture is drawn again at least this often.
const APP_FRAME: Duration = Duration::from_millis(300);
/// And at every frame for this long after the user touched something.
const HANDS_ON: Duration = Duration::from_millis(150);
/// Free room at a side of the page, from which it has fireworks of its own.
const SIDE: f32 = 84.;

/// Goes inside what is a control of the window (`window_control_area`), to
/// remember its place for `keep_controls`.
pub fn control(area: WindowControlArea) -> impl IntoElement {
    let there = move |bounds, _: &mut Window, _: &mut App| {
        CONTROLS.with_borrow_mut(|all| {
            if !all.contains(&(area, bounds)) {
                all.push((area, bounds));
            }
        });
    };
    canvas(there, |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}

/// A frame that uses the app's last picture loses its controls: GPUI doesn't
/// keep them with the picture, and a click on one would do nothing. They stand
/// here again, beneath the app, so what covers one still covers it.
fn keep_controls(drawn: bool, window: &mut Window) -> Vec<(WindowControlArea, Hitbox)> {
    if drawn {
        CONTROLS.with_borrow_mut(Vec::clear);
    }
    let all = CONTROLS.with_borrow(Vec::clone);
    (all.into_iter())
        .map(|(area, bounds)| (area, window.insert_hitbox(bounds, HitboxBehavior::Normal)))
        .collect()
}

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
    /// How many frames in a row were held back.
    late: Cell<u8>,
    /// Seconds to the next rocket, and how many left.
    next: f32,
    turn: usize,
    year: i32,
    gala: Option<Gala>,
    /// A midnight that is not the real one: seen again, or tried.
    other_midnight: Option<Instant>,
    /// The user closed the countdown in its last minute.
    skip: bool,
    /// Milliseconds to midnight at the last step.
    before: i64,
    /// The tweaks in the order of their windows.
    tweaks: Vec<&'static str>,
    switched: dress::Switched,
    goes: live::Goes,
    /// Letters written over the page, typed on the keyboard being tried.
    typed: Vec<afla_core::party::signs::Sign>,
    marks: Vec<afla_core::party::signs::Mark>,
    /// The sky moves: the window is seen and somebody uses the PC, or watches
    /// the countdown.
    live: bool,
    /// What the user does sets off something: all the animations, in sight.
    moving: bool,
    /// The main window: only what is done there sets off something.
    window: Option<WindowId>,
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
            late: Cell::new(0),
            next: 0.5,
            turn: 0,
            year,
            gala: None,
            // Development builds only: AFLA_DEV_MIDNIGHT=<seconds from now>.
            other_midnight: dev_env("AFLA_DEV_MIDNIGHT")
                .and_then(|seconds| seconds.parse().ok())
                .map(|seconds| Instant::now() + Duration::from_secs(seconds)),
            skip: false,
            before: 0,
            tweaks: Vec::new(),
            switched: Default::default(),
            goes: Default::default(),
            typed: Vec::new(),
            marks: Vec::new(),
            live: false,
            moving: false,
            window: None,
        }
    }

    /// Milliseconds to midnight; less than zero once it has passed.
    fn to_midnight(&self) -> i64 {
        let now = Instant::now();
        match self.other_midnight {
            Some(then) if then > now => (then - now).as_millis() as i64,
            Some(then) => -((now - then).as_millis() as i64),
            None => options::to_midnight(self.year),
        }
    }

    /// In the first days of the year the countdown starts again, near its end.
    fn replay(&mut self) {
        if self.to_midnight() <= 0 {
            self.other_midnight = Some(Instant::now() + Duration::from_secs(10));
        }
    }

    fn close_gala(&mut self) {
        self.gala = None;
        self.show.clear();
        let left = self.to_midnight();
        self.skip = left > 0;
        if left <= 0 {
            self.other_midnight = None;
        }
    }

    /// Goes on to now; false when nothing moves any more.
    fn step(&mut self, m: Motion, live: bool, home: bool, side: f32, wish: &Wish) -> bool {
        let now = Instant::now();
        let gone = self
            .last
            .replace(now)
            .map_or(0., |last| (now - last).as_secs_f32());
        let ms = self.to_midnight();
        let came = self.before > 0 && ms <= 0;
        self.before = ms;
        let level = if live { m.level } else { AnimationLevel::Off };
        let shown = self.gala.is_some();
        let longest = if m.full() { 0.05 } else { 1. };
        self.step_gala(gone.min(longest), level, ms, wish);
        if shown && self.gala.is_none() {
            self.close_gala();
        }
        if !m.full() {
            self.show.clear();
            (self.pace, self.reveal) = (0., 99.);
            let waits = live && self.gala.is_some();
            if !waits {
                self.last = None;
            }
            return waits;
        }
        // The countdown goes with the real time, whatever the speed chosen.
        let dt = gone.min(0.05) * if shown { 1. } else { m.speed };
        if came && !shown && live {
            for index in 0..8 {
                self.launch(true, self.city.size[0] * 0.2, index as f32 * 0.2);
            }
        }
        let way = if live { 1. } else { -1. };
        self.pace = (self.pace + way * dt / SLOWS).clamp(0., 1.);
        self.clock += dt * self.pace;
        self.reveal += dt;
        self.next -= dt;
        let busy = self.gala.as_ref().is_some_and(Gala::busy);
        if live && self.pace > 0.8 && self.next < 0. && !busy {
            if self.gala.is_some() {
                self.launch(true, self.city.size[0] * 0.2, 0.);
            } else {
                self.launch(home, side, 0.);
            }
        }
        self.show.step(dt);
        let moves = live || self.pace > 0. || !self.show.quiet();
        if !moves {
            self.last = None;
        }
        moves
    }

    /// A firework of the background, where the page leaves the sky in sight.
    fn launch(&mut self, home: bool, side: f32, delay: f32) {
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
        let opens = Opens {
            ambient: true,
            ..Opens::of(power)
        };
        self.go_up(to, opens, delay);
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
    /// The window's buttons and what moves it, where the app last drew them.
    static CONTROLS: RefCell<Vec<(WindowControlArea, Bounds<Pixels>)>> =
        const { RefCell::new(Vec::new()) };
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
    /// The driver holds back the frames without the focus.
    held: bool,
    /// Turns each time the page has to be drawn again.
    turned: bool,
    /// The seconds the page shows.
    second: u64,
    /// The countdown asked for the whole screen.
    wide: bool,
    /// Wakes the window for the time left it shows, and for the last minute.
    alarm: Option<Task<()>>,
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
            held: false,
            turned: false,
            second: 0,
            wide: false,
            alarm: None,
            _active: active,
        }
    }

    /// The last minute opens by itself, but only over an app that is in front
    /// and that is neither working nor asking something.
    fn open_last_minute(&self, stage: &RefCell<Stage>, window: &Window, cx: &App) {
        let mut stage = stage.borrow_mut();
        let left = stage.to_midnight();
        if !(1..=(afla_core::party::LAST * 1000) as i64).contains(&left) {
            stage.skip = false;
            return;
        }
        let asking = cx
            .try_global::<crate::widgets::TooltipGate>()
            .is_some_and(|gate| gate.modal_open);
        let working = crate::settings_sections::working(self.app.read(cx), cx);
        if !stage.skip && !asking && !working && in_front(window) {
            stage.open_gala(false);
        }
    }

    /// The whole screen while the countdown wants it, then the window as it
    /// was. A window already full, from the Disk space page, stays so.
    fn full_screen(&mut self, wide: bool, window: &mut Window, cx: &mut App) {
        if wide == self.wide || (wide && window.is_fullscreen()) {
            return;
        }
        self.wide = wide;
        window.defer(cx, |window, _| window.toggle_fullscreen());
    }

    /// Asks for the next frame of the sky, not sooner than it is needed.
    fn ask(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.asked {
            return;
        }
        self.asked = true;
        if in_front(window) {
            self.held = false;
        } else if self.held && Motion::of(cx).full() {
            // GPUI offers the frames of a window without the focus every
            // 33 ms: a timer comes closer to what the driver allows.
            cx.spawn(async move |shell, cx| {
                cx.background_executor().timer(HELD_FRAME).await;
                let _ = shell.update(cx, |shell, cx| {
                    (shell.asked, shell.only_sky) = (false, true);
                    cx.notify();
                });
            })
            .detach();
            return;
        }
        let this = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let _ = this.update(cx, |shell, cx| {
                shell.asked = false;
                let Some(stage) = cx.try_global::<Party>().map(|party| party.0.clone()) else {
                    return;
                };
                let stage = stage.borrow();
                let front = in_front(window);
                shell.held = !front && stage.late.get() >= HELD_TIMES;
                let gap = if !Motion::of(cx).full() {
                    STILL_FRAME
                } else if !front {
                    BESIDE_FRAME
                } else if stage.show.sparks.iter().any(|spark| !spark.ambient) {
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

/// Wakes the window when the time left it shows changes: each minute, and each
/// second of the last hour. While the sky stands still it also looks if it can
/// go on: the user came back, or the window is seen again. Not while minimized.
fn alarm(window: &Window, cx: &mut Context<Shell>) -> Task<()> {
    cx.spawn_in(window, async move |shell, cx| {
        let mut shown = None;
        loop {
            let wait = shell.update_in(cx, |_, window, cx| {
                let stage = cx.try_global::<Party>()?.0.clone();
                let left = stage.borrow().to_midnight();
                if is_minimized(window) {
                    shown = None;
                    return Some(Duration::from_millis((left.rem_euclid(60_000) + 15) as u64));
                }
                let every = match left {
                    ..=0 => 600_000,
                    1..=3_661_000 => 1_000,
                    _ => 60_000,
                };
                let time = Some((every, left.div_euclid(every)));
                let seen = is_seen(window);
                let still = !stage.borrow().live;
                let goes_on = still && Motion::of(cx).full() && is_used();
                if seen && (time != shown || goes_on) {
                    shown = time;
                    cx.notify();
                }
                let next = Duration::from_millis((left.rem_euclid(every) + 15) as u64);
                Some(if still { next.min(LOOK) } else { next })
            });
            let Ok(Some(wait)) = wait else {
                return;
            };
            cx.background_executor().timer(wait).await;
        }
    })
}

/// How long the frame being painted takes to be handed over: this runs right
/// after it, when the thread is free again.
fn time_frame(stage: Rc<RefCell<Stage>>, cx: &App) {
    let painted = Instant::now();
    cx.spawn(async move |_| {
        let took = painted.elapsed();
        if dev_env("AFLA_DEV_FPS").is_some() {
            eprintln!("handed over in {:.1} ms", took.as_secs_f32() * 1000.);
        }
        let stage = stage.borrow();
        let late = if took > HELD { stage.late.get() + 1 } else { 0 };
        stage.late.set(late.min(HELD_TIMES));
    })
    .detach();
}

/// Something was set off while the app was being drawn.
fn wake(window: &Window) {
    touch();
    crate::widgets::redraw_after(window);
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

/// Minimized, nothing of the party goes on.
fn is_minimized(window: &Window) -> bool {
    crate::tray_menu::hwnd(window).is_some_and(afla_system::desktop::is_minimized)
}

/// Whether something of the window can be seen: also beside the program in
/// use, or on another screen. Behind one that hides all of it, as a game,
/// nothing of the party goes on.
fn is_seen(window: &Window) -> bool {
    thread_local! {
        static COVERED: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
    }
    if is_minimized(window) {
        return false;
    }
    if in_front(window) {
        COVERED.set(None);
        return true;
    }
    if let Some((then, covered)) = COVERED.get()
        && then.elapsed() < LOOK - Duration::from_millis(50)
    {
        return !covered;
    }
    let covered = crate::tray_menu::hwnd(window).is_some_and(afla_system::desktop::is_covered);
    COVERED.set(Some((Instant::now(), covered)));
    !covered
}

/// Somebody uses the PC, whatever the program.
fn is_used() -> bool {
    afla_system::desktop::idle_for() < REST_AFTER
}

/// Over the free sky the pointer leaves sparks, and a click sends up a
/// firework: the longer it is held, the bigger. `taken`: what is not the sky.
fn play(area: Bounds<Pixels>, taken: Vec<Bounds<Pixels>>, window: &mut Window) {
    thread_local! {
        static HELD: Cell<Option<Instant>> = const { Cell::new(None) };
        static SPARKED: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    const APART: Duration = Duration::from_millis(45);
    let free = Rc::new(move |at: Point<Pixels>, cx: &App| {
        let asks = cx
            .try_global::<crate::widgets::TooltipGate>()
            .is_some_and(|gate| gate.modal_open);
        let on_page = area.contains(&at) && !taken.iter().any(|part| part.contains(&at));
        let stage = cx.try_global::<Party>().map(|party| party.0.clone());
        stage.filter(|stage| {
            let stage = stage.borrow();
            on_page && !asks && stage.moving && stage.gala.is_none() && !live::is_taken(at)
        })
    });
    let spot = |at: Point<Pixels>| [f32::from(at.x), f32::from(at.y)];
    let sky = free.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase.bubble()
            && SPARKED.get().is_none_or(|then| then.elapsed() > APART)
            && let Some(stage) = sky(event.position, cx)
        {
            SPARKED.set(Some(Instant::now()));
            let show = &mut stage.borrow_mut().show;
            show.spit(Layer::Over, spot(event.position), 1, 0.4);
        }
    });
    let sky = free.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
        if phase.bubble() && event.button == MouseButton::Left {
            HELD.set(sky(event.position, cx).map(|_| Instant::now()));
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.bubble()
            && event.button == MouseButton::Left
            && let Some(held) = HELD.take()
            && let Some(stage) = free(event.position, cx)
        {
            let power = 0.75 + held.elapsed().as_secs_f32().min(1.2) * 0.7;
            let to = spot(event.position);
            stage.borrow_mut().go_up(to, Opens::of(power), 0.);
        }
    });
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
                self.alarm = None;
                self.full_screen(false, window, cx);
            }
            return self.app.clone().into_any_element();
        }
        let eve = options::eve_now();
        if !cx.has_global::<Party>() {
            cx.set_global(Party(Rc::new(RefCell::new(Stage::new(eve.year)))));
            self.alarm = Some(alarm(window, cx));
            touch();
        }
        let stage = cx.global::<Party>().0.clone();
        let p = *cx.global::<Palette>();
        let m = Motion::of(cx);
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let app = self.app.read(cx);
        let home = app.page == Page::Dashboard;
        let wish = Wish {
            year: eve.year,
            words: crate::i18n::party::WISH[s.language as usize],
            name: crate::profile::profile(cx)
                .display_name()
                .map(str::to_string),
        };
        self.open_last_minute(&stage, window, cx);
        let app = self.app.read(cx);
        let (gala, wide, notice) = match &stage.borrow().gala {
            Some(gala) => (true, gala.wide, gala.notice_moves()),
            None => (false, false, false),
        };
        let bars = s.text_factor()
            * match gala {
                true if wide || app.storage.full => 0.,
                true => crate::app::TITLE_BAR_HEIGHT,
                false => app.below_bars(s),
            };
        let quiet: Vec<Bounds<Pixels>> = if gala {
            Vec::new()
        } else if home {
            app.quiet_home()
        } else {
            let width = COLUMN.get().map(|width| (width + 24.) * s.text_factor());
            vec![column_of(AREA.get(), width)]
        };
        let area = AREA.get();
        let taken = if home {
            app.taken_home()
        } else {
            quiet.clone()
        };
        let side = if home {
            (f32::from(area.size.width) - 580. * s.text_factor()) / 2.
        } else {
            quiet
                .first()
                .map_or(0., |column| f32::from(column.origin.x - area.origin.x))
        };
        let (tweaks, lit) = app
            .tweak_states()
            .into_iter()
            .map(|(id, state)| (id.key(), state == Ok(true)))
            .unzip();
        let page = SharedString::from(app.page.id());
        self.full_screen(wide, window, cx);
        let seen = is_seen(window);
        let mut second_changed = false;
        {
            let mut stage = stage.borrow_mut();
            if stage.city.size != [w, h] {
                stage.city = City::new(w, h);
                stage.resized();
            }
            if stage.year != eve.year {
                stage.year = eve.year;
                stage.drones = Drones::new(eve.year);
            }
            stage.moving = m.full() && seen;
            stage.lit = lit;
            stage.tweaks = tweaks;
            let stage = &mut *stage;
            stage.switched.hold(&mut stage.lit);
            if stage.switched.on_page(page) {
                stage.goes.since = 0.;
                if stage.moving && !gala {
                    let count = if home { 5 } else { 2 };
                    for index in 0..count {
                        stage.launch(home, side, 0.3 + index as f32 * 0.26);
                    }
                }
            }
            stage.window = Some(window.window_handle().window_id());
            stage.show.no_flashes = !s.party_flashes;
            stage.live = seen && (gala || is_used());
            if !seen {
                // Nothing goes on, not even to its end.
                if !gala {
                    stage.show.clear();
                    (stage.pace, stage.reveal) = (0., 99.);
                }
                stage.last = None;
            } else {
                if !m.full() {
                    stage.settle_live();
                }
                let before = stage.last;
                if stage.step(m, stage.live, home, side, &wish) {
                    self.ask(window, cx);
                }
                if m.full() && !gala && stage.live {
                    let gone = before.map_or(0., |last| last.elapsed().as_secs_f32().min(0.05));
                    let asks = cx
                        .try_global::<crate::widgets::TooltipGate>()
                        .is_some_and(|gate| gate.modal_open);
                    stage.step_live(gone * m.speed, window.mouse_position(), asks);
                    stage.step_typed(gone * m.speed);
                }
            }
            if stage.live && m.full() {
                let second = afla_core::party::Left::of(stage.to_midnight()).all;
                second_changed = second != std::mem::replace(&mut self.second, second);
            }
        }
        // While the user does something, and now and then, all of it is drawn.
        let whole = !only_sky
            || notice
            || second_changed
            || untouched_for() < HANDS_ON
            || self.app_drawn.elapsed() > APP_FRAME;
        if whole {
            self.app_drawn = Instant::now();
            self.turned = !self.turned;
        }
        // GPUI keeps the picture of a view until the text style around it changes:
        // one that nobody sees, since the app sets its own. Drawn without the
        // picture, the page would be drawn once more in the frame after.
        let style = p.text.opacity(if self.turned { 1. } else { 0.99 });
        let picture = StyleRefinement::default().size_full();
        let app = div()
            .size_full()
            .text_color(style)
            .child(self.app.clone().cached(picture));
        let over = stage.clone();
        let this = cx.weak_entity();
        div()
            .size_full()
            .relative()
            .bg(p.background)
            .child(
                canvas(
                    move |_, window, _| keep_controls(whole, window),
                    move |_, controls, window, _| {
                        for (area, hitbox) in controls {
                            window.insert_window_control_hitbox(area, hitbox);
                        }
                        listen(this, window);
                        play(area, taken, window);
                        let start = Instant::now();
                        let stage = stage.borrow();
                        let brush = &mut Brush { window, p };
                        stage.paint_sky(brush, home, area, side, bars);
                        brush.layer(|brush| {
                            for part in quiet {
                                veil(brush, part, home);
                            }
                        });
                        count_sky(start, stage.show.sparks.len());
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(app)
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, cx| {
                        let stage = over.borrow();
                        let brush = &mut Brush { window, p };
                        if stage.gala.is_none() {
                            stage.paint_live(brush);
                            brush.layer(|brush| brush.marks(&stage.marks));
                        }
                        brush.layer(|brush| {
                            brush.lights(&stage.show.glows, &stage.show.heads, Layer::Over)
                        });
                        brush.layer(|brush| brush.sparks(&stage.show.sparks, Layer::Over));
                        if let Some(gala) = &stage.gala {
                            gala.paint(brush);
                        }
                        if stage.live && !in_front(window) {
                            time_frame(over.clone(), cx);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .into_any_element()
    }
}

/// Development builds only (AFLA_DEV_FPS=1): prints how many times a second
/// the sky was drawn, how long each took and its sparks.
fn count_sky(start: Instant, sparks: usize) {
    if dev_env("AFLA_DEV_FPS").is_none() {
        return;
    }
    thread_local! {
        static COUNT: Cell<(Option<Instant>, u32, Duration)> =
            const { Cell::new((None, 0, Duration::ZERO)) };
    }
    let (since, frames, spent) = COUNT.get();
    let (since, frames, spent) = (since.unwrap_or(start), frames + 1, spent + start.elapsed());
    if since.elapsed() < Duration::from_secs(1) {
        return COUNT.set((Some(since), frames, spent));
    }
    let each = spent.as_secs_f32() * 1000. / frames as f32;
    eprintln!("sky/s: {frames}, {each:.2} ms each, {sparks} sparks");
    COUNT.set((None, 0, Duration::ZERO));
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
    fn paint_sky(&self, brush: &mut Brush, home: bool, area: Bounds<Pixels>, side: f32, bars: f32) {
        // The fireworks that stand still would be behind the numbers.
        let pace = if self.gala.is_some() { 1. } else { self.pace };
        self.city.sky(brush, self.clock, pace);
        if side >= SIDE && self.gala.is_none() {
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
        brush.layer(|brush| brush.lights(&self.show.glows, &self.show.heads, Layer::Sky));
        brush.layer(|brush| brush.sparks(&self.show.sparks, Layer::Sky));
        // Midnight is zero on the clock of the tower.
        let minutes = (-self.to_midnight()).rem_euclid(86_400_000) as f32 / 60_000.;
        let now = Now {
            clock: self.clock,
            lit: &self.lit,
            reveal: self.reveal,
            dark: self.gala.as_ref().map_or(0., Gala::dark),
            all: self.gala.as_ref().is_some_and(Gala::midnight),
            time: ((minutes / 60.).floor(), minutes % 60.),
        };
        self.city.paint(brush, &now, &self.show.glows);
        brush.layer(|brush| {
            city::string_of_lights(
                brush,
                bars,
                self.city.size[0],
                self.clock,
                self.pace,
                self.reveal,
                live::here().filter(|_| self.gala.is_none()),
            )
        });
    }
}

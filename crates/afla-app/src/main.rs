// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod backup_page;
mod cleanup_page;
mod coming_soon;
mod downloads;
mod hardware_page;
mod home;
mod i18n;
mod installer;
mod leftovers;
mod legal;
mod links;
mod logs;
mod monitor;
mod motion;
mod notifications;
mod optimize_page;
mod pages;
mod processes;
mod profile;
mod programs_bar;
mod programs_page;
mod resident_link;
mod resident_probe;
mod sched_fields;
mod schedule;
mod search;
mod selftest;
mod settings_page;
mod settings_store;
mod smooth_scroll;
mod startup_page;
mod switch;
mod theme;
mod updates;
mod whats_new;
mod widgets;
mod zoom_bar;

use std::borrow::Cow;
use std::time::Duration;

use afla_system::protected;

use afla_core::window_state::{MIN_HEIGHT, MIN_WIDTH, WindowState};
use gpui_kit::component::TitleBar;
use gpui_kit::*;

/// Brand fonts, embedded so the app looks the same on every PC (SIL Open Font License).
fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../../assets/fonts/Archivo-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/Archivo-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/Archivo-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/Archivo-Bold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/Archivo-ExtraBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/JetBrainsMono-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/JetBrainsMono-Bold.ttf").as_slice()),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("Could not load the brand fonts: {error}");
    }
}

/// Development builds only: AFLA_DEV_DISPLAY=2 opens the window on the second screen.
fn dev_display(cx: &App) -> Option<DisplayId> {
    let number: usize = app::dev_env("AFLA_DEV_DISPLAY")?.parse().ok()?;
    cx.displays()
        .get(number.checked_sub(1)?)
        .map(|display| display.id())
}

/// A screen area as (x, y, width, height).
fn area(bounds: Bounds<Pixels>) -> (f32, f32, f32, f32) {
    (
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
    )
}

fn window_bounds(state: WindowState) -> WindowBounds {
    let bounds = Bounds::new(
        point(px(state.x), px(state.y)),
        size(px(state.width), px(state.height)),
    );
    if state.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

/// After a screen changes (a new resolution from the app or from Windows'
/// settings, a screen unplugged), moves and if needed shrinks the window so no
/// part of it is left off its screen (the author's request of 11/12/2026).
fn keep_windows_on_screen(cx: &mut App) {
    // Windows may resize the window a moment after the change: once more then.
    const FIT_AGAIN: Duration = Duration::from_millis(700);
    cx.observe_displays(|event, cx| {
        if matches!(event, DisplayEvent::Added(_)) {
            return;
        }
        // Never while the App is borrowed (here, or inside cx.update): the
        // resize the fit sends to the windows could not reach GPUI, and the
        // window would keep drawing at its old size. A task's own body runs
        // from the message loop, with the App free.
        cx.spawn(async move |cx| {
            afla_system::display::fit_own_windows();
            cx.background_executor().timer(FIT_AGAIN).await;
            afla_system::display::fit_own_windows();
        })
        .detach();
    })
    .detach();
}

/// Where the window opens: where the user left it last time, if that place is
/// still on a connected screen (made to fit inside it); on the first launch,
/// maximized, over a centered window that fits the screen when made smaller.
fn initial_bounds(cx: &App) -> WindowBounds {
    let displays = cx.displays();
    let screens: Vec<(f32, f32, f32, f32)> = displays
        .iter()
        .map(|display| area(display.bounds()))
        .collect();
    let saved = settings_store::load_window_state()
        .filter(|_| app::remembers_window())
        .filter(|state| screens.is_empty() || state.is_reachable(&screens));
    match saved {
        Some(state) => {
            // The screen it is on, without the taskbar: nothing may hang off it.
            let usable = displays
                .iter()
                .find(|display| state.is_reachable(&[area(display.bounds())]))
                .map(|display| area(display.visible_bounds()));
            window_bounds(usable.map_or(state, |screen| state.fit_into(screen)))
        }
        None => match dev_display(cx) {
            // AFLA_DEV_WINDOW_SIZE=1040x680 sets the size, e.g. to test the smallest window.
            Some(display) => {
                let (width, height) = app::dev_env("AFLA_DEV_WINDOW_SIZE")
                    .and_then(|text| {
                        let (w, h) = text.split_once('x')?;
                        Some((w.parse().ok()?, h.parse().ok()?))
                    })
                    .unwrap_or((1280., 760.));
                WindowBounds::centered(Some(display), size(px(width), px(height)), cx)
            }
            None => match cx.primary_display() {
                Some(display) => {
                    window_bounds(WindowState::first_launch(area(display.visible_bounds())))
                }
                None => WindowBounds::centered(None, size(px(1320.), px(860.)), cx),
            },
        },
    }
}

/// The screen a window with these bounds belongs to: the one under the middle of
/// its title bar. GPUI only accepts a position on the screen it is told to use
/// (the main one by default), so a window saved on another screen needs this.
fn display_for(bounds: &WindowBounds, cx: &App) -> Option<DisplayId> {
    let area = bounds.get_bounds();
    let anchor = point(
        area.origin.x + area.size.width / 2.,
        area.origin.y + px(10.),
    );
    cx.displays()
        .into_iter()
        .find(|display| display.bounds().contains(&anchor))
        .map(|display| display.id())
}

fn main() {
    protected::harden_dll_search();
    // No window: checks every registry tweak and exits (see selftest.rs).
    if std::env::args().any(|arg| arg == "--selftest-tweaks") {
        std::process::exit(selftest::run());
    }
    // No window: writes a test emergency kit (see selftest.rs).
    let all_args: Vec<String> = std::env::args().collect();
    if let Some(at) = all_args.iter().position(|arg| arg == "--selftest-kit") {
        let dir = all_args.get(at + 1).map_or("", String::as_str);
        std::process::exit(selftest::write_test_kit(dir));
    }
    // PROTOTYPE (0.2 block 3): the resident, without GPUI, and the probe that measures it.
    if let Some(at) = all_args.iter().position(|arg| arg == "--resident") {
        let value = |name: &str| {
            all_args
                .iter()
                .skip(at)
                .position(|arg| arg == name)
                .and_then(|offset| all_args.get(at + offset + 1))
                .map_or("", String::as_str)
        };
        let parent = value("--parent-pid").parse().unwrap_or(0);
        std::process::exit(afla_system::resident::serve(
            value("--user-sid"),
            value("--pipe"),
            parent,
            value("--replace").parse().ok(),
        ));
    }
    // The protected copy (afla_system::protected): the resident its task
    // starts, for the user it runs as, and the elevated setup and removal.
    if all_args.iter().any(|arg| arg == protected::TASK_ARG) {
        protected::detach_console();
        let own = afla_system::resident::current_sid().unwrap_or_default();
        std::process::exit(afla_system::resident::serve(
            &own,
            protected::TASK_TOKEN,
            0,
            None,
        ));
    }
    if let Some(at) = all_args
        .iter()
        .position(|arg| arg == protected::INSTALL_ARG)
    {
        let sid = all_args.get(at + 1).map_or("", String::as_str);
        std::process::exit(protected::install(sid));
    }
    if all_args.iter().any(|arg| arg == protected::REMOVE_ARG) {
        std::process::exit(protected::remove());
    }
    if all_args
        .iter()
        .any(|arg| arg == afla_system::resident::REPORT_ARG)
    {
        std::process::exit(afla_system::resident::write_report());
    }
    // Development builds only: with the protected copy on, a probe would get
    // the elevated resident from the task without Windows' request and change
    // a tweak without a click.
    if cfg!(debug_assertions) {
        if all_args.iter().any(|arg| arg == resident_probe::TWEAK_ARG) {
            std::process::exit(resident_probe::tweak(&all_args));
        }
        if all_args.iter().any(|arg| arg == resident_probe::SWITCH_ARG) {
            std::process::exit(resident_probe::switch(&all_args));
        }
        if all_args.iter().any(|arg| arg == resident_probe::ARG) {
            std::process::exit(resident_probe::run(&all_args));
        }
    }
    // No window: the cleanup that runs once the app has closed (cleanup_page.rs).
    if let Some(at) = all_args
        .iter()
        .position(|arg| arg == cleanup_page::CLEANUP_ARG)
    {
        std::process::exit(cleanup_page::run_after_exit(&all_args[at + 1..]));
    }
    // A copy Windows starts (a scheduled task, or at sign-in with "Start with
    // Windows"; afla_system::schedule) goes away if the app is already open:
    // that one does the work. Every copy claims its place, so a later one can tell.
    let args: Vec<String> = std::env::args().collect();
    let given = |name: &str| args.iter().any(|arg| arg == name);
    let scheduled = given(afla_system::schedule::SCHEDULED_ARG);
    let startup = given(afla_system::schedule::STARTUP_ARG);
    let minimized = scheduled || given(afla_system::schedule::BACKGROUND_ARG);
    let only_copy = afla_system::schedule::only_copy();
    if (scheduled || startup) && !only_copy {
        return;
    }
    // Started from outside its install folder, or with --uninstall: the
    // installer's own window, and none of the app's work (installer.rs).
    let installer = installer::mode(&args, scheduled || startup);
    // The full Lucide icon set used by the sidebar and pages, plus the brand icons.
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            load_fonts(cx);
            logs::init(cx);
            settings_store::init(cx);
            // A crash leaves its line in the log (Logs page, Pro mode).
            logs::record_crashes(i18n::tr(cx).log_crash);
            if let Some(mode) = installer {
                // A restored backup reports each optimization it switches.
                notifications::init(cx);
                installer::open(mode, dev_display(cx), cx);
                return;
            }
            installer::tidy_after_update();
            // The resident starts first, so its start overlaps the window's.
            // Screenshot runs of a page go without it (Pro would ask Windows).
            if app::dev_start_page().is_none() {
                resident_link::init(cx);
            }
            // Development builds only: AFLA_DEV_CRASH=1 crashes at once, to check that.
            if app::dev_env("AFLA_DEV_CRASH").is_some() {
                panic!("test crash (AFLA_DEV_CRASH)");
            }
            profile::init(cx);
            notifications::init(cx);
            // With automatic updates (the default) asks GitHub once, if the address is set.
            updates::check(cx);
            downloads::init(cx);
            schedule::init(cx, scheduled || startup, minimized);
            keep_windows_on_screen(cx);

            // Development builds only: AFLA_DEV_LIST_DISPLAYS=1 prints the screens as
            // GPUI sees them and the bounds the window would get, then quits.
            if app::dev_env("AFLA_DEV_LIST_DISPLAYS").is_some() {
                let primary = cx.primary_display().map(|display| display.id());
                for (index, display) in cx.displays().iter().enumerate() {
                    eprintln!(
                        "display {} id={:?} primary={} bounds={:?}",
                        index + 1,
                        display.id(),
                        Some(display.id()) == primary,
                        display.bounds()
                    );
                }
                eprintln!("window bounds: {:?}", initial_bounds(cx));
                cx.quit();
                return;
            }

            let bounds = initial_bounds(cx);
            let mut titlebar = TitleBar::title_bar_options();
            titlebar.title = Some("AFLA TWEAKS".into());

            let options = WindowOptions {
                window_bounds: Some(bounds),
                display_id: display_for(&bounds, cx),
                titlebar: Some(titlebar),
                window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| app::AflaApp::new(window, cx))
            })
            .expect("failed to open the main window");

            // Closing the main window quits the app.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            // Screenshot runs (development only) must not steal focus from other apps.
            // A scheduled or background start opens minimized and doesn't take the focus.
            if app::dev_start_page().is_none() && !minimized {
                cx.activate(true);
            }
        });
}

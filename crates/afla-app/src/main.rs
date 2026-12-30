// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod advice;
mod ahead;
mod app;
mod app_icons;
mod app_measure;
mod assets;
mod backup_page;
mod cleanup_page;
mod cleanup_plan;
mod color_picker;
mod core_temps;
mod desktop_link;
mod details;
mod diagnostics_page;
mod disk_test_page;
mod disk_wear;
mod downloads;
mod downloads_page;
mod driver_window;
mod drivers_page;
mod first_frame;
mod full_backup;
mod hardware_page;
mod home;
mod i18n;
mod input_page;
mod installer;
mod leftovers;
mod legal;
mod links;
mod linux_page;
mod logs;
mod monitor;
mod monitor_page;
mod motion;
mod mouse_card;
mod net_usage;
mod network_page;
mod notifications;
mod optimize_page;
mod page_options;
mod pages;
mod party;
mod personalize_page;
mod power_page;
mod processes;
mod profile;
mod programs_bar;
mod programs_page;
mod ram_chip;
mod reinstall;
mod repairs_page;
mod resident_link;
mod resident_probe;
mod roadmap_page;
mod sched_fields;
mod schedule;
mod search;
mod selftest;
mod services_page;
mod settings_page;
mod settings_sections;
mod settings_store;
mod smooth_scroll;

mod startup_page;
mod storage_page;
mod switch;
mod system_backup;
mod tasks_page;
mod thanks;
mod theme;
mod transfer;
mod tray_menu;
mod tray_requests;
mod uninstall_open;
mod updates;
mod whats_new;
mod widgets;
mod zoom_bar;

use std::borrow::Cow;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use afla_system::protected;
use afla_system::resident::{self, ServeConfig, serde_json};

use afla_core::settings::{Language, Settings, UiMode};
use afla_core::tray::{
    LauncherPlan, OPENED_ARG, Push, Role, SIGNED_IN_ARG, TooltipPair, TrayTexts, launcher_plan,
    now_us,
};
use afla_core::window_state::{MIN_HEIGHT, MIN_WIDTH, WindowState};
use gpui_kit::component::TitleBar;
use gpui_kit::*;

use crate::pages::Page;
use crate::tray_requests::Ask;

/// Brand fonts, embedded so the app looks the same on every PC (SIL Open Font License).
const FONTS: [&[u8]; 9] = [
    include_bytes!("../../../assets/fonts/Archivo-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Archivo-Medium.ttf"),
    include_bytes!("../../../assets/fonts/Archivo-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/Archivo-Bold.ttf"),
    include_bytes!("../../../assets/fonts/Archivo-ExtraBold.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Medium.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Bold.ttf"),
    include_bytes!("../../../assets/fonts/OpenDyslexic-Regular.otf"),
    include_bytes!("../../../assets/fonts/OpenDyslexic-Bold.otf"),
];

fn load_fonts(cx: &mut App) {
    let fonts = FONTS.map(Cow::Borrowed).to_vec();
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

/// SPIKE (tray plan S0): the menu's rows only say which one was picked.
fn spike_actions() -> tray_menu::MenuActions {
    let picked = |name: &'static str| -> Rc<dyn Fn(&mut App)> {
        Rc::new(move |_: &mut App| eprintln!("tray-menu picked {name}"))
    };
    tray_menu::MenuActions {
        open: picked("open"),
        settings: picked("settings"),
        exit: picked("exit"),
    }
}

/// SPIKE (tray plan S0): opens the menu in this window's process 10 times,
/// 2 seconds apart, each timed from the moment it is asked for.
fn warm_menu_spike(cx: &mut App) {
    const OPENS: usize = 10;
    const APART: Duration = Duration::from_secs(2);
    cx.spawn(async move |cx| {
        for _ in 0..OPENS {
            cx.background_executor().timer(APART).await;
            cx.update(|cx| tray_menu::open(cx, (0, 0), Some(now_us()), spike_actions()));
        }
    })
    .detach();
}

/// How long a process without a window waits for the resident's answer to
/// a control request; the resident answers those at once.
const CONTROL_WITHIN: Duration = Duration::from_secs(3);
/// How long "Esci" in the menu's own process waits for the resident.
const EXIT_WITHIN: Duration = Duration::from_secs(1);
/// How long the launcher at sign-in waits for the protected task's resident.
const TASK_ANSWER_WITHIN: Duration = Duration::from_secs(10);
/// Windows' "any process" for the right to come to the front (ASFW_ANY).
const ANY_PROCESS: u32 = u32::MAX;
/// The largest settings file the launcher reads.
const SETTINGS_MAX: u64 = 1024 * 1024;

/// Development builds only: the AFLA_DEV_* variables of the process that
/// started this one through Explorer or Windows' request (`--dev-env`),
/// which would not pass them on.
fn apply_dev_env(args: &[String]) {
    if !cfg!(debug_assertions) {
        return;
    }
    let Some(at) = args
        .iter()
        .position(|arg| arg == afla_core::tray::DEV_ENV_ARG)
    else {
        return;
    };
    let value = args.get(at + 1).map_or("", String::as_str);
    for (name, text) in afla_core::tray::parse_dev_env(value) {
        // SAFETY: called first thing in main, before any other thread exists.
        unsafe { std::env::set_var(name, text) };
    }
}

/// The icon's tooltips in both languages, for the resident.
fn tray_texts() -> TrayTexts {
    let pair = |language| {
        let tr = i18n::for_language(language);
        TooltipPair {
            base: tr.tray_tooltip_base.to_string(),
            pro: tr.tray_tooltip_pro.to_string(),
        }
    };
    TrayTexts {
        it: pair(Language::It),
        en: pair(Language::En),
    }
}

/// The mouse's profiles and its battery, the screens' sizes for each game, and
/// the keys and buttons that do something else. Development builds never touch the devices by themselves.
fn watch_devices() {
    let Some(folder) = settings_store::data_dir() else {
        return;
    };
    if !cfg!(debug_assertions) || app::dev_env("AFLA_DEV_REMAP_SENT").is_some() {
        afla_system::remap::start(folder.clone());
    }
    if !cfg!(debug_assertions) {
        afla_system::screen_watch::start(folder.clone());
        afla_system::mouse_watch::start(folder, tell_mouse_profile);
    }
}

/// The mouse took the profile of the game that opened.
fn tell_mouse_profile(profile: &afla_core::mouse_profiles::Profile) {
    let Some(folder) = settings_store::data_dir() else {
        return;
    };
    let settings = read_settings_capped(&folder.join("settings.json"));
    if settings.notify.windows && settings.notify.mouse_profiles {
        let [title, text] = input_page::profile_notice(profile, settings.language as usize);
        let icon = folder.join("notification-icon.png");
        schedule::show_notice(Some(&icon), &title, &text, settings.notify.sound);
    }
}

/// Warns when the processor or the graphics card stays too hot, with the
/// window closed too: the one place that shows it in Windows. The window only
/// adds it to its bell.
fn watch_heat() {
    use afla_core::advice::{HOT_CARD, HOT_PROCESSOR, Heat};
    use afla_core::settings::UiMode;
    let Some(folder) = settings_store::data_dir() else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("heat watch".into())
        .spawn(move || {
            let (mut card, mut processor) = (Heat::default(), Heat::default());
            let mut minute = 0;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                minute += 1;
                let settings = read_settings_capped(&folder.join("settings.json"));
                if !(settings.notify.windows && settings.notify.heat) {
                    continue;
                }
                settings_store::use_formats(&settings);
                let degrees = afla_system::advice::card_degrees();
                let card = card.warns(minute, degrees, HOT_CARD);
                let cores = settings.core_temps
                    && settings.mode == UiMode::Pro
                    && afla_system::processes::is_elevated();
                let degrees = cores.then(|| afla_system::core_temps::read().ok()?.hottest());
                let processor = processor.warns(minute, degrees.flatten(), HOT_PROCESSOR);
                for (card, degrees) in [(true, card), (false, processor)] {
                    let Some(degrees) = degrees else { continue };
                    let kind = afla_core::notifications::NotificationKind::TooHot { card, degrees };
                    let tr = i18n::for_language(settings.language);
                    let (_, title, text) = notifications::describe(&kind, tr, false);
                    let icon = folder.join("notification-icon.png");
                    schedule::show_notice(Some(&icon), title, &text, settings.notify.sound);
                }
            }
        });
}

/// This process becomes the resident with the icon.
fn serve(
    user_sid: Option<String>,
    replace: Option<u32>,
    language: Language,
    single_click: bool,
    battery: afla_core::battery_icon::Look,
    lights: afla_core::key_show::Show,
    open_window: bool,
) -> i32 {
    // `settings_changed` keeps it right when the user picks another language.
    afla_core::format::set_english(language == Language::En);
    watch_devices();
    watch_heat();
    resident::serve_tray(ServeConfig {
        user_sid,
        replace,
        texts: tray_texts(),
        language,
        single_click,
        battery,
        lights,
        folder: settings_store::data_dir(),
        battery_words: i18n::input::battery_words,
        notify: |title, text| {
            let icon = settings_store::data_dir().map(|dir| dir.join("notification-icon.png"));
            schedule::show_notice(icon.as_deref(), title, text, true);
        },
        open_window,
        // Development builds only: AFLA_DEV_FORCE_SHELL_LAUNCH=1 starts the
        // windows through Explorer even without the administrator.
        force_shell_launch: app::dev_env("AFLA_DEV_FORCE_SHELL_LAUNCH").is_some(),
    })
}

/// The saved settings, read without GPUI by the launcher: the defaults when
/// the file is missing, unreadable or larger than SETTINGS_MAX.
pub(crate) fn read_settings_capped(path: &Path) -> Settings {
    use std::io::Read as _;
    let mut text = String::new();
    let read = std::fs::File::open(path)
        .and_then(|file| file.take(SETTINGS_MAX + 1).read_to_string(&mut text));
    match read {
        Ok(length) if length as u64 <= SETTINGS_MAX => Settings::from_json(&text),
        _ => Settings::default(),
    }
}

/// Asks the resident to bring the window forward on `page`, or to start one.
fn send_open_window(sid: &str, page: Option<Page>) -> bool {
    let fields = serde_json::json!({ "page": tray_requests::open_page(page) });
    sent(resident::control(
        sid,
        "open_window",
        fields,
        CONTROL_WITHIN,
    ))
}

fn sent(answer: Result<serde_json::Value, resident::OpenError>) -> bool {
    answer.is_ok_and(|answer| answer["ok"].as_bool() == Some(true))
}

/// The Run value at sign-in (`--resident`, or `--startup` of older
/// versions): it becomes the resident, or in Pro starts the protected
/// task's and exits; then the window, unless it starts in the background.
fn run_launcher() -> i32 {
    let Ok(sid) = resident::current_sid() else {
        return 1;
    };
    settings_store::restore_colors();
    let settings = settings_store::data_dir()
        .map(|dir| read_settings_capped(&dir.join("settings.json")))
        .unwrap_or_default();
    // Started twice, or the app already runs: its resident stays.
    if let Ok(Some((_, hello))) = resident::find(&sid) {
        if !settings.start_in_background && hello.window_pid == 0 {
            send_open_window(&sid, None);
        }
        return 0;
    }
    // For Programs › Startup. In the resident it goes on by itself.
    let measuring = std::thread::spawn(settings_store::measure_boot);
    let plan = launcher_plan(settings.mode, task_ready(), settings.start_in_background);
    let open_window = matches!(
        plan,
        LauncherPlan::ServeThenOpenWindow | LauncherPlan::RunTaskThenOpenWindow
    );
    if matches!(
        plan,
        LauncherPlan::RunTask | LauncherPlan::RunTaskThenOpenWindow
    ) {
        match protected::run_task() {
            Ok(()) => {
                wait_for_task(&sid, &settings);
                if open_window {
                    open_at_sign_in(&sid);
                }
                let _ = measuring.join();
                return 0;
            }
            // Pro starts without the administrator: the window asks Windows.
            Err(error) => eprintln!("Launcher: the protected task did not start: {error}"),
        }
    }
    serve(
        None,
        None,
        settings.language,
        settings.tray_single_click,
        settings.battery_icon,
        settings.key_show(),
        open_window,
    )
}

/// Whether the protected task can start the resident. Release builds only: a
/// development build never runs as the task.
fn task_ready() -> bool {
    !cfg!(debug_assertions)
        && protected::possible(false)
        && protected::task_exists()
        && protected::copy_matches()
}

/// The protected task's resident is starting: once it answers it gets the
/// settings the icon follows. False when it does not answer in time.
fn wait_for_task(sid: &str, settings: &Settings) -> bool {
    let build = resident::build_id();
    let since = Instant::now();
    while since.elapsed() < TASK_ANSWER_WITHIN {
        if let Ok(Some((_, hello))) = resident::find(sid)
            && hello.admin
            && hello.build == build
        {
            let fields = resident_link::IconSettings::of(settings).fields();
            if let Err(error) = resident::control(sid, "settings_changed", fields, CONTROL_WITHIN) {
                eprintln!("Launcher: the resident did not take the settings: {error:?}");
            }
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// The window at sign-in, started by the resident so that Task Manager
/// shows them together; by the launcher itself if the resident can't.
fn open_at_sign_in(sid: &str) {
    let fields = serde_json::json!({ "signed_in": true });
    let asked = resident::control(sid, "open_window", fields, CONTROL_WITHIN);
    if !sent(asked)
        && let Err(error) = resident::launch_window(SIGNED_IN_ARG)
    {
        eprintln!("Launcher: the window did not start: {error}");
    }
}

/// `--resident-exit` (the installer): the resident, its icon and its
/// windows end. 0 once none is left.
fn exit_resident() -> i32 {
    let gone = resident::current_sid()
        .is_ok_and(|sid| resident::exit_running(&sid, Duration::from_secs(10)));
    if gone { 0 } else { 1 }
}

/// Development builds only: a click on the icon, sent to the resident.
fn dev_tray_click(input: afla_core::tray::TrayInput) -> i32 {
    use afla_core::tray::TrayInput;
    let fields = match input {
        TrayInput::Menu { x, y } => serde_json::json!({ "input": "menu", "x": x, "y": y }),
        _ => serde_json::json!({ "input": "open" }),
    };
    let answer = resident::current_sid()
        .map_err(resident::OpenError::Failed)
        .and_then(|sid| resident::control(&sid, "dev_tray_click", fields, CONTROL_WITHIN));
    println!("{answer:?}");
    if answer.is_ok_and(|answer| answer["ok"].as_bool() == Some(true)) {
        0
    } else {
        1
    }
}

/// Development builds only: the resident's hello and stats.
fn dev_resident_stats() -> i32 {
    let Ok(sid) = resident::current_sid() else {
        return 1;
    };
    // One line each, for tools\measure.ps1 -Resident.
    match resident::find(&sid) {
        Ok(Some((_, hello))) => {
            // The spare is not in the decoded hello: only this tool needs it.
            let spare = resident::control(&sid, "hello", serde_json::json!({}), CONTROL_WITHIN)
                .ok()
                .and_then(|reply| reply["spare_pid"].as_u64())
                .unwrap_or(0);
            println!(
                "hello pid {} admin {} window_pid {} spare_pid {spare}",
                hello.pid, hello.admin, hello.window_pid
            )
        }
        other => {
            println!(
                "no resident: {:?}",
                other.map(|found| found.map(|(_, hello)| hello))
            );
            return 1;
        }
    }
    match resident::control(&sid, "stats", serde_json::json!({}), CONTROL_WITHIN) {
        Ok(stats) => {
            println!("stats {stats}");
            0
        }
        Err(error) => {
            println!("stats failed: {error:?}");
            1
        }
    }
}

/// What a process with a tray role does; None once the menu's own process
/// has run (it returns from main).
fn run_role(role: Role, entered_us: u64) -> Option<i32> {
    let debug = cfg!(debug_assertions);
    Some(match role {
        Role::Invalid => 2,
        Role::Resident => run_launcher(),
        // Started by a window, by Windows' request or by "Riprova": it
        // serves at once, and never reads the profile of an account that
        // may not be the window's.
        Role::ResidentServe {
            user_sid,
            replace,
            language,
        } => serve(
            user_sid,
            replace,
            language.unwrap_or_default(),
            false,
            Default::default(),
            Default::default(),
            false,
        ),
        // The protected task's: it never reads %APPDATA% (TRD §4.2); the
        // settings it follows come with `settings_changed`.
        Role::ResidentTask => {
            protected::detach_console();
            if resident::continue_beneath_window() {
                return Some(0);
            }
            serve(
                None,
                None,
                Language::default(),
                false,
                Default::default(),
                Default::default(),
                false,
            )
        }
        Role::ResidentExit => exit_resident(),
        Role::Menu { x, y, at_us } => {
            let at_us = at_us.unwrap_or(entered_us);
            run_popup(at_us, entered_us, move |cx| {
                tray_menu::open(cx, (x, y), Some(at_us), cold_menu_actions());
            });
            return None;
        }
        Role::Mouse { x, y, at_us } => {
            let at_us = at_us.unwrap_or(entered_us);
            run_popup(at_us, entered_us, move |cx| {
                tray_menu::open_mouse(cx, (x, y), at_us, cold_mouse_page());
            });
            return None;
        }
        Role::Spare => {
            run_spare();
            return None;
        }
        Role::DevTrayClick { input } if debug => dev_tray_click(input),
        Role::DevResidentStats if debug => dev_resident_stats(),
        Role::DevTrayClick { .. } | Role::DevResidentStats => 2,
    })
}

/// Whether this is the only copy of the app with a window. Asked once: the
/// answer holds while the process lives.
fn only_copy() -> bool {
    static ONLY: OnceLock<bool> = OnceLock::new();
    *ONLY.get_or_init(afla_system::schedule::only_copy)
}

/// The main window of this process, once it has one.
struct MainWindow(WindowId);
impl Global for MainWindow {}

/// How the main window starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct WindowStart {
    /// Started by Windows: a scheduled task or the launcher at sign-in.
    by_windows: bool,
    /// Opens minimized, without taking the focus.
    minimized: bool,
}

fn window_start(args: &[String]) -> WindowStart {
    let given = |name: &str| args.iter().any(|arg| arg == name);
    let scheduled = given(afla_system::schedule::SCHEDULED_ARG);
    WindowStart {
        by_windows: scheduled || given(SIGNED_IN_ARG),
        minimized: scheduled || given(afla_system::schedule::BACKGROUND_ARG),
    }
}

/// What every process with GPUI needs to draw.
fn base_init(cx: &mut App) {
    gpui_kit::init(cx);
    load_fonts(cx);
    settings_store::init(cx);
}

/// A window process ends once its main window has closed (the resident
/// stays), and one that never had one (the menu's) with its last window.
fn quit_with_main_window(cx: &mut App) {
    cx.on_window_closed(|cx, closed| {
        let main = cx.try_global::<MainWindow>().map(|main| main.0);
        if afla_core::tray::should_quit(main == Some(closed), cx.windows().len()) {
            cx.quit();
        }
    })
    .detach();
}

/// The process of the menu (`--menu x y [at_us]`) or of the mouse's window
/// (`--mouse`): only what it needs to draw, until a row asks for more
/// (tools\measure.ps1 -TrayMenu times it).
fn run_popup(at_us: u64, entered_us: u64, open: impl FnOnce(&mut App) + 'static) {
    tray_menu::log_phase("main", at_us, entered_us);
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            tray_menu::log_phase("platform", at_us, now_us());
            base_init(cx);
            quit_with_main_window(cx);
            open(cx);
            if cx.windows().is_empty() {
                cx.quit();
            }
        });
}

/// How long after its start the spare gives its memory back: GPUI's start
/// has settled by then.
const SPARE_TRIM_AFTER: Duration = Duration::from_secs(2);

/// The spare (`--spare`, started by the resident): GPUI and the fonts
/// started, no window, its memory given back, until the resident hands it a
/// click. It then becomes the menu's process or the window's, as a process
/// started for that click would. Exit, or the resident gone, ends it.
fn run_spare() {
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(|cx| {
            base_init(cx);
            quit_with_main_window(cx);
            cx.set_global(tray_menu::SpareProcess);
            let (woken, wake) = futures::channel::oneshot::channel();
            let waiting = std::thread::Builder::new()
                .name("spare".into())
                .spawn(move || {
                    let events = resident::current_sid()
                        .ok()
                        .and_then(|sid| resident::wait_as_spare(&sid).ok());
                    // No resident, or one that has its spare: `wake` ends.
                    let Some(mut events) = events else {
                        return;
                    };
                    let _ = woken.send(events.next());
                    // Connected while this process lives: the resident keeps
                    // the click's wait (no second window for a double click)
                    // until this process ends, and drops it if that is early.
                    while events.next().is_some() {}
                });
            if waiting.is_err() {
                cx.quit();
                return;
            }
            let asleep = Rc::new(Cell::new(true));
            let trim = asleep.clone();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(SPARE_TRIM_AFTER).await;
                if trim.get() {
                    afla_system::tray::trim_memory();
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                let push = wake.await.ok().flatten();
                asleep.set(false);
                cx.update(|cx| wake_spare(cx, push));
            })
            .detach();
        });
}

/// The spare's one push: the menu or the window, with the settings read
/// again (it may have waited for hours); anything else ends it.
fn wake_spare(cx: &mut App, push: Option<Push>) {
    match push {
        Some(Push::ShowMenu { x, y, at_us }) => {
            settings_store::init(cx);
            tray_menu::open(cx, (x, y), Some(at_us), cold_menu_actions());
        }
        Some(Push::ShowMouse { x, y, at_us }) => {
            settings_store::init(cx);
            tray_menu::open_mouse(cx, (x, y), at_us, cold_mouse_page());
        }
        Some(Push::ShowWindow { page }) => {
            settings_store::init(cx);
            open_main_window(cx, tray_requests::page_of(page));
        }
        Some(Push::Exit) | None => {}
    }
    if cx.windows().is_empty() {
        cx.quit();
    }
}

/// What the mouse's window opens from its own process.
fn cold_mouse_page() -> Rc<dyn Fn(&mut App)> {
    Rc::new(|cx: &mut App| open_main_window(cx, Some(Page::Mouse)))
}

/// The rows of the menu in its own process.
fn cold_menu_actions() -> tray_menu::MenuActions {
    tray_menu::MenuActions {
        open: Rc::new(|cx: &mut App| open_main_window(cx, None)),
        settings: Rc::new(|cx: &mut App| open_main_window(cx, Some(Page::Settings))),
        exit: Rc::new(|_: &mut App| {
            // The resident ends the window, if any, and then itself.
            let sent = resident::current_sid().is_ok_and(|sid| {
                resident::control(&sid, "exit", serde_json::json!({}), EXIT_WITHIN).is_ok()
            });
            if !sent {
                eprintln!("tray-menu: the resident did not take the exit");
            }
        }),
    }
}

/// "Apri" and "Impostazioni" in the menu's own process: the main window
/// here, or, when another process has one, that one brought forward.
pub(crate) fn open_main_window(cx: &mut App, page: Option<Page>) {
    if !cx.has_global::<MainWindow>() {
        if !only_copy() {
            let sent = resident::current_sid().is_ok_and(|sid| send_open_window(&sid, page));
            if !sent {
                eprintln!("tray-menu: the open window was not reached");
            }
            return;
        }
        logs::init(cx);
        logs::record_crashes(i18n::tr(cx).log_crash);
        show_main_window(cx, WindowStart::default());
    }
    if page.is_some() {
        tray_requests::ask(cx, Ask::Show { page });
    }
}

/// The main window and the work that comes with it, once per process.
fn show_main_window(cx: &mut App, start: WindowStart) {
    installer::tidy_after_update();
    // The resident starts first, so its start overlaps the window's.
    // Screenshot runs of a page go without it (Pro would ask Windows).
    if app::dev_start_page().is_none() {
        resident_link::init(cx);
        watch_devices();
    }
    // Development builds only: AFLA_DEV_CRASH=1 crashes at once, to check that.
    if app::dev_env("AFLA_DEV_CRASH").is_some() {
        panic!("test crash (AFLA_DEV_CRASH)");
    }
    desktop_link::init(cx);
    profile::init(cx);
    notifications::init(cx);
    // With automatic updates (the default) asks GitHub, if the address is set.
    updates::check(cx);
    downloads::init(cx);
    schedule::init(cx, start.by_windows, start.minimized);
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

    let (window, _) = first_frame::open_window(options, start.minimized, cx, |window, cx| {
        let app = cx.new(|cx| app::AflaApp::new(window, cx));
        cx.new(|cx| party::Shell::new(app, window, cx))
    })
    .expect("failed to open the main window");
    cx.set_global(MainWindow(window.window_id()));
    // Opened by the user: in front of the other programs even when Windows
    // would leave it behind them, because the click was a while ago.
    if start == WindowStart::default() && first_frame::may_take_front() {
        afla_system::tray::bring_forward(std::process::id());
    }

    // SPIKE (tray plan S0), development builds only: AFLA_DEV_MENU_WARM=1
    // times the menu opened by a process that is already running.
    if app::dev_env("AFLA_DEV_MENU_WARM").is_some() {
        warm_menu_spike(cx);
    }
}

/// A start by hand goes through the resident: its open window comes forward,
/// or it starts one, so that Task Manager shows all the app's processes
/// together. In Pro the protected task starts the resident first. False when
/// this process must open the window itself.
fn open_through_resident() -> bool {
    // Screenshot runs open their own window.
    if app::dev_start_page().is_some() || app::dev_env("AFLA_DEV_NO_RESIDENT").is_some() {
        return false;
    }
    let Ok(sid) = resident::current_sid() else {
        return false;
    };
    match resident::find(&sid) {
        // One of another version is replaced by the window that finds it.
        Ok(Some((_, hello))) => {
            if hello.window_pid == 0 && hello.build != resident::build_id() {
                return false;
            }
        }
        Ok(None) => {
            let settings = settings_store::data_dir()
                .map(|dir| read_settings_capped(&dir.join("settings.json")))
                .unwrap_or_default();
            let started = settings.mode == UiMode::Pro
                && task_ready()
                && protected::run_task().is_ok()
                && wait_for_task(&sid, &settings);
            if !started {
                return false;
            }
        }
        Err(_) => return false,
    }
    // Whichever process shows the window may come to the front.
    afla_system::tray::allow_foreground(ANY_PROCESS);
    send_open_window(&sid, None)
}

fn main() {
    protected::harden_dll_search();
    // When the process started, for the menu's timing.
    let entered_us = now_us();
    let all_args: Vec<String> = std::env::args().collect();
    apply_dev_env(&all_args);
    // No window: checks every registry tweak and exits (see selftest.rs).
    if all_args.iter().any(|arg| arg == "--selftest-tweaks") {
        std::process::exit(selftest::run());
    }
    // No window: writes a test emergency kit (see selftest.rs).
    if let Some(at) = all_args.iter().position(|arg| arg == "--selftest-kit") {
        let dir = all_args.get(at + 1).map_or("", String::as_str);
        std::process::exit(selftest::write_test_kit(dir));
    }
    // No window: asks the graphics drivers (afla_system::graphics).
    if let Some(at) = all_args
        .iter()
        .position(|arg| arg == afla_system::graphics::ARG)
    {
        if all_args.get(at + 1).is_some_and(|what| what == "restore") {
            settings_store::restore_lights();
        }
        let saved = settings_store::colors().saved;
        std::process::exit(afla_system::graphics::run(&all_args[at + 1..], &saved));
    }
    // The icon by the clock: the launcher at sign-in, the resident, the
    // menu's own process (afla_core::tray::Role).
    if let Some(role) = afla_core::tray::role(&all_args) {
        if let Some(code) = run_role(role, entered_us) {
            std::process::exit(code);
        }
        return;
    }
    // No window: "Create a desktop shortcut", chosen in Start (desktop_link.rs).
    if all_args.iter().any(|arg| arg == desktop_link::ARG) {
        std::process::exit(desktop_link::run());
    }
    // The protected copy's elevated setup and removal (afla_system::protected).
    if let Some(at) = all_args
        .iter()
        .position(|arg| arg == protected::INSTALL_ARG)
    {
        let sid = all_args.get(at + 1).map_or("", String::as_str);
        std::process::exit(protected::install(sid));
    }
    // The installer's "use the emergency kit", elevated.
    if let Some(at) = all_args
        .iter()
        .position(|arg| arg == protected::USE_KIT_ARG)
    {
        let sid = all_args.get(at + 1).map_or("", String::as_str);
        std::process::exit(protected::use_kit(sid));
    }
    if all_args.iter().any(|arg| arg == protected::REMOVE_ARG) {
        let with_kit = all_args.iter().any(|arg| arg == protected::WITH_KIT_ARG);
        let end = all_args.iter().any(|arg| arg == protected::END_ARG);
        std::process::exit(protected::remove(with_kit, end));
    }
    // The window of the step below, which asks what to install.
    if let Some(vendor) = driver_window::vendor(&all_args) {
        gpui_kit::application()
            .with_assets(assets::AppAssets)
            .run(move |cx| {
                base_init(cx);
                logs::init(cx);
                driver_window::open(vendor, dev_display(cx), cx);
            });
        return;
    }
    // After a restart, the clean installation of the graphics driver goes on
    // without the app (afla_system::clean_driver).
    if all_args
        .iter()
        .any(|arg| arg == afla_system::clean_driver::ARG)
    {
        let settings = settings_store::data_dir()
            .map(|dir| read_settings_capped(&dir.join("settings.json")))
            .unwrap_or_default();
        settings_store::use_formats(&settings);
        let texts = &i18n::tools::for_language(settings.language).drivers.clean;
        std::process::exit(afla_system::clean_driver::run(texts));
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
    // No window: the update check while the app is in the background (updates.rs).
    if all_args
        .iter()
        .any(|arg| arg == afla_core::tray::UPDATE_CHECK_ARG)
    {
        std::process::exit(updates::background_check());
    }
    // No window: puts a downloaded version in place of this one (updates.rs).
    if let Some(at) = all_args
        .iter()
        .position(|arg| arg == afla_core::tray::APPLY_UPDATE_ARG)
    {
        let window = all_args.get(at + 1).and_then(|pid| pid.parse().ok());
        std::process::exit(updates::apply(window.unwrap_or(0)));
    }
    // No window: the cleanup that runs once the app has closed (cleanup_page.rs).
    if let Some(at) = all_args
        .iter()
        .position(|arg| arg == cleanup_page::CLEANUP_ARG)
    {
        std::process::exit(cleanup_page::run_after_exit(&all_args[at + 1..]));
    }
    // No window: the cleanup that starts by itself (cleanup_plan.rs).
    if all_args.iter().any(|arg| arg == cleanup_plan::ARG) {
        std::process::exit(cleanup_plan::run());
    }
    // No window: the files a cleanup left in use, tried again at sign-in.
    if all_args.iter().any(|arg| arg == cleanup_plan::LEFT_ARG) {
        std::process::exit(cleanup_plan::run_left());
    }
    // A copy Windows starts (a scheduled task, or the launcher at sign-in)
    // goes away if the app is already open: that one does the work. Every
    // copy claims its place, so a later one can tell.
    let given = |name: &str| all_args.iter().any(|arg| arg == name);
    let start = window_start(&all_args);
    if start.by_windows && !only_copy() {
        return;
    }
    // Started from outside its install folder, or with --uninstall: the
    // installer's own window, and none of the app's work (installer.rs).
    let installer = installer::mode(&all_args, start.by_windows);
    // Asked before this copy claims its place (`only_copy`), which belongs to
    // the window. With no resident to ask, this process opens a window.
    let by_user = installer.is_none() && start == WindowStart::default();
    if by_user && updates::apply_at_open() {
        return;
    }
    if by_user && !given(OPENED_ARG) && open_through_resident() {
        return;
    }
    // Not for the installer: the app it starts while its last animation still
    // plays would find the place taken.
    if installer.is_none() {
        only_copy();
    }
    // The full Lucide icon set used by the sidebar and pages, plus the brand icons.
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            base_init(cx);
            logs::init(cx);
            // A crash leaves its line in the log (Logs page, Pro mode).
            logs::record_crashes(i18n::tr(cx).log_crash);
            if let Some(mode) = installer {
                // A restored backup reports each optimization it switches.
                notifications::init(cx);
                installer::open(mode, dev_display(cx), cx);
                return;
            }
            show_main_window(cx, start);
            quit_with_main_window(cx);
        });
}

#[cfg(test)]
mod tests {
    use super::{SETTINGS_MAX, WindowStart, read_settings_capped, tray_texts, window_start};
    use afla_core::settings::{Settings, UiMode};

    fn args(list: &[&str]) -> Vec<String> {
        std::iter::once("afla-tweaks.exe")
            .chain(list.iter().copied())
            .map(String::from)
            .collect()
    }

    #[test]
    fn the_launchers_window_starts_like_one_from_windows_but_not_minimized() {
        let signed_in = window_start(&args(&["--signed-in"]));
        assert_eq!(
            signed_in,
            WindowStart {
                by_windows: true,
                minimized: false,
            }
        );
        let scheduled = window_start(&args(&["--scheduled"]));
        assert!(scheduled.by_windows && scheduled.minimized);
        // By hand: neither.
        assert_eq!(window_start(&args(&[])), WindowStart::default());
        // --background alone, as before the icon: minimized, not by Windows.
        let background = window_start(&args(&["--background"]));
        assert!(background.minimized && !background.by_windows);
    }

    #[test]
    fn the_launcher_reads_only_a_settings_file_of_sane_size() {
        let dir = std::env::temp_dir().join(format!("afla-launcher-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        let pro = Settings {
            mode: UiMode::Pro,
            start_in_background: false,
            ..Settings::default()
        };
        std::fs::write(&path, pro.to_json()).unwrap();
        assert_eq!(
            read_settings_capped(&path),
            Settings::from_json(&pro.to_json())
        );
        assert_eq!(read_settings_capped(&path).mode, UiMode::Pro);
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(read_settings_capped(&path), Settings::default());
        // Too large: not even read whole.
        let mut big = pro.to_json();
        big.push_str(&" ".repeat(SETTINGS_MAX as usize));
        std::fs::write(&path, big).unwrap();
        assert_eq!(read_settings_capped(&path), Settings::default());
        assert_eq!(
            read_settings_capped(&dir.join("missing.json")),
            Settings::default()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_tooltips_change_with_the_language_only_where_they_must() {
        let texts = tray_texts();
        assert_ne!(texts.it.pro, texts.en.pro);
        assert_eq!(texts.it.base, texts.en.base);
    }
}

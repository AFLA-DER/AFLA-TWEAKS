//! Diagnostics: Windows' reliability history as a chart of days, and its
//! event logs with filters, saved views, files and properties. The window
//! reads what everyone can; the security log and every change go through the
//! resident.

use std::path::PathBuf;

use afla_core::events::{
    Change, Day, DiagnosticsTab, Event, EventDetail, Kind, LEVELS, Line, LogChoice, LogInfo,
    Period, Record, Reliability, SECURITY, SavedView, Source, csv, day_of, days, diary,
    level_index, query, visible, worst,
};
use afla_core::log::LogTag;
use afla_core::settings::{Settings, UiMode};
use afla_system::resident::serde_json;
use chrono::{DateTime, Local, Offset as _};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::diagnostics as text;
use crate::i18n::{Both, Tr};
use crate::pages::Page;
use crate::resident_link::{LogAction, TweakError};
use crate::settings_store;
use crate::switch::switch;
use crate::theme::Palette;
use crate::widgets::*;

const LEVEL_COLUMN: f32 = 130.;
const NUMBER_COLUMN: f32 = 80.;
const TIME_COLUMN: f32 = 170.;
/// Events read at first; "Load more" reads four times as many.
const FIRST_COUNT: usize = 500;
const LAST_COUNT: usize = 8_000;
const CHART_HEIGHT: f32 = 120.;
/// How big a log can be, in MB.
const SIZES: [u64; 5] = [1, 20, 64, 256, 1024];

/// What the events on the page answer.
#[derive(Clone, PartialEq)]
struct Asked {
    source: Source,
    levels: [bool; 5],
    period: Period,
    ids: String,
    count: usize,
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct DiagnosticsState {
    pub history: Option<Result<Reliability, String>>,
    /// Asked to read the history since the page opened.
    pub asked_history: bool,
    /// The programs in Windows' list and the day each was installed.
    programs: Vec<(String, i64)>,
    /// The diary shown now.
    diary: Vec<Line>,
    /// The day clicked on the chart.
    day: Option<i64>,
    /// The records shown now, and the one open.
    records: Vec<usize>,
    record: Option<usize>,

    /// A log or a file that isn't one of the page's own.
    other: Option<Source>,
    asked: Option<Asked>,
    count: Option<usize>,
    events: Option<Result<Vec<Event>, String>>,
    shown: Vec<(usize, usize)>,
    /// What `shown` answers: worked out again only when it changes.
    shown_for: Option<(String, bool)>,
    open: Option<usize>,
    /// The open event's log and record, and what Windows said of it.
    detail: Option<((String, u64), Result<EventDetail, String>)>,
    xml: bool,

    views: Option<Vec<SavedView>>,
    naming: bool,
    /// The list of every log.
    choosing: bool,
    logs: Option<Result<Vec<LogInfo>, String>>,
    all_logs: bool,
    logs_shown: Vec<usize>,
    /// The log whose properties are open.
    properties: Option<LogInfo>,
    /// The app changed them: they can go back as before.
    changed: bool,
    clearing: bool,
    busy: bool,

    scroll: UniformListScrollHandle,
    record_scroll: UniformListScrollHandle,
    diary_scroll: UniformListScrollHandle,
    logs_scroll: UniformListScrollHandle,
}

impl DiagnosticsState {
    /// Closes the innermost thing open; false when nothing was.
    pub fn close_dialog(&mut self) -> bool {
        std::mem::take(&mut self.clearing)
            || self.properties.take().is_some()
            || std::mem::take(&mut self.choosing)
            || std::mem::take(&mut self.naming)
            || self.open.take().is_some()
            || self.record.take().is_some()
    }

    /// The page opens: what is there stays until the new answers come.
    pub fn opened(&mut self) {
        self.asked_history = false;
        self.asked = None;
    }

    fn events(&self) -> &[Event] {
        match &self.events {
            Some(Ok(events)) => events,
            _ => &[],
        }
    }

    fn history(&self) -> Option<&Reliability> {
        self.history.as_ref()?.as_ref().ok()
    }
}

/// The page's fields.
pub struct DiagnosticsFields {
    history: Entity<InputState>,
    search: Entity<InputState>,
    ids: Entity<InputState>,
    logs: Entity<InputState>,
    name: Entity<InputState>,
}

impl DiagnosticsFields {
    pub fn new(window: &mut Window, cx: &mut Context<AflaApp>) -> (Self, Vec<Subscription>) {
        let at = crate::i18n::at(cx);
        let mut field =
            |hint: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let fields = Self {
            history: field(text::HISTORY_SEARCH[at]),
            search: field(text::SEARCH[at]),
            ids: field(text::IDS[at]),
            logs: field(text::LOGS_SEARCH[at]),
            name: field(""),
        };
        let mut subscriptions: Vec<Subscription> =
            [&fields.history, &fields.search, &fields.ids, &fields.logs]
                .into_iter()
                .map(|field| {
                    cx.subscribe(field, |_, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    })
                })
                .collect();
        subscriptions.push(
            cx.subscribe(&fields.name, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    save_view(this, cx);
                }
            }),
        );
        (fields, subscriptions)
    }
}

// ---------------------------------------------------------------- Reading

pub(crate) fn read_history(cx: &mut Context<AflaApp>) {
    let task = cx.background_executor().spawn(async {
        let programs = afla_system::installed::install_days();
        (afla_system::events::reliability(), programs)
    });
    cx.spawn(async move |this, cx| {
        let (found, programs) = task.await;
        let _ = this.update(cx, |this, cx| {
            this.diagnostics.record = None;
            this.diagnostics.programs = programs;
            this.diagnostics.history = Some(found);
            cx.notify();
        });
    })
    .detach();
}

/// The resident's answer to a question, or why there is none.
async fn from_resident(job: crate::resident_link::Long) -> Result<serde_json::Value, TweakError> {
    job.answer.await.unwrap_or(Err(TweakError::NoResident))
}

/// Reads the events again when what is asked changed.
pub(crate) fn read_events(app: &mut AflaApp, s: Settings, cx: &mut Context<AflaApp>) {
    let state = &mut app.diagnostics;
    let asked = Asked {
        source: (state.other.clone()).unwrap_or_else(|| s.diagnostics.log.source()),
        levels: s.diagnostics.levels,
        period: s.diagnostics.period,
        ids: app.diagnostics_fields.ids.read(cx).value().to_string(),
        count: state.count.unwrap_or(FIRST_COUNT),
    };
    if state.asked.as_ref() == Some(&asked) {
        return;
    }
    let Some(question) = query(asked.levels, asked.period, &asked.ids) else {
        return;
    };
    // Another log: what is there doesn't belong to it.
    if state
        .asked
        .as_ref()
        .is_some_and(|before| before.source != asked.source)
    {
        state.events = None;
    }
    state.shown_for = None;
    state.open = None;
    state.detail = None;
    state.asked = Some(asked.clone());
    let security = asked.source == LogChoice::Security.source();
    if security && s.mode == UiMode::Base {
        state.events = Some(Err(text::SECURITY_PRO[s.language as usize].into()));
        return;
    }
    let job = security.then(|| {
        crate::resident_link::security_events(
            cx,
            asked.levels,
            asked.period,
            &asked.ids,
            asked.count,
        )
    });
    let wanted = asked.clone();
    let here = cx.background_executor().clone();
    cx.spawn(async move |this, cx| {
        let found = match job {
            Some(job) => from_resident(job).await.and_then(|answer| {
                serde_json::from_value(answer["events"].clone())
                    .map_err(|error| TweakError::Failed(error.to_string()))
            }),
            None => here
                .spawn(
                    async move { afla_system::events::read(&asked.source, &question, asked.count) },
                )
                .await
                .map_err(TweakError::Failed),
        };
        let _ = this.update(cx, |this, cx| {
            // The filters changed meanwhile: a newer answer is coming.
            if this.diagnostics.asked.as_ref() != Some(&wanted) {
                return;
            }
            this.diagnostics.shown_for = None;
            this.diagnostics.events =
                Some(found.map_err(|error| crate::resident_link::error_text(cx, error)));
            // Development builds only: AFLA_DEV_EVENT opens the nth event, the
            // list of the logs or this one's properties.
            match crate::app::dev_env("AFLA_DEV_EVENT").as_deref() {
                Some("logs") => {
                    this.diagnostics.choosing = true;
                    read_logs(cx);
                }
                Some("properties") => show_properties(this, cx),
                n => this.diagnostics.open = n.and_then(|n| n.parse().ok()),
            }
            cx.notify();
        });
    })
    .detach();
}

/// A record's number is its own only inside its log.
fn place_of(event: &Event) -> (String, u64) {
    (event.log.clone(), event.record)
}

/// Reads what only the open event shows, once.
fn read_detail(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let state = &mut app.diagnostics;
    let (Some(asked), Some(event)) = (
        &state.asked,
        state.open.and_then(|open| state.events().get(open)),
    ) else {
        return;
    };
    let place = place_of(event);
    if state.detail.as_ref().is_some_and(|(of, _)| *of == place) {
        return;
    }
    let (source, event) = (asked.source.clone(), event.clone());
    state.detail = Some((place.clone(), Ok(EventDetail::default())));
    let job = (source == LogChoice::Security.source())
        .then(|| crate::resident_link::security_event(cx, event.record, &event.source));
    let here = cx.background_executor().clone();
    cx.spawn(async move |this, cx| {
        let found = match job {
            Some(job) => from_resident(job).await.and_then(|answer| {
                serde_json::from_value(answer["detail"].clone())
                    .map_err(|error| TweakError::Failed(error.to_string()))
            }),
            None => here
                .spawn(async move { afla_system::events::detail(&source, &event) })
                .await
                .map_err(TweakError::Failed),
        };
        let _ = this.update(cx, |this, cx| {
            let found = found.map_err(|error| crate::resident_link::error_text(cx, error));
            if let Some((of, detail)) = &mut this.diagnostics.detail
                && *of == place
            {
                *detail = found;
                cx.notify();
            }
        });
    })
    .detach();
}

fn read_logs(cx: &mut Context<AflaApp>) {
    let task = cx
        .background_executor()
        .spawn(async { afla_system::events::logs() });
    cx.spawn(async move |this, cx| {
        let found = task.await;
        let _ = this.update(cx, |this, cx| {
            this.diagnostics.logs = Some(found);
            cx.notify();
        });
    })
    .detach();
}

/// Shows a log or a file; one of the page's own through its button.
fn show_source(app: &mut AflaApp, source: Source, cx: &mut Context<AflaApp>) {
    let state = &mut app.diagnostics;
    state.count = None;
    state.choosing = false;
    let own = LogChoice::ALL
        .into_iter()
        .find(|log| log.source() == source);
    state.other = own.is_none().then_some(source);
    if let Some(own) = own {
        settings_store::save_view(cx, |s| s.diagnostics.log = own);
    }
    cx.notify();
}

// ---------------------------------------------------------------- Saved views

fn views_path() -> Option<PathBuf> {
    settings_store::data_dir().map(|dir| dir.join("viste-eventi.json"))
}

fn views(state: &mut DiagnosticsState) -> &[SavedView] {
    state.views.get_or_insert_with(|| {
        settings_store::read(views_path())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    })
}

fn write_views(app: &AflaApp, cx: &mut App) {
    let text = serde_json::to_string_pretty(&app.diagnostics.views).unwrap_or_default();
    if let Some(path) = views_path()
        && let Err(error) = settings_store::write(&path, &text)
    {
        settings_store::set_failure_in(cx, LogTag::App, error);
    }
}

fn save_view(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let name = app
        .diagnostics_fields
        .name
        .read(cx)
        .value()
        .trim()
        .to_string();
    let Some(asked) = app.diagnostics.asked.clone().filter(|_| !name.is_empty()) else {
        return;
    };
    app.diagnostics.naming = false;
    let view = SavedView {
        name: name.chars().take(40).collect(),
        source: asked.source,
        levels: asked.levels,
        period: asked.period,
        ids: asked.ids,
    };
    views(&mut app.diagnostics);
    if let Some(views) = &mut app.diagnostics.views {
        // A name already there takes the new choices.
        views.retain(|old| old.name != view.name);
        views.push(view);
    }
    write_views(app, cx);
    cx.notify();
}

fn use_view(app: &mut AflaApp, view: SavedView, window: &mut Window, cx: &mut Context<AflaApp>) {
    settings_store::save_view(cx, |s| {
        s.diagnostics.levels = view.levels;
        s.diagnostics.period = view.period;
    });
    app.diagnostics_fields
        .ids
        .update(cx, |field, cx| field.set_value(view.ids, window, cx));
    show_source(app, view.source, cx);
}

// ---------------------------------------------------------------- Files and changes

/// Asks where, then writes there in the background.
fn save_file(
    name: String,
    write: impl FnOnce(&std::path::Path) -> Result<(), String> + Send + 'static,
    cx: &mut Context<AflaApp>,
) {
    let receiver = cx.prompt_for_new_path(&settings_store::documents_dir(), Some(&name));
    let saved = text::EXPORTED[crate::i18n::at(cx)];
    cx.spawn(async move |_, cx| {
        let Ok(Ok(Some(path))) = receiver.await else {
            return;
        };
        let file = path.clone();
        let result = cx
            .background_executor()
            .spawn(async move { write(&file) })
            .await;
        cx.update(|cx| match result {
            Ok(()) => {
                let text = format!("{saved} {}", path.display());
                settings_store::set_notice_in(cx, LogTag::App, text, true);
            }
            Err(error) => settings_store::set_failure_in(cx, LogTag::App, error),
        });
    })
    .detach();
}

fn export_events(app: &AflaApp, cx: &mut Context<AflaApp>) {
    let Some(asked) = app.diagnostics.asked.clone() else {
        return;
    };
    let Some(question) = query(asked.levels, asked.period, &asked.ids) else {
        return;
    };
    let name = format!("Eventi-{}.evtx", Local::now().format("%Y%m%d-%H%M"));
    save_file(
        name,
        move |path| {
            // Windows only writes a new file: one there, which the user chose
            // to replace, goes once the new one is ready.
            let new = path.with_extension("evtx.new");
            let _ = std::fs::remove_file(&new);
            afla_system::events::export(&asked.source, &question, &new)?;
            std::fs::rename(&new, path).map_err(|error| error.to_string())
        },
        cx,
    );
}

fn export_history(app: &AflaApp, at: usize, cx: &mut Context<AflaApp>) {
    let Some(history) = app.diagnostics.history() else {
        return;
    };
    let mut rows = vec![vec![
        text::WHEN[at].to_string(),
        text::COLUMNS[0][at].to_string(),
        text::COLUMNS[1][at].to_string(),
        text::COLUMNS[2][at].to_string(),
        text::DETAILS[at].to_string(),
    ]];
    rows.extend(history.records.iter().map(|record| {
        vec![
            time(record.time * 1000),
            text::KINDS[record.kind as usize][at].to_string(),
            title_of(record).to_string(),
            format!("{} {}", record.source, record.id),
            record.message.clone(),
        ]
    }));
    rows.extend(history.index.iter().map(|(when, index)| {
        vec![
            time(when * 1000),
            text::INDEX[at].to_string(),
            format!("{index:.2}"),
        ]
    }));
    let name = format!("Affidabilita-{}.csv", Local::now().format("%Y%m%d"));
    save_file(
        name,
        move |path| std::fs::write(path, csv(rows)).map_err(|error| error.to_string()),
        cx,
    );
}

fn open_file(at: usize, cx: &mut Context<AflaApp>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(text::OPEN_FILE[at].into()),
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let _ = this.update(cx, |this, cx| {
            show_source(this, Source::File(path.display().to_string()), cx);
        });
    })
    .detach();
}

fn show_properties(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if let Some(Source::Log(name)) = app.diagnostics.asked.as_ref().map(|asked| &asked.source) {
        let name = name.clone();
        read_properties(app, &name);
        cx.notify();
    }
}

fn read_properties(app: &mut AflaApp, name: &str) {
    let kit = afla_system::recovery::kit_dir();
    app.diagnostics.properties = afla_system::events::log_info(name);
    app.diagnostics.changed = afla_system::events::originals(&kit).contains_key(name);
}

/// Sends a change of the log whose properties are open.
fn change_log(app: &mut AflaApp, action: LogAction, cx: &mut Context<AflaApp>) {
    let Some(log) = &app.diagnostics.properties else {
        return;
    };
    if std::mem::replace(&mut app.diagnostics.busy, true) {
        return;
    }
    app.diagnostics.clearing = false;
    let name = log.name.clone();
    let job = crate::resident_link::event_log(cx, &name, action);
    let at = crate::i18n::at(cx);
    cx.notify();
    cx.spawn(async move |this, cx| {
        let result = from_resident(job).await;
        let _ = this.update(cx, |this, cx| {
            this.diagnostics.busy = false;
            match result {
                Ok(answer) => {
                    let text = match answer["copy"].as_str() {
                        Some(copy) => format!("{} {copy}", text::CLEARED[at]),
                        None => format!("{}: {name}", text::CHANGED[at]),
                    };
                    settings_store::set_notice_in(cx, LogTag::Windows, text, true);
                }
                Err(error) => {
                    let error = crate::resident_link::error_text(cx, error);
                    let text = format!("{name}: {error}");
                    settings_store::set_failure_in(cx, LogTag::Windows, text);
                }
            }
            if this.diagnostics.properties.is_some() {
                read_properties(this, &name);
            }
            this.diagnostics.logs = None;
            this.diagnostics.asked = None;
            cx.notify();
        });
    })
    .detach();
}

/// Only the program's name and the number leave the PC, on a click.
fn search_online(source: &str, id: u32, cx: &mut App) {
    let words: String = format!("{source} event id {id}")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '+' })
        .collect();
    cx.open_url(&format!("https://www.google.com/search?q={words}"));
}

// ---------------------------------------------------------------- Texts

/// Milliseconds since 1970 as the user's date and time.
fn time(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms).map_or_else(String::new, |time| {
        time.with_timezone(&Local)
            .format("%d/%m/%Y %H:%M:%S")
            .to_string()
    })
}

/// A UTC time in the user's, both in seconds.
fn local(seconds: i64) -> i64 {
    DateTime::from_timestamp(seconds, 0).map_or(seconds, |time| {
        seconds + i64::from(time.with_timezone(&Local).offset().fix().local_minus_utc())
    })
}

fn date(day: i64, format: &str) -> String {
    DateTime::from_timestamp(day * 86_400, 0)
        .map_or_else(String::new, |time| time.format(format).to_string())
}

fn title_of(record: &Record) -> &str {
    if record.product.is_empty() {
        &record.source
    } else {
        &record.product
    }
}

fn level_look(level: usize, p: &Palette) -> (IconName, Hsla) {
    match level {
        0 | 1 => (IconName::CircleX, p.danger_text),
        2 => (IconName::TriangleAlert, p.risk[2]),
        _ => (IconName::Info, p.muted),
    }
}

/// A kind of the reliability history looks like the level it is worth.
fn kind_look(kind: Kind, p: &Palette) -> (IconName, Hsla) {
    level_look(
        match kind {
            Kind::AppFailure | Kind::WindowsFailure | Kind::OtherFailure => 1,
            Kind::Warning => 2,
            Kind::Info => 3,
        },
        p,
    )
}

// ---------------------------------------------------------------- Page

pub fn render(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::Diagnostics.info(s.language, s.mode);
    let tab = s.diagnostics.tab;
    let head = v_flex()
        .gap_4()
        .child(page_header(info.title, text::SUBTITLE[at], &p))
        .child(
            h_flex().child(segmented_with_icons(
                "diagnostics-tab",
                [
                    (DiagnosticsTab::Reliability, IconName::Activity),
                    (DiagnosticsTab::Changes, IconName::ListClock),
                    (DiagnosticsTab::Events, IconName::ScrollText),
                ]
                .into_iter()
                .zip(text::TABS)
                .map(|((tab, icon), name)| (tab, name[at].into(), icon))
                .collect(),
                tab,
                ui,
                cx,
                |tab, cx| settings_store::save_view(cx, |s| s.diagnostics.tab = tab),
            )),
        );
    let body = match tab {
        DiagnosticsTab::Reliability => reliability(app, window, ui, tr, s, cx),
        DiagnosticsTab::Changes => changes(app, ui, s, cx),
        DiagnosticsTab::Events => events(app, window, ui, tr, s, cx),
    };
    let page = v_flex()
        .p_7()
        .gap_4()
        .child(head.flex_shrink_0())
        .children(body);
    list_page("diagnostics", page, &ui.scroll)
}

/// Windows' history, read when the page opens; else why it is not there.
fn history<'a>(
    app: &'a mut AflaApp,
    at: usize,
    p: &Palette,
    cx: &mut Context<AflaApp>,
) -> Result<&'a Reliability, Vec<AnyElement>> {
    if !std::mem::replace(&mut app.diagnostics.asked_history, true) {
        read_history(cx);
    }
    let text = match &app.diagnostics.history {
        Some(Ok(history)) if !(history.index.is_empty() && history.records.is_empty()) => {
            return Ok(history);
        }
        None => text::READING_HISTORY[at].to_string(),
        Some(Ok(_)) => text::NO_HISTORY[at].to_string(),
        Some(Err(error)) => error.clone(),
    };
    Err(vec![
        card(p)
            .child(status_line(IconName::ScrollText, text, p))
            .into_any_element(),
    ])
}

/// How many days back, and the button that reads again.
fn span_and_refresh(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> [AnyElement; 2] {
    let at = s.language as usize;
    [
        segmented(
            "diagnostics-days",
            [7u16, 30, 90]
                .map(|days| (days, format!("{days} {}", text::DAYS[at]).into()))
                .to_vec(),
            s.diagnostics.days,
            ui,
            cx,
            |days, cx| settings_store::save_view(cx, |s| s.diagnostics.days = days),
        )
        .into_any_element(),
        small_button(
            "history-refresh",
            text::REFRESH[at],
            Some(IconName::RefreshCw),
            ButtonKind::Ghost,
            cx.listener(|_, _: &ClickEvent, _, cx| read_history(cx)),
            ui,
            cx,
        )
        .into_any_element(),
    ]
}

/// The diary: what was installed, updated and removed each day, next to that
/// day's errors.
fn changes(app: &mut AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Vec<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    if let Err(why) = history(app, at, &p, cx) {
        return why;
    }
    let state = &mut app.diagnostics;
    let Some(Ok(found)) = &state.history else {
        return Vec::new();
    };
    let today = day_of(local(Local::now().timestamp()));
    let first = today - i64::from(s.diagnostics.days) + 1;
    let shown = s.diagnostics.changes;
    state.diary = diary(found, &state.programs, first, shown, local);
    let count = state.diary.len();
    let mut types = h_flex().flex_wrap().gap_2().flex_1();
    for (group, (name, icon)) in text::CHANGE_GROUPS.iter().zip(CHANGE_ICONS).enumerate() {
        types = types.child(small_button(
            format!("diary-group-{group}"),
            name[at],
            Some(icon),
            ButtonKind::Choice(shown[group]),
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                settings_store::save_view(cx, |s| {
                    s.diagnostics.changes[group] = !s.diagnostics.changes[group];
                });
            },
            ui,
            cx,
        ));
    }
    let row_palette = p;
    let rows = uniform_list(
        "diary-list",
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range
                .filter_map(|row| diary_row(this, row, &row_palette, at, cx))
                .collect::<Vec<_>>()
        }),
    );
    let list = card(&p)
        .flex_1()
        .min_h(size_px(LIST_MIN_HEIGHT))
        .gap_3()
        .child(body_text(text::CHANGES_TEXT[at], &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(types)
                .children(span_and_refresh(ui, s, cx)),
        )
        .when(count == 0, |card| {
            card.child(body_text(text::NO_CHANGES[at], &p))
        })
        .child(fast_list("diary", rows, &app.diagnostics.diary_scroll));
    vec![list.into_any_element()]
}

/// In the order of [`Change::group`].
const CHANGE_ICONS: [IconName; 4] = [
    IconName::Package,
    IconName::RefreshCw,
    IconName::Cpu,
    IconName::CircleX,
];

fn change_look(change: Change, p: &Palette) -> (IconName, Hsla) {
    match change {
        Change::Installed => (IconName::PackagePlus, p.green_text),
        Change::Removed => (IconName::PackageMinus, p.muted),
        Change::Updated => (IconName::RefreshCw, p.accent_text),
        Change::Driver => (IconName::Cpu, p.accent_text),
        Change::Refused => (IconName::TriangleAlert, p.risk[2]),
        Change::Failure => (IconName::CircleX, p.danger_text),
    }
}

fn diary_row(
    app: &AflaApp,
    row: usize,
    p: &Palette,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let row_line = match app.diagnostics.diary.get(row)? {
        Line::Day {
            number,
            changes,
            errors,
        } => {
            let of = |count: usize, [one, many]: [Both; 2]| {
                (count > 0).then(|| format!("{count} {}", if count == 1 { one } else { many }[at]))
            };
            let said = [
                of(*changes, text::CHANGE_COUNT),
                of(*errors, text::ERROR_COUNT),
            ];
            return Some(
                h_flex()
                    .w_full()
                    .h(row_height(p))
                    .gap_4()
                    .items_center()
                    .border_t_1()
                    .border_color(p.border)
                    .child(section_title(date(*number, "%d/%m/%Y")))
                    .child(
                        div()
                            .text_sm()
                            .text_color(p.muted)
                            .child(said.into_iter().flatten().collect::<Vec<_>>().join(" · ")),
                    )
                    .into_any_element(),
            );
        }
        line => line,
    };
    let Line::One {
        change,
        name,
        time: when,
        times,
        record,
    } = row_line
    else {
        return None;
    };
    let (icon, color) = change_look(*change, p);
    let record = *record;
    let kind = text::CHANGE_NAMES[*change as usize][at];
    let said = match times {
        1 => kind.to_string(),
        times => format!(
            "{kind} · {}",
            text::TIMES[at].replace("{n}", &times.to_string())
        ),
    };
    let detail = crate::details::Detail {
        title: name.clone().into(),
        short: kind.into(),
        more: text::FROM_LIST[at].into(),
        facts: Vec::new(),
        writes: None,
    };
    let clock = record.map(|_| {
        DateTime::from_timestamp(local(*when), 0)
            .map_or_else(String::new, |time| time.format("%H:%M").to_string())
    });
    Some(
        line(("diary-row", row), name, p)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                match record {
                    Some(_) => this.diagnostics.record = record,
                    None => crate::details::open(detail.clone(), cx),
                }
                cx.notify();
            }))
            .child(Icon::new(icon).size(size_px(18.)).text_color(color))
            .child(row_text(name.clone(), said, p))
            .children(clock.map(|clock| cell(clock, 60., p)))
            .into_any_element(),
    )
}

fn reliability(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    if let Err(why) = history(app, at, &p, cx) {
        return why;
    }
    let Some(history) = app.diagnostics.history() else {
        return Vec::new();
    };
    let span = s.diagnostics.days;
    let today = day_of(local(Local::now().timestamp()));
    let shown = days(history, today, span, local);
    let first = today - i64::from(span) + 1;
    let day = app.diagnostics.day.filter(|day| *day >= first);
    let kinds = s.diagnostics.kinds;
    let words: Vec<String> = app
        .diagnostics_fields
        .history
        .read(cx)
        .value()
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let filtered = !words.is_empty() || kinds.contains(&false);
    // How many of each type the buttons can show.
    let mut totals = [0usize; 5];
    let mut records = Vec::new();
    for (index, record) in history.records.iter().enumerate() {
        let of = day_of(local(record.time));
        if !day.map_or(of >= first, |day| of == day) || !record.has(&words) {
            continue;
        }
        totals[record.kind as usize] += 1;
        if kinds[record.kind as usize] {
            records.push(index);
        }
    }
    let newest = history.index.iter().max_by_key(|(time, _)| *time);
    let since = Local::now().timestamp() - i64::from(span) * 86_400;
    let worst: Vec<String> = worst(&history.records, since)
        .into_iter()
        .map(|(name, count)| format!("{name} ({count})"))
        .collect();
    let mut types = h_flex().flex_wrap().gap_2();
    for kind in Kind::ALL {
        let index = kind as usize;
        types = types.child(small_button(
            format!("history-kind-{index}"),
            format!("{} {}", text::KINDS[index][at], totals[index]),
            Some(kind_look(kind, &p).0),
            ButtonKind::Choice(kinds[index]),
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                settings_store::save_view(cx, |s| {
                    s.diagnostics.kinds[index] = !s.diagnostics.kinds[index];
                });
            },
            ui,
            cx,
        ));
    }
    let top = h_flex()
        .flex_wrap()
        .gap_4()
        .items_center()
        .child(
            div()
                .text_2xl()
                .font_weight(FontWeight::BOLD)
                .font_family(MONO)
                .children(newest.map(|(_, index)| {
                    let text = format!("{index:.1}");
                    if at == 0 {
                        text.replace('.', ",")
                    } else {
                        text
                    }
                })),
        )
        .child(
            div()
                .flex_1()
                .min_w(size_px(180.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text::INDEX[at]),
        )
        .children(span_and_refresh(ui, s, cx))
        .child(small_button(
            "history-export",
            text::EXPORT[at],
            Some(IconName::Download),
            ButtonKind::Ghost,
            cx.listener(move |this, _: &ClickEvent, _, cx| export_history(this, at, cx)),
            ui,
            cx,
        ));
    let chart = card(&p)
        .flex_shrink_0()
        .gap_3()
        .child(top)
        .child(body_text(
            format!("{} {}", text::INDEX_TEXT[at], text::CHART_HINT[at]),
            &p,
        ))
        .child(chart(&shown, day, &p, cx))
        .when(!worst.is_empty(), |card| {
            card.child(div().text_sm().text_color(p.muted).child(format!(
                "{} {}",
                text::WORST[at],
                worst.join(", ")
            )))
        });
    let count = records.len();
    app.diagnostics.records = records;
    let row_ui = ui.clone();
    let rows = uniform_list(
        "history-list",
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range
                .filter_map(|row| record_row(this, row, &row_ui, at, cx))
                .collect::<Vec<_>>()
        }),
    );
    let title = day.map_or_else(
        || text::WHOLE_PERIOD[at].to_string(),
        |day| date(day, "%d/%m/%Y"),
    );
    let all = day.map(|_| {
        small_button(
            "history-all",
            text::WHOLE_PERIOD[at],
            Some(IconName::X),
            ButtonKind::Ghost,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.diagnostics.day = None;
                cx.notify();
            }),
            ui,
            cx,
        )
    });
    let list = card(&p)
        .flex_1()
        .min_h(size_px(LIST_MIN_HEIGHT))
        .gap_2()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(section_title(title).flex_1())
                .children(all),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(
                    search_box(
                        "history-search",
                        &app.diagnostics_fields.history,
                        false,
                        tr.programs_clear_search,
                        window,
                        ui,
                        cx,
                    )
                    .flex_1()
                    .min_w(size_px(240.)),
                )
                .child(types),
        )
        .when(count == 0, |card| {
            let text = if filtered {
                text::NOTHING_FILTERED
            } else {
                text::NOTHING
            };
            card.child(body_text(text[at], &p))
        })
        .child(fast_list("history", rows, &app.diagnostics.record_scroll));
    vec![chart.into_any_element(), list.into_any_element()]
}

/// A column for each day: as high as its index, with a mark for errors and
/// one for warnings below.
fn chart(shown: &[Day], picked: Option<i64>, p: &Palette, cx: &mut Context<AflaApp>) -> Div {
    let every = shown.len().div_ceil(10);
    let mark = |on: bool, color: Hsla| {
        div()
            .size(size_px(7.))
            .rounded_full()
            .when(on, |mark| mark.bg(color))
    };
    h_flex()
        .w_full()
        .items_end()
        .gap(px(if shown.len() > 40 { 1. } else { 3. }))
        .children(shown.iter().enumerate().map(|(position, day)| {
            let number = day.number;
            let index = day.index.unwrap_or(0.) as f32;
            let color = if index >= 7. {
                p.green
            } else if index >= 4. {
                p.risk[2]
            } else {
                p.danger
            };
            let errors = day.counts[..3].iter().sum::<usize>() > 0;
            let warnings = day.counts[Kind::Warning as usize] > 0;
            v_flex()
                .id(("history-day", position))
                .role(Role::Button)
                .aria_label(format!("{}: {index:.1}", date(number, "%d/%m/%Y")))
                .flex_1()
                .min_w_0()
                .gap_1()
                .items_center()
                .rounded(px(4.))
                .cursor_pointer()
                .when(picked == Some(number), |day| day.bg(p.selected))
                .hover(|day| day.bg(p.raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let day = &mut this.diagnostics.day;
                    *day = (*day != Some(number)).then_some(number);
                    this.diagnostics.record_scroll = Default::default();
                    cx.notify();
                }))
                .child(
                    v_flex()
                        .w_full()
                        .h(size_px(CHART_HEIGHT))
                        .justify_end()
                        .child(
                            div()
                                .w_full()
                                .h(relative((index / 10.).clamp(0., 1.)))
                                .rounded_t(px(3.))
                                .bg(color.opacity(0.75)),
                        ),
                )
                .child(mark(errors, p.danger))
                .child(mark(warnings, p.risk[2]))
                .child(
                    div()
                        .h(size_px(16.))
                        .text_xs()
                        .text_color(p.dim)
                        .whitespace_nowrap()
                        .when(position % every == 0, |label| {
                            label.child(date(number, "%d/%m"))
                        }),
                )
        }))
}

fn record_row(
    app: &AflaApp,
    row: usize,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let index = *app.diagnostics.records.get(row)?;
    let record = app.diagnostics.history()?.records.get(index)?;
    let (icon, color) = kind_look(record.kind, &p);
    Some(
        line(("history-row", row), title_of(record), &p)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.diagnostics.record = Some(index);
                cx.notify();
            }))
            .child(Icon::new(icon).size(size_px(18.)).text_color(color))
            .child(row_text(
                title_of(record).to_string(),
                one_line(&record.message),
                &p,
            ))
            .when(app.columns_that_fit(cx) > 2, |row| {
                row.child(cell(text::KINDS[record.kind as usize][at], 170., &p))
            })
            .child(cell(time(record.time * 1000), TIME_COLUMN, &p))
            .into_any_element(),
    )
}

/// A row of a list that opens something.
fn line(id: impl Into<ElementId>, label: &str, p: &Palette) -> Stateful<Div> {
    let raised = p.raised;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label.to_string())
        .w_full()
        .h(row_height(p))
        .px_4()
        .gap_4()
        .items_center()
        .border_t_1()
        .border_color(p.border)
        .cursor_pointer()
        .hover(move |row| row.bg(raised))
}

fn cell(text: impl Into<SharedString>, width: f32, p: &Palette) -> Div {
    div()
        .w(size_px(width))
        .flex_shrink_0()
        .truncate()
        .text_sm()
        .text_color(p.muted)
        .child(text.into())
}

fn one_line(text: &str) -> String {
    text.split_whitespace()
        .take(40)
        .collect::<Vec<_>>()
        .join(" ")
}

fn events(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    let view = s.diagnostics;
    read_events(app, s, cx);
    read_detail(app, cx);
    let search = app.diagnostics_fields.search.read(cx).value().to_string();
    let ids = app.diagnostics_fields.ids.read(cx).value().to_string();
    let wrong_ids = query(view.levels, view.period, &ids).is_none();
    let state = &mut app.diagnostics;
    let wanted = Some((search, view.grouped));
    if state.shown_for != wanted {
        let search = wanted.as_ref().map_or("", |(search, _)| search);
        state.shown = visible(state.events(), search, view.grouped);
        state.shown_for = wanted;
    }
    let saved = views(state).to_vec();
    let state = &app.diagnostics;
    let (count, loaded) = (state.shown.len(), state.events().len());
    let asked = state.asked.as_ref();
    // The five of the page, and the one chosen elsewhere.
    let mut logs: Vec<(Option<LogChoice>, SharedString, IconName)> = LogChoice::ALL
        .into_iter()
        .zip(text::LOGS)
        .map(|(log, name)| {
            let icon = match log {
                LogChoice::Main => IconName::Star,
                LogChoice::System => IconName::Cog,
                LogChoice::Application => IconName::Package,
                LogChoice::Setup => IconName::Download,
                LogChoice::Security => IconName::Shield,
            };
            (Some(log), name[at].into(), icon)
        })
        .collect();
    if let Some(Source::Log(name) | Source::File(name)) = &state.other {
        let short = name.rsplit(['\\']).next().unwrap_or(name);
        logs.push((
            None,
            short
                .trim_start_matches("Microsoft-Windows-")
                .to_string()
                .into(),
            IconName::FileText,
        ));
    }
    let app_handle = cx.entity().downgrade();
    let sources = segmented_with_icons(
        "diagnostics-log",
        logs,
        state.other.is_none().then_some(view.log),
        ui,
        cx,
        move |log, cx| {
            if let Some(log) = log {
                let _ = app_handle.update(cx, |this, cx| show_source(this, log.source(), cx));
            }
        },
    );
    let one_log = matches!(asked.map(|asked| &asked.source), Some(Source::Log(_)));
    let secret = asked.is_some_and(|asked| asked.source == LogChoice::Security.source());
    let tool = |key: &'static str,
                name: Both,
                icon: IconName,
                act: fn(&mut AflaApp, usize, &mut Context<AflaApp>),
                cx: &mut Context<AflaApp>| {
        small_button(
            key,
            name[at],
            Some(icon),
            ButtonKind::Ghost,
            cx.listener(move |this, _: &ClickEvent, _, cx| act(this, at, cx)),
            ui,
            cx,
        )
    };
    let tools = h_flex()
        .flex_wrap()
        .gap_1()
        .child(tool(
            "events-logs",
            text::OTHER_LOGS,
            IconName::List,
            |this, _, cx| {
                this.diagnostics.choosing = true;
                if this.diagnostics.logs.is_none() {
                    read_logs(cx);
                }
                cx.notify();
            },
            cx,
        ))
        .child(tool(
            "events-open",
            text::OPEN_FILE,
            IconName::FolderOpen,
            |_, at, cx| open_file(at, cx),
            cx,
        ))
        .child(tool(
            "events-refresh",
            text::REFRESH,
            IconName::RefreshCw,
            |this, _, cx| {
                this.diagnostics.asked = None;
                cx.notify();
            },
            cx,
        ))
        // The copy of the security log would be readable by everyone.
        .when(!secret && loaded > 0, |row| {
            row.child(tool(
                "events-export",
                text::EXPORT,
                IconName::Download,
                |this, _, cx| export_events(this, cx),
                cx,
            ))
        })
        .when(one_log, |row| {
            row.child(tool(
                "events-properties",
                text::PROPERTIES,
                IconName::Settings2,
                |this, _, cx| show_properties(this, cx),
                cx,
            ))
        });
    let mut levels = h_flex().flex_wrap().gap_2();
    for (index, name) in text::LEVELS.iter().enumerate() {
        levels = levels.child(small_button(
            format!("events-level-{}", LEVELS[index]),
            name[at],
            Some(level_look(index, &p).0),
            ButtonKind::Choice(view.levels[index]),
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                settings_store::save_view(cx, |s| {
                    s.diagnostics.levels[index] = !s.diagnostics.levels[index];
                });
            },
            ui,
            cx,
        ));
    }
    let periods = segmented(
        "events-period",
        Period::ALL
            .into_iter()
            .zip(text::PERIODS)
            .map(|(period, name)| (period, name[at].into()))
            .collect(),
        view.period,
        ui,
        cx,
        |period, cx| settings_store::save_view(cx, |s| s.diagnostics.period = period),
    );
    let fields = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(
            search_box(
                "events-search",
                &app.diagnostics_fields.search,
                false,
                tr.programs_clear_search,
                window,
                ui,
                cx,
            )
            .flex_1()
            .min_w(size_px(240.)),
        )
        .child(
            search_box(
                "events-ids",
                &app.diagnostics_fields.ids,
                false,
                tr.programs_clear_search,
                window,
                ui,
                cx,
            )
            .w(size_px(290.)),
        )
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(div().text_sm().child(text::GROUPED[at]))
                .child(switch(
                    "events-grouped",
                    view.grouped,
                    |_, _, cx| {
                        settings_store::save_view(cx, |s| {
                            s.diagnostics.grouped = !s.diagnostics.grouped;
                        });
                    },
                    ui,
                    cx,
                )),
        );
    let mut chips = h_flex().flex_wrap().gap_2().items_center();
    for (index, one) in saved.into_iter().enumerate() {
        let name = one.name.clone();
        chips = chips
            .child(small_button(
                format!("events-view-{index}"),
                one.name.clone(),
                Some(IconName::Bookmark),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    use_view(this, one.clone(), window, cx)
                }),
                ui,
                cx,
            ))
            .child(icon_button(
                format!("events-forget-{index}"),
                IconName::X,
                text::FORGET[at],
                26.,
                p.background,
                Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(views) = &mut this.diagnostics.views {
                        views.retain(|view| view.name != name);
                    }
                    write_views(this, cx);
                    cx.notify();
                }))),
                ui,
                cx,
            ));
    }
    chips = chips.child(small_button(
        "events-save-view",
        text::SAVE_VIEW[at],
        Some(IconName::Plus),
        ButtonKind::Ghost,
        cx.listener(|this, _: &ClickEvent, window, cx| {
            this.diagnostics.naming = true;
            this.diagnostics_fields.name.update(cx, |field, cx| {
                field.set_value("", window, cx);
                field.focus(window, cx);
            });
            cx.notify();
        }),
        ui,
        cx,
    ));
    let filters = v_flex()
        .flex_shrink_0()
        .gap_3()
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .child(sources)
                .child(tools),
        )
        .child(fields)
        .when(wrong_ids, |filters| {
            filters.child(
                div()
                    .text_sm()
                    .text_color(p.danger_text)
                    .child(text::WRONG_IDS[at]),
            )
        })
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(levels)
                .child(periods)
                .child(chips),
        );
    let state = &app.diagnostics;
    let full = asked.is_some_and(|asked| loaded >= asked.count && asked.count < LAST_COUNT);
    let status = h_flex()
        .gap_3()
        .items_center()
        .text_sm()
        .text_color(p.muted)
        .child(format!(
            "{} {}",
            afla_core::format::count(count as u64),
            text::FOUND[at]
        ))
        .when(full, |row| {
            row.child(text::NEWEST[at]).child(small_button(
                "events-more",
                text::MORE[at],
                Some(IconName::ChevronDown),
                ButtonKind::Link,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    let now = this.diagnostics.count.unwrap_or(FIRST_COUNT);
                    this.diagnostics.count = Some((now * 4).min(LAST_COUNT));
                    cx.notify();
                }),
                ui,
                cx,
            ))
        });
    let empty = (count == 0).then(|| {
        let text = match &state.events {
            None => text::READING[at].to_string(),
            Some(Err(error)) => error.clone(),
            Some(Ok(_)) if secret => text::EMPTY_SECURITY[at].to_string(),
            Some(Ok(_)) => text::EMPTY[at].to_string(),
        };
        status_line(IconName::ScrollText, text, &p)
    });
    let title = |name: Both| div().child(name[at].to_uppercase());
    // Without room, the level is its icon alone.
    let columns = app.columns_that_fit(cx);
    let titles = h_flex()
        .px_4()
        .mr(px(SCROLL_ARROW))
        .gap_4()
        .text_xs()
        .text_color(p.dim)
        .when(columns > 2, |row| {
            row.child(title(text::COLUMNS[0]).w(size_px(LEVEL_COLUMN)))
        })
        .child(title(text::COLUMNS[1]).flex_1())
        .when(columns > 3, |row| {
            row.child(title(text::COLUMNS[2]).w(size_px(NUMBER_COLUMN)))
        })
        .child(title(text::COLUMNS[3]).w(size_px(TIME_COLUMN)));
    let row_ui = ui.clone();
    let rows = uniform_list(
        "events-list",
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range
                .filter_map(|row| event_row(this, row, &row_ui, at, cx))
                .collect::<Vec<_>>()
        }),
    );
    let list = card(&p)
        .flex_1()
        .min_h(size_px(LIST_MIN_HEIGHT))
        .gap_2()
        .child(status)
        .child(titles)
        .children(empty)
        .child(fast_list("events", rows, &app.diagnostics.scroll));
    vec![filters.into_any_element(), list.into_any_element()]
}

fn event_row(
    app: &AflaApp,
    row: usize,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let (index, count) = *app.diagnostics.shown.get(row)?;
    let event = app.diagnostics.events().get(index)?;
    let level = level_index(event.level);
    let (icon, color) = level_look(level, &p);
    let columns = app.columns_that_fit(cx);
    Some(
        line(("event", row), &event.source, &p)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.diagnostics.open = Some(index);
                cx.notify();
            }))
            .child(
                h_flex()
                    .when(columns > 2, |cell| cell.w(size_px(LEVEL_COLUMN)))
                    .flex_shrink_0()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .child(Icon::new(icon).size(size_px(18.)).text_color(color))
                    .when(columns > 2, |cell| cell.child(text::LEVELS[level][at])),
            )
            .child(row_text(
                event
                    .source
                    .trim_start_matches("Microsoft-Windows-")
                    .to_string(),
                one_line(&event.message),
                &p,
            ))
            .when(count > 1, |row| {
                row.child(badge(format!("× {count}"), Tone::Accent, &p))
            })
            .when(columns > 3, |row| {
                row.child(cell(event.id.to_string(), NUMBER_COLUMN, &p))
            })
            .child(cell(time(event.time), TIME_COLUMN, &p))
            .into_any_element(),
    )
}

// ---------------------------------------------------------------- Dialogs

/// The dialog open on the page.
pub fn dialog(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    let state = &app.diagnostics;
    if let Some(log) = state.properties.as_ref().filter(|_| state.clearing) {
        let text = text::CLEAR_TEXT[at].replace("{name}", &log.name);
        return Some(crate::app::ask(
            crate::app::Question {
                id: "log-clear",
                icon: IconName::Trash,
                title: text::CLEAR_TITLE[at].into(),
                yes: text::CLEAR[at].into(),
                kind: ButtonKind::Danger,
            },
            status_line(IconName::ScrollText, text, &p),
            |this| this.diagnostics.clearing = false,
            |this, cx| change_log(this, LogAction::Clear, cx),
            ui,
            tr,
            cx,
        ));
    }
    let (title, icon, width, body) = if let Some(log) = state.properties.clone() {
        (
            log.name.clone(),
            IconName::Settings2,
            640.,
            properties(&log, state.changed, ui, s, cx),
        )
    } else if state.choosing {
        (
            text::OTHER_LOGS[at].to_string(),
            IconName::List,
            760.,
            logs(app, window, ui, tr, at, cx),
        )
    } else if state.naming {
        let body = vec![
            body_text(text::VIEW_TEXT[at], &p).into_any_element(),
            text_field(
                text::VIEW_NAME[at],
                &app.diagnostics_fields.name,
                window,
                &p,
                cx,
            )
            .into_any_element(),
            h_flex()
                .justify_end()
                .child(button(
                    "view-save",
                    text::SAVE[at],
                    Some(IconName::Check),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| save_view(this, cx)),
                    ui,
                    cx,
                ))
                .into_any_element(),
        ];
        (
            text::SAVE_VIEW[at].to_string(),
            IconName::Bookmark,
            520.,
            body,
        )
    } else if let Some(event) = state.open.and_then(|open| state.events().get(open)) {
        (
            format!("{} · {}", event.source, event.id),
            level_look(level_index(event.level), &p).0,
            760.,
            event_body(app, event, ui, at, cx),
        )
    } else {
        let record = state.history()?.records.get(state.record?)?;
        (
            title_of(record).to_string(),
            kind_look(record.kind, &p).0,
            640.,
            record_body(record, ui, at, cx),
        )
    };
    let close = |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        this.diagnostics.close_dialog();
        cx.notify();
    };
    let panel = card(&p)
        .id("diagnostics-dialog")
        .role(Role::Dialog)
        .w(size_px(width))
        .max_w(relative(0.92))
        .max_h(relative(0.88))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(icon, p.accent, 40., &p))
                .child(section_title(title).flex_1().min_w_0())
                .child(icon_button(
                    "diagnostics-close",
                    IconName::X,
                    tr.close,
                    34.,
                    p.surface,
                    Some(Box::new(cx.listener(close))),
                    ui,
                    cx,
                )),
        )
        .children(body);
    Some(crate::app::modal(
        "diagnostics-backdrop",
        panel,
        cx.listener(close),
    ))
}

/// A box with what a common event means.
fn meaning(source: &str, id: u32, at: usize, p: &Palette) -> Option<Div> {
    let text = text::meaning(source, id)?[at];
    Some(
        v_flex()
            .p_3()
            .gap_1()
            .rounded(px(R_TILE))
            .bg(p.background)
            .border_1()
            .border_color(p.border)
            .child(eyebrow(text::MEANING[at], p))
            .child(div().text_sm().child(text)),
    )
}

fn online_button(
    source: &str,
    id: u32,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let source = source.to_string();
    small_button(
        "event-online",
        text::SEARCH_ONLINE[at],
        Some(IconName::Globe),
        ButtonKind::Secondary,
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| search_online(&source, id, cx),
        ui,
        cx,
    )
}

fn copy_button(text: String, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    small_button(
        "event-copy",
        text::COPY[at],
        Some(IconName::Copy),
        ButtonKind::Secondary,
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            settings_store::set_notice(cx, text::COPIED[at], true);
        },
        ui,
        cx,
    )
}

fn scrolled(content: Div) -> AnyElement {
    crate::app::dialog_body("diagnostics-body", content.gap_4()).into_any_element()
}

fn field_line(label: Both, value: String, at: usize, p: &Palette) -> Option<Div> {
    (!value.is_empty()).then(|| {
        h_flex()
            .gap_4()
            .items_start()
            .text_sm()
            .child(
                div()
                    .w(size_px(190.))
                    .flex_shrink_0()
                    .text_color(p.dim)
                    .child(label[at]),
            )
            .child(div().flex_1().min_w_0().child(value))
    })
}

fn record_body(record: &Record, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Vec<AnyElement> {
    let p = ui.p;
    let when = time(record.time * 1000);
    let copy = format!(
        "{} · {} · {} {}\n\n{}",
        title_of(record),
        when,
        record.source,
        record.id,
        record.message
    );
    vec![
        scrolled(
            v_flex()
                .children(meaning(&record.source, record.id, at, &p))
                .child(div().text_sm().child(record.message.clone()))
                .children(field_line(
                    text::COLUMNS[0],
                    text::KINDS[record.kind as usize][at].into(),
                    at,
                    &p,
                ))
                .children(field_line(
                    text::COLUMNS[1],
                    format!("{} {}", record.source, record.id),
                    at,
                    &p,
                ))
                .children(field_line(text::WHEN, when, at, &p)),
        ),
        h_flex()
            .justify_end()
            .gap_2()
            .child(copy_button(copy, ui, at, cx))
            .child(online_button(&record.source, record.id, ui, at, cx))
            .into_any_element(),
    ]
}

fn event_body(
    app: &AflaApp,
    event: &Event,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let state = &app.diagnostics;
    let empty = EventDetail::default();
    let (detail, error) = match &state.detail {
        Some((of, Ok(detail))) if *of == place_of(event) => (detail, None),
        Some((of, Err(error))) if *of == place_of(event) => (&empty, Some(error.clone())),
        _ => (&empty, None),
    };
    let message = if event.message.is_empty() {
        text::NO_MESSAGE[at].to_string()
    } else {
        event.message.clone()
    };
    let lines = [
        (
            text::COLUMNS[0],
            text::LEVELS[level_index(event.level)][at].to_string(),
        ),
        (text::WHEN, time(event.time)),
        (text::LOG, event.log.clone()),
        (text::TASK, detail.task.clone()),
        (text::OPCODE, detail.opcode.clone()),
        (text::KEYWORDS, detail.keywords.clone()),
        (text::USER, detail.user.clone()),
        (text::COMPUTER, event.computer.clone()),
        (
            text::PROCESS,
            format!("{} · {}", event.process, event.thread),
        ),
        (text::RECORD, event.record.to_string()),
    ];
    let mut copy = format!("{} · {}\n", event.source, event.id);
    for (label, value) in lines.iter().filter(|(_, value)| !value.is_empty()) {
        copy.push_str(&format!("{}: {value}\n", label[at]));
    }
    copy.push_str(&format!("\n{message}"));
    let content = if state.xml {
        copy = detail.xml.clone();
        v_flex().child(
            div()
                .text_xs()
                .font_family(MONO)
                .child(detail.xml.replace("><", ">\n<")),
        )
    } else {
        v_flex()
            .children(meaning(&event.source, event.id, at, &p))
            .child(div().text_sm().child(message))
            .child(
                v_flex().gap_2().children(
                    lines
                        .into_iter()
                        .filter_map(|(label, value)| field_line(label, value, at, &p)),
                ),
            )
            .children(error.map(|error| body_text(error, &p)))
    };
    // The neighbors in the list as it is shown.
    let place = state
        .shown
        .iter()
        .position(|(index, _)| Some(*index) == state.open);
    let mut arrows = h_flex().gap_2().flex_1();
    for (key, icon, label, to) in [
        (
            "event-newer",
            IconName::ChevronLeft,
            text::PREVIOUS,
            place.and_then(|place| place.checked_sub(1)),
        ),
        (
            "event-older",
            IconName::ChevronRight,
            text::NEXT,
            place.map(|place| place + 1),
        ),
    ] {
        if let Some((index, _)) = to.and_then(|to| state.shown.get(to).copied()) {
            arrows = arrows.child(icon_button(
                key,
                icon,
                label[at],
                34.,
                p.surface,
                Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.diagnostics.open = Some(index);
                    cx.notify();
                }))),
                ui,
                cx,
            ));
        }
    }
    let app_handle = cx.entity().downgrade();
    vec![
        scrolled(content),
        h_flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(arrows)
            .child(segmented(
                "event-xml",
                vec![
                    (false, text::DETAILS[at].into()),
                    (true, text::XML[at].into()),
                ],
                state.xml,
                ui,
                cx,
                move |xml, cx| {
                    let _ = app_handle.update(cx, |this, cx| {
                        this.diagnostics.xml = xml;
                        cx.notify();
                    });
                },
            ))
            .child(copy_button(copy, ui, at, cx))
            .child(online_button(&event.source, event.id, ui, at, cx))
            .into_any_element(),
    ]
}

fn logs(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let words = app.diagnostics_fields.logs.read(cx).value().to_lowercase();
    let state = &mut app.diagnostics;
    let all = state.all_logs;
    let (shown, note) = match &state.logs {
        Some(Ok(logs)) => (
            logs.iter()
                .enumerate()
                .filter(|(_, log)| all || log.records.map_or(log.enabled, |records| records > 0))
                .filter(|(_, log)| {
                    let name = log.name.to_lowercase();
                    words.split_whitespace().all(|word| name.contains(word))
                })
                .map(|(index, _)| index)
                .collect(),
            None,
        ),
        Some(Err(error)) => (Vec::new(), Some(error.clone())),
        None => (Vec::new(), Some(text::READING_LOGS[at].to_string())),
    };
    let count = shown.len();
    state.logs_shown = shown;
    let row_ui = ui.clone();
    let rows = uniform_list(
        "logs-list",
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range
                .filter_map(|row| log_row(this, row, &row_ui, at, cx))
                .collect::<Vec<_>>()
        }),
    );
    vec![
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(
                search_box(
                    "logs-search",
                    &app.diagnostics_fields.logs,
                    false,
                    tr.programs_clear_search,
                    window,
                    ui,
                    cx,
                )
                .flex_1()
                .min_w(size_px(220.)),
            )
            .child(div().text_sm().child(text::ONLY_FULL[at]))
            .child(switch(
                "logs-full",
                !all,
                |this, _, cx| {
                    this.diagnostics.all_logs = !this.diagnostics.all_logs;
                    cx.notify();
                },
                ui,
                cx,
            ))
            .into_any_element(),
        v_flex()
            .h(size_px(420.))
            .children(note.map(|note| body_text(note, &p)))
            .child(fast_list("logs", rows, &app.diagnostics.logs_scroll))
            .into_any_element(),
    ]
}

fn log_row(
    app: &AflaApp,
    row: usize,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let Some(Ok(logs)) = &app.diagnostics.logs else {
        return None;
    };
    let log = logs.get(*app.diagnostics.logs_shown.get(row)?)?;
    let name = log.name.clone();
    let size = log.bytes.map(afla_core::format::bytes).unwrap_or_default();
    let records = log.records.map_or("–".to_string(), |records| {
        format!("{} {}", afla_core::format::count(records), text::FOUND[at])
    });
    Some(
        line(("log", row), &log.name, &p)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                show_source(this, Source::Log(name.clone()), cx)
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(log.name.clone()),
            )
            .when(!log.enabled, |row| {
                row.child(badge(text::OFF[at], Tone::Neutral, &p))
            })
            .child(cell(records, 140., &p))
            .child(cell(size, 80., &p))
            .into_any_element(),
    )
}

fn properties(
    log: &LogInfo,
    changed: bool,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Vec<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    let mut now = log.bytes.map(afla_core::format::bytes).unwrap_or_default();
    if let Some(records) = log.records {
        now = format!(
            "{} {} · {now}",
            afla_core::format::count(records),
            text::FOUND[at]
        );
    }
    let secret = log.name == SECURITY;
    let locked = secret || s.mode == UiMode::Base;
    let on = log.enabled;
    let mut rows = vec![
        list_row(&p)
            .child(row_text(text::SIZE_NOW[at], now, &p))
            .into_any_element(),
        list_row(&p)
            .child(row_text(
                text::LOG_ON[at],
                if log.classic {
                    text::LOG_STAYS[at]
                } else {
                    text::LOG_ON_TEXT[at]
                },
                &p,
            ))
            .children((!locked && !log.classic).then(|| {
                switch(
                    "log-on",
                    on,
                    move |this, _, cx| change_log(this, LogAction::Set(!on), cx),
                    ui,
                    cx,
                )
            }))
            .into_any_element(),
    ];
    let size = list_row(&p).flex_wrap().child(
        v_flex()
            .flex_1()
            .min_w(size_px(200.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text::MAX_SIZE[at]),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.muted)
                    .child(text::MAX_SIZE_TEXT[at]),
            ),
    );
    if locked {
        rows.push(
            size.child(afla_core::format::bytes(log.max_bytes))
                .into_any_element(),
        );
        let why = if secret {
            text::ONLY_READ[at]
        } else {
            text::PRO_ONLY[at]
        };
        rows.push(body_text(why, &p).into_any_element());
        return rows;
    }
    let app = cx.entity().downgrade();
    let mut sizes: Vec<u64> = SIZES.iter().map(|mb| mb << 20).collect();
    if !sizes.contains(&log.max_bytes) {
        sizes.push(log.max_bytes);
        sizes.sort_unstable();
    }
    rows.push(
        size.child(segmented(
            "log-size",
            sizes
                .into_iter()
                .map(|bytes| (bytes, afla_core::format::bytes(bytes).into()))
                .collect(),
            log.max_bytes,
            ui,
            cx,
            move |bytes, cx| {
                let _ = app.update(cx, |this, cx| {
                    change_log(this, LogAction::MaxBytes(bytes), cx)
                });
            },
        ))
        .into_any_element(),
    );
    rows.push(
        h_flex()
            .justify_end()
            .gap_2()
            .children(changed.then(|| {
                button(
                    "log-restore",
                    text::RESTORE[at],
                    Some(IconName::RotateCcw),
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        change_log(this, LogAction::Restore, cx)
                    }),
                    ui,
                    cx,
                )
            }))
            .child(button(
                "log-clear-ask",
                text::CLEAR[at],
                Some(IconName::Trash),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.diagnostics.clearing = true;
                    cx.notify();
                }),
                ui,
                cx,
            ))
            .into_any_element(),
    );
    rows
}

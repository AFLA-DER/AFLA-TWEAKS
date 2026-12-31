//! Power: Windows' power plans, three suggested ones, and every setting of a
//! plan. Windows lets a normal account change them, so the window does it by
//! itself. Before a change the value goes in the originals; plans the app
//! made have none: they can be deleted.

use std::collections::HashMap;

use afla_core::log::LogTag;
use afla_core::originals::{Original, Originals};
use afla_core::power::{
    self, FIRST, Group, OwnPlans, PROCESSOR_MAX, PROCESSOR_MIN, Plan, Setting, Suggested, Supply,
    Values,
};
use afla_core::settings::{ExplainLevel, Settings};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::i18n::power as text;
use crate::pages::Page;
use crate::settings_store;
use crate::switch::switch;
use crate::widgets::*;

const VALUE_COLUMN: f32 = 150.;

/// What the page read from Windows.
struct Read {
    plans: Vec<Plan>,
    /// The plan whose settings are shown.
    shown: String,
    groups: Vec<Group>,
    battery: bool,
    own: OwnPlans,
    /// The suggested plans that are no longer as the app makes them.
    changed: Vec<Suggested>,
    originals: Originals,
}

impl Read {
    fn plan(&self) -> Option<&Plan> {
        self.plans.iter().find(|plan| plan.id == self.shown)
    }

    fn setting(&self, group: &str, id: &str) -> Option<&Setting> {
        self.groups
            .iter()
            .find(|found| found.id == group)?
            .settings
            .iter()
            .find(|setting| setting.id == id)
    }

    /// The values that matter here: a PC without a battery has only one.
    fn supplies(&self) -> &'static [Supply] {
        if self.battery {
            &Supply::BOTH
        } else {
            &[Supply::PluggedIn]
        }
    }

    fn original(&self, setting: &Setting, supply: Supply) -> Option<u32> {
        let key = power::key(&self.shown, &setting.group, &setting.id, supply);
        match self.originals.get(&key)? {
            Some(Original::Number(number)) => Some(*number),
            _ => None,
        }
    }

    fn changed(&self, setting: &Setting) -> bool {
        Supply::BOTH
            .into_iter()
            .any(|supply| self.original(setting, supply).is_some())
    }
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct PowerState {
    read: Option<Result<Read, String>>,
    /// Asked to read them since the page opened.
    pub asked: bool,
    /// The plan clicked (none: the one in use).
    picked: Option<String>,
    /// The setting whose dialog is open: its group and itself.
    open: Option<(String, String)>,
    /// The plan being renamed.
    naming: Option<String>,
    /// The plan about to be deleted.
    deleting: Option<Plan>,
    busy: bool,
}

impl PowerState {
    pub fn close_dialog(&mut self) -> bool {
        self.open.take().is_some() || self.naming.take().is_some() || self.deleting.take().is_some()
    }
}

/// The page's fields: a plan's name, and a typed value for each supply.
pub struct PowerFields {
    name: Entity<InputState>,
    typed: [Entity<InputState>; 2],
}

impl PowerFields {
    pub fn new(window: &mut Window, cx: &mut Context<AflaApp>) -> (Self, Vec<Subscription>) {
        let name = cx.new(|cx| InputState::new(window, cx));
        let typed = [(); 2].map(|()| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .validate(|text, _| text.len() <= 9 && text.chars().all(|c| c.is_ascii_digit()))
            })
        });
        let mut subscriptions = vec![cx.subscribe(&name, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                rename(this, cx);
            }
        })];
        for (field, supply) in typed.iter().zip(Supply::BOTH) {
            subscriptions.push(cx.subscribe_in(
                field,
                window,
                move |this: &mut AflaApp, field, event, window, cx| {
                    if !matches!(event, InputEvent::PressEnter { .. }) {
                        return;
                    }
                    let number = field.read(cx).value().parse().ok();
                    let Some((setting, value)) = number.and_then(|number| {
                        let (group, id) = this.power.open.as_ref()?;
                        let setting = read(this)?.setting(group, id)?;
                        Some((setting.clone(), setting.typed(number)?))
                    }) else {
                        return;
                    };
                    field.update(cx, |field, cx| field.set_value("", window, cx));
                    set(this, &setting, supply, value, cx);
                },
            ));
        }
        (Self { name, typed }, subscriptions)
    }
}

fn read(app: &AflaApp) -> Option<&Read> {
    app.power.read.as_ref()?.as_ref().ok()
}

fn own_plans() -> OwnPlans {
    settings_store::read(settings_store::data_dir().map(|dir| dir.join("piani.json")))
        .map(|text| OwnPlans::from_json(&text))
        .unwrap_or_default()
}

fn save_own_plans(own: &OwnPlans) -> Result<(), String> {
    let path = settings_store::data_dir().ok_or("no data folder")?;
    settings_store::write(&path.join("piani.json"), &own.to_json())
        .map_err(|error| error.to_string())
}

/// Reads plans and settings again, off the window's thread.
pub(crate) fn reload(app: &AflaApp, cx: &mut Context<AflaApp>) {
    let picked = app.power.picked.clone();
    let task = cx.background_executor().spawn(async move {
        let plans = afla_system::power::plans()?;
        let shown = picked
            .filter(|id| plans.iter().any(|plan| &plan.id == id))
            .or_else(|| Some(plans.iter().find(|plan| plan.active)?.id.clone()))
            .ok_or("no active power plan")?;
        let mut own = own_plans();
        own.keep_only(&plans);
        own.adopt(&plans);
        let groups = afla_system::power::groups(&shown)?;
        Ok::<_, String>(Read {
            changed: changed_plans(&plans, &own, &groups)?,
            groups,
            battery: afla_system::power::has_battery(),
            originals: settings_store::originals(),
            plans,
            shown,
            own,
        })
    });
    cx.spawn(async move |this, cx| {
        let read = task.await;
        let _ = this.update(cx, |this, cx| {
            // Development builds only: AFLA_DEV_POWER=<group>/<setting> opens one.
            if this.power.read.is_none() {
                this.power.open = crate::app::dev_env("AFLA_DEV_POWER").and_then(|ids| {
                    let (group, setting) = ids.split_once('/')?;
                    Some((group.to_string(), setting.to_string()))
                });
            }
            this.power.busy = false;
            this.power.read = Some(read);
            cx.notify();
        });
    })
    .detach();
}

/// Which of the suggested plans on this PC were changed.
fn changed_plans(
    plans: &[Plan],
    own: &OwnPlans,
    groups: &[Group],
) -> Result<Vec<Suggested>, String> {
    let made = |which| (plans.iter()).find(|plan| own.made(which) == Some(plan.id.as_str()));
    let there: Vec<Plan> = Suggested::ALL
        .into_iter()
        .filter_map(made)
        .cloned()
        .collect();
    if there.is_empty() {
        return Ok(Vec::new());
    }
    let values: HashMap<_, _> = (afla_system::power::values(&there)?.into_iter())
        .map(|(plan, group, setting, now)| ((plan, group, setting), now))
        .collect();
    let settings: Vec<_> = groups.iter().flat_map(|group| &group.settings).collect();
    let changed = |which: &Suggested| {
        own.made(*which).is_some_and(|plan| {
            which.changed(&settings, |group, setting| {
                (values.get(&(plan.into(), group.into(), setting.into()))).copied()
            })
        })
    };
    Ok(Suggested::ALL.into_iter().filter(changed).collect())
}

/// Does `job` off the window's thread, tells how it went and reads again.
/// `done`: what to say; nothing for a value, whose new state is on the page.
fn change(
    app: &mut AflaApp,
    job: impl FnOnce() -> Result<(), String> + Send + 'static,
    done: Option<String>,
    log: String,
    cx: &mut Context<AflaApp>,
) {
    if !std::mem::replace(&mut app.power.busy, true) {
        in_background(job, done, log, |this, cx| reload(this, cx), cx);
    }
}

/// Does `job` off the window's thread and tells how it went: a notice with
/// `done`, or only a line of the log with none. `after` comes last.
pub(crate) fn in_background(
    job: impl FnOnce() -> Result<(), String> + Send + 'static,
    done: Option<String>,
    log: String,
    after: impl FnOnce(&mut AflaApp, &mut Context<AflaApp>) + 'static,
    cx: &mut Context<AflaApp>,
) {
    cx.notify();
    let task = cx.background_executor().spawn(async move { job() });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |this, cx| {
            match (result, done) {
                (Ok(()), Some(done)) => {
                    settings_store::set_notice_in(cx, LogTag::Windows, done, true);
                }
                (Ok(()), None) => crate::logs::info(cx, LogTag::Windows, log),
                (Err(error), _) => {
                    let text = format!("{log}: {error}");
                    settings_store::set_failure_in(cx, LogTag::Windows, text);
                }
            }
            after(this, cx);
        });
    })
    .detach();
}

/// Writes one value of the plan shown, its original saved first.
fn set(
    app: &mut AflaApp,
    setting: &Setting,
    supply: Supply,
    value: u32,
    cx: &mut Context<AflaApp>,
) {
    let Some(read) = read(app) else {
        return;
    };
    let before = setting.now[supply as usize];
    if before == value || !setting.allows(value) {
        return;
    }
    let at = crate::i18n::at(cx);
    let (plan, own) = (read.shown.clone(), read.own.owns(&read.shown));
    let log = format!(
        "{} · {} ({}): {}",
        read.plan().map_or("", |plan| plan.name.as_str()),
        setting.name,
        text::SUPPLY[supply as usize][at],
        value_text(setting, value, at)
    );
    let (group, id) = (setting.group.clone(), setting.id.clone());
    let job = move || {
        let write = || afla_system::power::set(&plan, &group, &id, supply, value);
        if own {
            return write();
        }
        let key = power::key(&plan, &group, &id, supply);
        settings_store::change_with_original(
            &key,
            Some(Original::Number(before)),
            Some(Original::Number(value)),
            write,
        )
    };
    change(app, job, None, log, cx);
}

/// Writes a value by its key in the originals.
fn write(key: &str, value: Option<&Original>) -> Result<(), String> {
    let parts: Vec<&str> = key.split('/').collect();
    let [_, plan, group, setting, supply] = parts[..] else {
        return Err(format!("{key}: not a power setting"));
    };
    let supply = Supply::BOTH.into_iter().find(|s| s.key() == supply);
    let (Some(supply), Some(Original::Number(value))) = (supply, value) else {
        return Err(format!("{key}: no original"));
    };
    afla_system::power::set(plan, group, setting, supply, *value)
}

/// Puts back one value the app changed, by its key in the originals.
pub(crate) fn undo(key: &str) -> Result<(), String> {
    let originals = settings_store::originals();
    write(key, originals.get(key).and_then(Option::as_ref))?;
    settings_store::edit_originals(|all| all.forget(key))
}

/// For a backup: the values of the plan in use, or of every plan. Gives the
/// plan in use.
pub(crate) fn keep(all: &mut Originals, every: bool) -> Option<String> {
    let mut plans = afla_system::power::plans().unwrap_or_default();
    plans.retain(|plan| every || plan.active);
    let values = afla_system::power::values(&plans).unwrap_or_default();
    for (plan, group, setting, now) in values {
        for supply in Supply::BOTH {
            let key = power::key(&plan, &group, &setting, supply);
            all.before(&key, Some(Original::Number(now[supply as usize])));
        }
    }
    let used = plans.into_iter().find(|plan| plan.active);
    used.map(|plan| plan.id)
}

pub(crate) fn is_there(plan: &str) -> bool {
    (afla_system::power::plans().into_iter().flatten()).any(|there| there.id == plan)
}

/// A value of a backup; a plan the app made has no originals.
pub(crate) fn give_back(
    key: &str,
    before: Option<Original>,
    value: Option<Original>,
) -> Result<(), String> {
    let change = || write(key, value.as_ref());
    let plan = key.split('/').nth(1).unwrap_or_default();
    if own_plans().owns(plan) {
        return change();
    }
    settings_store::change_with_original(key, before, value.clone(), change)
}

/// The names of the changed values, for the list of the Backup page; each
/// plan is read once.
#[derive(Default)]
pub(crate) struct ChangeNames(HashMap<String, (String, Vec<Setting>)>);

impl ChangeNames {
    /// The setting's name and the plan's, from the key without "power/".
    pub fn of(&mut self, rest: &str, at: usize) -> (String, String) {
        let mut parts = rest.split('/');
        let mut next = || parts.next().unwrap_or_default();
        let (plan, group, setting, supply) = (next(), next(), next(), next());
        let (name, settings) = self.0.entry(plan.to_string()).or_insert_with(|| {
            let name = (afla_system::power::plans().into_iter().flatten())
                .find(|known| known.id == plan)
                .map_or_else(|| plan.to_string(), |known| known.name);
            let groups = afla_system::power::groups(plan).unwrap_or_default();
            let settings = groups.into_iter().flat_map(|group| group.settings);
            (name, settings.collect())
        });
        let title = (settings.iter())
            .find(|known| known.group == group && known.id == setting)
            .map_or(setting, |known| known.name.as_str());
        let supply = Supply::BOTH.iter().position(|s| s.key() == supply);
        let title = match supply {
            Some(supply) => format!(
                "{title} ({})",
                crate::i18n::system_backup::SUPPLY[supply][at]
            ),
            None => title.to_string(),
        };
        (title, name.clone())
    }
}

/// Puts back the values the app changed: a whole plan, or one setting of it.
fn restore(app: &mut AflaApp, only: Option<(String, String)>, cx: &mut Context<AflaApp>) {
    let Some(read) = read(app) else {
        return;
    };
    let plan = read.shown.clone();
    let name = read
        .plan()
        .map_or_else(String::new, |plan| plan.name.clone());
    let done = format!("{}: {name}", text::DONE_RESTORE[crate::i18n::at(cx)]);
    let log = done.clone();
    let done = only.is_none().then_some(done);
    let job = move || {
        let prefix = format!("power/{plan}/");
        let mut failed = None;
        for (rest, _) in settings_store::originals().under(&prefix) {
            let mut parts = rest.split('/');
            if only.as_ref().is_some_and(|(group, id)| {
                parts.next() != Some(group.as_str()) || parts.next() != Some(id.as_str())
            }) {
                continue;
            }
            if let Err(error) = undo(&format!("{prefix}{rest}")) {
                failed = Some(error);
            }
        }
        failed.map_or(Ok(()), Err)
    };
    change(app, job, done, log, cx);
}

fn use_plan(app: &mut AflaApp, plan: &Plan, cx: &mut Context<AflaApp>) {
    let done = format!("{}: {}", text::DONE_USE[crate::i18n::at(cx)], plan.name);
    let id = plan.id.clone();
    app.power.picked = None;
    let log = done.clone();
    let job = move || afla_system::power::use_plan(&id);
    change(app, job, Some(done), log, cx);
}

/// Copies a plan as one of the app's own.
fn copy(app: &mut AflaApp, plan: &Plan, cx: &mut Context<AflaApp>) {
    let at = crate::i18n::at(cx);
    let name = format!("{} {}", plan.name, text::COPY_NAME[at]);
    let done = format!("{}: {name}", text::DONE_COPY[at]);
    let (id, log) = (plan.id.clone(), done.clone());
    let job = move || {
        let new = afla_system::power::copy(&id, &name)?;
        let mut own = own_plans();
        own.ids.push(new.clone());
        // A plan the app doesn't know as its own could not be deleted here.
        save_own_plans(&own).inspect_err(|_| {
            let _ = afla_system::power::delete(&new);
        })
    };
    change(app, job, Some(done), log, cx);
}

/// Makes a suggested plan and uses it.
fn create(app: &mut AflaApp, which: Suggested, cx: &mut Context<AflaApp>) {
    let Some(read) = read(app) else {
        return;
    };
    let at = crate::i18n::at(cx);
    let name = which.name();
    let base = read
        .plans
        .iter()
        .find(|plan| plan.id == power::BALANCED)
        .or(read.plan())
        .map_or_else(String::new, |plan| plan.id.clone());
    let done = format!("{}: {name}", text::DONE_USE[at]);
    let log = done.clone();
    app.power.picked = None;
    let job = move || {
        let new = afla_system::power::copy(&base, name)?;
        let make = || {
            afla_system::power::fill(&new, which)?;
            let mut own = own_plans();
            own.ids.push(new.clone());
            *own.suggested(which) = Some(new.clone());
            save_own_plans(&own)?;
            afla_system::power::use_plan(&new)
        };
        make().inspect_err(|_| {
            let _ = afla_system::power::delete(&new);
        })
    };
    change(app, job, Some(done), log, cx);
}

/// Gives a suggested plan its values again and uses it.
fn renew(app: &mut AflaApp, plan: &Plan, which: Suggested, cx: &mut Context<AflaApp>) {
    let done = format!("{}: {}", text::DONE_RENEW[crate::i18n::at(cx)], plan.name);
    let id = plan.id.clone();
    app.power.picked = None;
    let log = done.clone();
    let job = move || {
        afla_system::power::fill(&id, which)?;
        afla_system::power::use_plan(&id)
    };
    change(app, job, Some(done), log, cx);
}

fn rename(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let name = app.power_fields.name.read(cx).value().trim().to_string();
    if name.is_empty() {
        return;
    }
    let Some(id) = app.power.naming.take() else {
        return;
    };
    let done = format!("{}: {name}", text::DONE_NAME[crate::i18n::at(cx)]);
    let log = done.clone();
    let job = move || afla_system::power::rename(&id, &name);
    change(app, job, Some(done), log, cx);
}

fn delete(app: &mut AflaApp, plan: &Plan, cx: &mut Context<AflaApp>) {
    let done = format!("{}: {}", text::DONE_DELETE[crate::i18n::at(cx)], plan.name);
    let (id, log) = (plan.id.clone(), done.clone());
    let job = move || {
        afla_system::power::delete(&id)?;
        let mut own = own_plans();
        own.keep_only(&afla_system::power::plans()?);
        save_own_plans(&own)
    };
    change(app, job, Some(done), log, cx);
}

/// "99%", "15 min", "Never", or Windows' own words.
fn value_text(setting: &Setting, value: u32, at: usize) -> String {
    match &setting.values {
        Values::Choices(choices) => choices
            .iter()
            .find(|(choice, _)| *choice == value)
            .map_or_else(|| value.to_string(), |(_, name)| name.clone()),
        Values::Range { .. } if setting.in_seconds() => match value {
            // Ten years and more is how some plans write "never".
            0 | 315_360_000.. => text::NEVER[at].to_string(),
            1..60 => format!("{value} s"),
            _ if value.is_multiple_of(3_600) => format!("{} h", value / 3_600),
            _ => afla_core::format::duration(value.into()),
        },
        Values::Range { unit, .. } if unit.trim() == "%" => format!("{value}%"),
        Values::Range { unit, .. } => format!("{value} {unit}").trim().to_string(),
    }
}

pub fn render(app: &mut AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> AnyElement {
    if !std::mem::replace(&mut app.power.asked, true) {
        reload(app, cx);
    }
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::Power.info(s.language, s.mode);
    let mut blocks = vec![page_header(info.title, text::SUBTITLE[at], &p).into_any_element()];
    let read = match &app.power.read {
        Some(Ok(read)) => read,
        other => {
            let text = match other {
                Some(Err(error)) => error.clone(),
                _ => text::READING[at].to_string(),
            };
            blocks.push(card(&p).child(body_text(text, &p)).into_any_element());
            return page("power", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll);
        }
    };
    blocks.push(plans_card(read, ui, at, cx).into_any_element());
    blocks.push(suggested_card(read, ui, at, cx).into_any_element());
    let name = read.plan().map_or("", |plan| plan.name.as_str());
    let restore_all = read
        .originals
        .under(&format!("power/{}/", read.shown))
        .next()
        .is_some()
        .then(|| {
            button(
                "power-restore-all",
                text::RESTORE_ALL[at],
                Some(IconName::RotateCcw),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| restore(this, None, cx)),
                ui,
                cx,
            )
        });
    blocks.push(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .justify_between()
            .child(section_title(text::SETTINGS_OF[at].replace("{name}", name)))
            .children(restore_all)
            .into_any_element(),
    );
    for id in power::SECTIONS {
        let section = section_card(read, id, ui, s, cx);
        blocks.extend(section.map(IntoElement::into_any_element));
    }
    blocks.push(all_card(s, ui, at, cx).into_any_element());
    if s.power.all {
        for group in &read.groups {
            let rows: Vec<AnyElement> = group
                .settings
                .iter()
                .filter(|setting| s.power.hidden || !setting.hidden)
                .map(|setting| setting_row(read, setting, ui, s, cx))
                .collect();
            if !rows.is_empty() {
                let name = if group.name.is_empty() {
                    text::OTHER_GROUP[at]
                } else {
                    &group.name
                };
                blocks.push(
                    card(&p)
                        .gap_0()
                        .child(titles(name, read, at, &p))
                        .children(rows)
                        .into_any_element(),
                );
            }
        }
    }
    blocks.push(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .justify_between()
            .child(body_text(text::TWEAKS[at], &p))
            .child(small_button(
                "power-tweaks",
                text::OPEN_TWEAKS[at],
                Some(Page::Optimize.icon()),
                ButtonKind::Link,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.go_to(crate::search::Target::Page(Page::Optimize), cx)
                }),
                ui,
                cx,
            ))
            .into_any_element(),
    );
    page("power", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// The plans scroll in their list past this height: about two and a half, so
/// the cut row says there are more and the suggested plans stay in sight.
const PLANS_HEIGHT: f32 = 170.;

fn plans_card(read: &Read, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let panel = card(&p).child(
        headline(
            IconName::BatteryCharging,
            text::PLANS[at],
            text::PLANS_TEXT[at],
            &p,
        )
        // Its row may be further down the list.
        .children(read.plans.iter().find(|plan| plan.active).map(|plan| {
            badge(
                format!("{}: {}", text::IN_USE[at], plan.name),
                Tone::Success,
                &p,
            )
        })),
    );
    let mut rows = v_flex();
    for (index, plan) in read.plans.iter().enumerate() {
        let own = read.own.owns(&plan.id);
        let key = |what: &str| format!("plan-{what}-{index}");
        let mut actions = h_flex().flex_wrap().gap_2();
        if !plan.active {
            let used = plan.clone();
            actions = actions.child(small_button(
                key("use"),
                text::USE[at],
                Some(IconName::Check),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| use_plan(this, &used, cx)),
                ui,
                cx,
            ));
        }
        let copied = plan.clone();
        actions = actions.child(small_button(
            key("copy"),
            text::COPY[at],
            Some(IconName::Copy),
            ButtonKind::Ghost,
            cx.listener(move |this, _: &ClickEvent, _, cx| copy(this, &copied, cx)),
            ui,
            cx,
        ));
        if own {
            let named = plan.clone();
            actions = actions.child(small_button(
                key("name"),
                text::RENAME[at],
                Some(IconName::Pencil),
                ButtonKind::Ghost,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.power.naming = Some(named.id.clone());
                    this.power_fields.name.update(cx, |field, cx| {
                        field.set_value(named.name.clone(), window, cx);
                        field.focus(window, cx);
                    });
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        // Windows can't delete the one in use.
        if own && !plan.active {
            let gone = plan.clone();
            actions = actions.child(small_button(
                key("delete"),
                text::DELETE[at],
                Some(IconName::Trash),
                ButtonKind::Ghost,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.power.deleting = Some(gone.clone());
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        let picked = plan.id.clone();
        rows = rows.child(
            list_row(&p)
                .id(("power-plan", index))
                .role(Role::Button)
                .aria_label(plan.name.clone())
                .flex_wrap()
                .cursor_pointer()
                .hover(|row| row.bg(p.raised))
                .child(icon_badge(
                    IconName::BatteryCharging,
                    if plan.active { p.accent } else { p.dim },
                    36.,
                    &p,
                ))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.power.picked = Some(picked.clone());
                    reload(this, cx);
                }))
                .child(
                    row_text(plan.name.clone(), plan.description.clone(), &p).min_w(size_px(220.)),
                )
                .when(plan.active, |row| {
                    row.child(badge(text::IN_USE[at], Tone::Success, &p))
                })
                .when(own, |row| {
                    row.child(badge(text::OURS[at], Tone::Neutral, &p))
                })
                .child(actions),
        );
    }
    panel.child(crate::app::scroll_list(
        "power-plans",
        div().max_h(size_px(PLANS_HEIGHT)).child(rows),
        10.,
        cx,
    ))
}

fn suggested_card(read: &Read, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let mut grid = fitting_grid("power-suggested", 3, 270., cx).gap_4();
    for which in Suggested::ALL {
        let made = read.own.made(which);
        let plan = (read.plans.iter()).find(|plan| Some(plan.id.as_str()) == made);
        let changed = read.changed.contains(&which);
        let advised = which == Suggested::Performance;
        let battery = read
            .battery
            .then(|| &text::SUGGESTED_BATTERY[which as usize]);
        let action = match plan {
            Some(plan) if plan.active => {
                badge(text::IN_USE[at], Tone::Success, &p).into_any_element()
            }
            plan => {
                let plan = plan.cloned();
                button(
                    format!("power-suggested-{}", which as usize),
                    if plan.is_some() {
                        text::USE[at]
                    } else {
                        text::CREATE[at]
                    },
                    Some(IconName::Check),
                    if advised {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    },
                    cx.listener(move |this, _: &ClickEvent, _, cx| match &plan {
                        Some(plan) => use_plan(this, plan, cx),
                        None => create(this, which, cx),
                    }),
                    ui,
                    cx,
                )
            }
        };
        // Changed since the app made it: used as it is, or as it was.
        let renews = plan.filter(|_| changed).map(|plan| {
            let words = match plan.active {
                true => text::RENEW[at],
                false => text::RENEW_AND_USE[at],
            };
            let plan = plan.clone();
            button(
                format!("power-renew-{}", which as usize),
                words,
                Some(IconName::RotateCcw),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| renew(this, &plan, which, cx)),
                ui,
                cx,
            )
        });
        let icon = match which {
            Suggested::Performance => IconName::Flame,
            Suggested::Balanced => IconName::Gauge,
            Suggested::Eco => IconName::BatteryCharging,
        };
        grid = grid.child(
            v_flex()
                .p_4()
                .gap_3()
                .rounded(px(R_TILE))
                .bg(p.background)
                .border_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(icon_badge(icon, p.accent, 36., &p))
                        .child(
                            h_flex()
                                .gap_2()
                                .when(changed, |row| {
                                    row.child(badge(text::PLAN_CHANGED[at], Tone::Neutral, &p))
                                })
                                .when(advised, |row| {
                                    row.child(badge(text::ADVISED[at], Tone::Accent, &p))
                                }),
                        ),
                )
                .child(
                    v_flex()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(which.name()))
                        .child(body_text(text::SUGGESTED_FOR[which as usize][at], &p)),
                )
                .children(
                    text::SUGGESTED_FACTS[which as usize]
                        .iter()
                        .chain(battery)
                        .map(|fact| feature_line(fact[at], &p)),
                )
                .child(
                    (h_flex().mt_auto().flex_wrap().gap_2().items_center())
                        .child(action)
                        .children(renews),
                ),
        );
    }
    card(&p)
        .child(headline(
            IconName::Lightbulb,
            text::SUGGESTED[at],
            text::SUGGESTED_TEXT[at],
            &p,
        ))
        .child(grid)
}

/// What a setting does, as the user chose to have things explained: the app's
/// own words, or Windows' with where the value is kept. Empty when neither has
/// any.
fn explained(setting: &Setting, s: Settings) -> String {
    let ours = text::about(&setting.id).map(|words| words.map(|words| words[s.language as usize]));
    let of_windows = setting.description.as_str();
    let [simple, normal] = ours.unwrap_or([of_windows; 2]);
    if s.explain != ExplainLevel::Technical {
        return s.explain.pick([simple, normal, normal]).to_string();
    }
    let range = match &setting.values {
        Values::Range { min, max, unit, .. } => format!(" · {min}–{max} {unit}"),
        Values::Choices(_) => String::new(),
    };
    let mut said = match of_windows {
        "" => normal.to_string(),
        words => words.to_string(),
    };
    if !said.is_empty() {
        said.push('\n');
    }
    said + &format!(r"{}\{}{range}", setting.group, setting.id)
}

/// The same as a line under a setting's name.
fn explained_line(setting: &Setting, s: Settings, p: &crate::theme::Palette) -> Option<Div> {
    let said = explained(setting, s);
    let line = || div().text_xs().text_color(p.muted).child(said.clone());
    (!said.is_empty()).then(line)
}

/// A group of the plan: its settings, each with its values one click away.
fn section_card(
    read: &Read,
    id: &str,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let at = s.language as usize;
    let group = read.groups.iter().find(|group| group.id == id)?;
    let shown =
        |setting: &&Setting| (FIRST.iter()).any(|(_, id)| *id == setting.id) || !setting.hidden;
    let mut settings: Vec<&Setting> = group.settings.iter().filter(shown).collect();
    // The processor's highest and lowest level come before the rest.
    settings.sort_by_key(|setting| {
        let levels = [PROCESSOR_MAX, PROCESSOR_MIN];
        (levels.iter().position(|id| *id == setting.id)).unwrap_or(levels.len())
    });
    if settings.is_empty() {
        return None;
    }
    let icon = match id {
        power::PROCESSOR => IconName::Cpu,
        power::SCREEN => IconName::Monitor,
        power::DISK => IconName::HardDrive,
        power::SLEEP => IconName::Moon,
        power::PCIE => IconName::CircuitBoard,
        power::USB => IconName::Usb,
        power::GRAPHICS => IconName::Gpu,
        power::WIFI => IconName::Wifi,
        power::BUTTONS => IconName::Power,
        power::BATTERY => IconName::BatteryMedium,
        _ => IconName::Leaf,
    };
    let [name, note] = text::section(id).map(|words| words[at]);
    let mut panel = card(&p).child(headline(icon, name, note, &p));
    for setting in settings {
        let ids = (setting.group.clone(), setting.id.clone());
        let words = v_flex()
            .id(id2("section", &setting.id))
            .role(Role::Button)
            .aria_label(setting.name.clone())
            .flex_1()
            .min_w(size_px(220.))
            .gap_1()
            .cursor_pointer()
            .hover(|row| row.text_color(p.accent_text))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.power.open = Some(ids.clone());
                cx.notify();
            }))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(setting.name.clone()),
                    )
                    .when(read.changed(setting), |row| {
                        row.child(badge(text::CHANGED[at], Tone::Accent, &p))
                    }),
            )
            .children(explained_line(setting, s, &p));
        let mut row = h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .pt_3()
            .border_t_1()
            .border_color(p.border)
            .child(words);
        for supply in read.supplies() {
            let now = setting.now[*supply as usize];
            let options = (setting.offered().into_iter())
                .map(|value| (value, value_text(setting, value, at).into(), None))
                .collect();
            let (own, supply) = (setting.clone(), *supply);
            let picker = dropdown(
                format!("power-{}-{}", supply.key(), setting.id),
                value_text(setting, now, at),
                options,
                Some(now),
                ui,
                cx,
                move |this: &mut AflaApp, value, _, cx| set(this, &own, supply, value, cx),
            );
            row = row.child(
                v_flex()
                    .min_w(size_px(150.))
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.dim)
                            .child(text::SUPPLY[supply as usize][at]),
                    )
                    .child(h_flex().child(picker)),
            );
        }
        panel = panel.child(row);
    }
    Some(panel)
}

/// A card's title over the names of the value columns.
fn titles(name: &str, read: &Read, at: usize, p: &crate::theme::Palette) -> Div {
    h_flex()
        .pb_3()
        .gap_3()
        .items_center()
        .child(section_title(name.to_string()).flex_1())
        .children(read.supplies().iter().map(|supply| {
            div()
                .w(size_px(VALUE_COLUMN))
                .flex_shrink_0()
                .text_xs()
                .text_color(p.dim)
                .child(text::SUPPLY[*supply as usize][at])
        }))
}

/// A setting with its values; a click opens it.
fn setting_row(
    read: &Read,
    setting: &Setting,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let ids = (setting.group.clone(), setting.id.clone());
    h_flex()
        .id(id2("all", &setting.id))
        .role(Role::Button)
        .aria_label(setting.name.clone())
        .w_full()
        .py_2p5()
        .gap_3()
        .items_center()
        .border_t_1()
        .border_color(p.border)
        .cursor_pointer()
        .hover(|row| row.bg(p.raised))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.power.open = Some(ids.clone());
            cx.notify();
        }))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .child(setting.name.clone()),
                        )
                        .when(setting.hidden, |row| {
                            row.child(badge(text::HIDDEN_BADGE[at], Tone::Neutral, &p))
                        })
                        .when(read.changed(setting), |row| {
                            row.child(badge(text::CHANGED[at], Tone::Accent, &p))
                        }),
                )
                .children(explained_line(setting, s, &p)),
        )
        .children(read.supplies().iter().map(|supply| {
            div()
                .w(size_px(VALUE_COLUMN))
                .flex_shrink_0()
                .truncate()
                .text_sm()
                .text_color(p.muted)
                .child(value_text(setting, setting.now[*supply as usize], at))
        }))
        .into_any_element()
}

/// Whether every setting shows, those Windows hides included.
fn all_card(s: Settings, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let line = |title: &'static str, text: &'static str, control: AnyElement| {
        h_flex()
            .gap_4()
            .items_center()
            .child(row_text(title, text, &p))
            .child(control)
    };
    let all = switch(
        "power-all",
        s.power.all,
        |_, _, cx| settings_store::save_view(cx, |s| s.power.all = !s.power.all),
        ui,
        cx,
    )
    .into_any_element();
    let hidden = s.power.all.then(|| {
        switch(
            "power-hidden",
            s.power.hidden,
            |_, _, cx| settings_store::save_view(cx, |s| s.power.hidden = !s.power.hidden),
            ui,
            cx,
        )
        .into_any_element()
    });
    card(&p)
        .child(line(text::ALL[at], text::ALL_TEXT[at], all))
        .children(hidden.map(|hidden| line(text::HIDDEN[at], "", hidden)))
}

/// The open setting, or the plan being renamed.
pub fn dialog(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    if let Some(plan) = &app.power.deleting {
        let text = text::DELETE_TEXT[at].replace("{name}", &plan.name);
        return Some(crate::app::ask(
            crate::app::Question {
                id: "power-delete",
                icon: IconName::Trash,
                title: text::DELETE_TITLE[at].into(),
                yes: text::DELETE[at].into(),
                kind: ButtonKind::Danger,
            },
            body_text(text, &p),
            |this| this.power.deleting = None,
            |this, cx| {
                if let Some(plan) = this.power.deleting.take() {
                    delete(this, &plan, cx);
                }
            },
            ui,
            tr,
            cx,
        ));
    }
    let close = |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        this.power.close_dialog();
        cx.notify();
    };
    let head = |title: SharedString, icon: IconName, cx: &mut Context<AflaApp>| {
        h_flex()
            .gap_3()
            .items_center()
            .child(icon_badge(icon, p.accent, 40., &p))
            .child(section_title(title).flex_1().min_w_0())
            .child(icon_button(
                "power-close",
                IconName::X,
                tr.close,
                34.,
                p.surface,
                Some(Box::new(cx.listener(close))),
                ui,
                cx,
            ))
    };
    let panel = card(&p)
        .id("power-dialog")
        .role(Role::Dialog)
        .w(size_px(620.))
        .max_w(relative(0.92))
        .max_h(relative(0.88))
        .occlude()
        .gap_4();
    let panel = if app.power.naming.is_some() {
        panel
            .child(head(text::RENAME[at].into(), IconName::Pencil, cx))
            .child(text_field(
                text::NAME[at],
                &app.power_fields.name,
                window,
                &p,
                cx,
            ))
            .child(h_flex().justify_end().child(button(
                "power-name-save",
                text::SAVE[at],
                Some(IconName::Check),
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| rename(this, cx)),
                ui,
                cx,
            )))
    } else {
        let read = read(app)?;
        let (group, id) = app.power.open.as_ref()?;
        let setting = read.setting(group, id)?;
        let mut said = explained(setting, s);
        if said.is_empty() {
            said = text::NO_DESCRIPTION[at].to_string();
        }
        let mut body = v_flex().gap_4().child(body_text(said, &p));
        for supply in read.supplies().iter().copied() {
            let now = setting.now[supply as usize];
            let mut choices = h_flex().flex_wrap().gap_2();
            for value in setting.offered() {
                let of = setting.clone();
                choices = choices.child(small_button(
                    format!("power-value-{}-{value}", supply.key()),
                    value_text(setting, value, at),
                    None,
                    ButtonKind::Choice(value == now),
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        set(this, &of, supply, value, cx)
                    }),
                    ui,
                    cx,
                ));
            }
            let typed = matches!(setting.values, Values::Range { .. }).then(|| {
                let label = if setting.in_seconds() {
                    text::TYPED_MINUTES[at]
                } else {
                    text::TYPED[at]
                };
                v_flex()
                    .gap_1()
                    .w(size_px(260.))
                    .child(text_field(
                        label,
                        &app.power_fields.typed[supply as usize],
                        window,
                        &p,
                        cx,
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.dim)
                            .child(text::TYPED_HINT[at]),
                    )
            });
            let before = read.original(setting, supply).map(|before| {
                div().text_sm().text_color(p.muted).child(format!(
                    "{} {}",
                    text::BEFORE[at],
                    value_text(setting, before, at)
                ))
            });
            body = body.child(
                v_flex()
                    .gap_2()
                    .child(eyebrow(text::SUPPLY[supply as usize][at], &p))
                    .child(choices)
                    .children(typed)
                    .children(before),
            );
        }
        let back = read.changed(setting).then(|| {
            let ids = (group.clone(), id.clone());
            h_flex().justify_end().child(button(
                "power-restore",
                text::RESTORE[at],
                Some(IconName::RotateCcw),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    restore(this, Some(ids.clone()), cx)
                }),
                ui,
                cx,
            ))
        });
        panel
            .child(head(setting.name.clone().into(), Page::Power.icon(), cx))
            .child(crate::app::dialog_body("power-body", body))
            .children(back)
    };
    Some(crate::app::modal(
        "power-backdrop",
        panel,
        cx.listener(close),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_the_cards_show_is_explained_in_easy_words() {
        use super::{ExplainLevel, FIRST, Setting, Settings, Values, explained};
        for (group, id) in FIRST {
            assert!(super::text::about(id).is_some(), "{id}");
            let setting = Setting {
                group: group.into(),
                id: id.into(),
                name: String::new(),
                description: "Windows".into(),
                hidden: false,
                values: Values::Choices(Vec::new()),
                now: [0; 2],
            };
            let said = |explain| {
                let s = Settings {
                    explain,
                    ..Default::default()
                };
                explained(&setting, s)
            };
            assert_ne!(said(ExplainLevel::Simple), said(ExplainLevel::Normal));
            assert!(!said(ExplainLevel::Normal).contains("Windows\n"));
            assert_eq!(
                said(ExplainLevel::Technical),
                format!("Windows\n{group}\\{id}")
            );
        }
    }

    use afla_core::power::{Setting, Values};

    use super::value_text;

    #[test]
    fn values_read_in_words() {
        let mut setting = Setting {
            group: String::new(),
            id: String::new(),
            name: String::new(),
            description: String::new(),
            hidden: false,
            values: Values::Range {
                min: 0,
                max: u32::MAX,
                step: 1,
                unit: "Secondi".into(),
            },
            now: [0, 0],
        };
        assert_eq!(value_text(&setting, 0, 0), "Mai");
        assert_eq!(value_text(&setting, 30, 0), "30 s");
        assert_eq!(value_text(&setting, 900, 1), "15 min");
        assert_eq!(value_text(&setting, 7_200, 1), "2 h");
        setting.values = Values::Range {
            min: 0,
            max: 100,
            step: 1,
            unit: "%".into(),
        };
        assert_eq!(value_text(&setting, 99, 0), "99%");
        setting.values = Values::Choices(vec![(0, "Nessuna azione".into()), (1, "Sleep".into())]);
        assert_eq!(value_text(&setting, 0, 0), "Nessuna azione");
        assert_eq!(value_text(&setting, 9, 0), "9");
    }
}

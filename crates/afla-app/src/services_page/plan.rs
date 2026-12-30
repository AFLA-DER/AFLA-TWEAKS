//! "Tailored services" (Pro): first what the user does with the PC, then the
//! list of what changes, seen before anything is done. The resident changes
//! one service at a time, with the same requests as the rest of the page.

use afla_core::service_plan::{Facts, Left, Row, Saved, State, Use, of_apps, plan};
use afla_core::startup::StartupEntry;

use super::*;
use crate::i18n::{Both, service_plan as text};
use crate::theme::Palette;

/// The window's state; it is open when there is one.
pub(super) struct Window {
    /// None while they are read.
    facts: Option<Facts>,
    /// The programs of the Startup page, without Windows' own: many apps
    /// start from there and have no service.
    startup: Vec<StartupEntry>,
    saved: Saved,
    /// The second step: what changes.
    changes: bool,
    /// How many are done, of how many.
    progress: Option<(usize, usize)>,
}

pub(super) fn open(app: &mut AflaApp, changes: bool, cx: &mut Context<AflaApp>) {
    app.services.plan = Some(Window {
        facts: None,
        startup: Vec::new(),
        saved: settings_store::service_plan(),
        changes,
        progress: None,
    });
    cx.notify();
    let task = cx.background_executor().spawn(async {
        let mut startup = afla_system::startup::list();
        startup.retain(|entry| !entry.windows);
        startup.sort_by_key(|entry| entry.title.to_lowercase());
        (afla_system::services::plan_facts(), startup)
    });
    cx.spawn(async move |this, cx| {
        let (facts, startup) = task.await;
        let _ = this.update(cx, |this, cx| {
            if let Some(window) = &mut this.services.plan {
                window.facts = Some(facts);
                window.startup = startup;
                cx.notify();
            }
        });
    })
    .detach();
}

/// Development builds only: three that were already changed from here, with
/// the same names in the test folder's `service-plan.json`, and two of apps.
pub(super) fn made_up(list: &mut Vec<Service>, originals: &mut HashMap<String, StartKind>) {
    for (name, folder) in [
        ("Wallpaper Engine Service", "wallpaper_engine"),
        ("Launcher Update Service", "Launcher"),
    ] {
        list.push(Service {
            name: name.into(),
            title: name.into(),
            description: String::new(),
            start: StartKind::Automatic,
            running: true,
            windows: false,
            company: folder.into(),
            command: format!(r"C:\Program Files\{folder}\service.exe"),
            account: String::new(),
            needs: Vec::new(),
        });
    }
    for service in list {
        let start = match service.name.as_str() {
            "MapsBroker" => StartKind::Disabled,
            "InventorySvc" | "StorSvc" => StartKind::Manual,
            _ => continue,
        };
        service.start = start;
        originals.insert(service.name.clone(), StartKind::Delayed);
    }
}

/// The user changed it on the page: from now on it is their own choice.
pub(crate) fn forget(name: &str) {
    let mut saved = settings_store::service_plan();
    if saved.set.remove(&name.to_lowercase()).is_some() {
        settings_store::save_service_plan(&saved);
    }
}

/// Changes what the user chose in the window and keeps it.
fn edit(app: &mut AflaApp, cx: &mut Context<AflaApp>, change: impl FnOnce(&mut Saved)) {
    if let Some(window) = &mut app.services.plan {
        change(&mut window.saved);
        settings_store::save_service_plan(&window.saved);
        cx.notify();
    }
}

fn flip(saved: &mut Saved, name: String) {
    if !saved.flipped.remove(&name) {
        saved.flipped.insert(name);
    }
}

/// One to change: its name, its title, and the new start or its original.
type Job = (String, String, Option<StartKind>);

/// The programs to turn on or off, and whether each is ticked.
fn starts(window: &Window) -> Vec<(&StartupEntry, bool, bool)> {
    (window.startup.iter())
        .filter_map(|entry| {
            let key = entry.key();
            let on = *window.saved.startup.get(&key)?;
            (on != entry.enabled).then(|| (entry, on, !window.saved.flipped.contains(&key)))
        })
        .collect()
}

/// Changes them one after the other, the programs that start with the PC
/// first. The restore point is the day's, so only the first may make it.
fn change(
    app: &mut AflaApp,
    starts: Vec<(StartupEntry, bool)>,
    jobs: Vec<Job>,
    back: bool,
    cx: &mut Context<AflaApp>,
) {
    if jobs.is_empty() && starts.is_empty() || app.services.busy {
        return;
    }
    if settings_store::settings(cx).backups.before_changes {
        settings_store::auto_backup(cx);
    }
    app.services.busy = true;
    cx.notify();
    cx.spawn(async move |this, cx| {
        let first = starts.len();
        let all = first + jobs.len();
        let (mut done, mut failed) = (0, Vec::new());
        let mut no_point = false;
        let step = |this: &mut AflaApp, at: usize, cx: &mut Context<AflaApp>| {
            if let Some(window) = &mut this.services.plan {
                window.progress = Some((at + 1, all));
            }
            cx.notify();
        };
        for (at, (entry, on)) in starts.into_iter().enumerate() {
            let job = this.update(cx, |this, cx| {
                step(this, at, cx);
                crate::startup_page::write(&entry, on, cx)
            });
            let Ok(job) = job else { return };
            if let Err(error) = job.await {
                failed.push((entry.title, error));
                continue;
            }
            done += 1;
            let key = entry.key();
            let mut saved = settings_store::service_plan();
            saved.startup.remove(&key);
            settings_store::save_service_plan(&saved);
            let _ = this.update(cx, |this, _| {
                if let Some(window) = &mut this.services.plan {
                    window.saved.startup.remove(&key);
                    let mut all = window.startup.iter_mut();
                    if let Some(entry) = all.find(|entry| entry.key() == key) {
                        entry.enabled = on;
                    }
                }
            });
        }
        for (at, (name, title, start)) in jobs.into_iter().enumerate() {
            let job = this.update(cx, |this, cx| {
                step(this, first + at, cx);
                let what = text::TITLE[crate::i18n::at(cx)];
                crate::resident_link::service_start(cx, &name, what, start)
            });
            let Ok(job) = job else { return };
            match job.answer.await.unwrap_or(Err(TweakError::NoResident)) {
                Ok(reply) => {
                    done += 1;
                    no_point |= reply["restore_point"].as_bool() == Some(false);
                    // At once, and also with the window closed: the app may
                    // be closed before the last one.
                    let mut saved = settings_store::service_plan();
                    let name = name.to_lowercase();
                    match start {
                        Some(start) => saved.set.insert(name, start),
                        None => saved.set.remove(&name),
                    };
                    settings_store::save_service_plan(&saved);
                    let _ = this.update(cx, |this, _| {
                        if let Some(window) = &mut this.services.plan {
                            window.saved.set = saved.set;
                        }
                    });
                }
                Err(error) => {
                    // The others would find nobody either.
                    let stop = matches!(error, TweakError::NoResident | TweakError::Busy);
                    failed.push((title, error));
                    if stop {
                        break;
                    }
                }
            }
        }
        let _ = this.update(cx, |this, cx| {
            this.services.busy = false;
            if let Some(window) = &mut this.services.plan {
                window.progress = None;
            }
            let at = crate::i18n::at(cx);
            let said = if back { text::BACK[at] } else { text::SET[at] };
            let mut said = format!("{said}: {done}");
            if no_point {
                said.push_str(&format!(" ({})", tools(cx).services.no_point));
            }
            if failed.is_empty() {
                settings_store::set_notice_in(cx, LogTag::Windows, said, true);
            } else {
                let failed: Vec<String> = failed
                    .into_iter()
                    .map(|(title, error)| {
                        format!("{title} ({})", crate::resident_link::error_text(cx, error))
                    })
                    .collect();
                let said = format!("{said}. {}: {}", text::FAILED[at], failed.join(", "));
                settings_store::set_failure_in(cx, LogTag::Windows, said);
            }
            reload(cx);
            crate::startup_page::reload(this, cx);
        });
    })
    .detach();
}

pub(super) fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let window = app.services.plan.as_ref()?;
    let p = ui.p;
    let at = s.language as usize;
    let read = app.services.list.as_deref().zip(window.facts.as_ref());
    let (body, actions) = match read {
        None => (
            vec![body_text(tools(cx).services.reading, &p).into_any_element()],
            Vec::new(),
        ),
        Some((list, facts)) if !window.changes => {
            let apps = of_apps(list, &app.services.originals, facts, &window.saved);
            questions(window, facts, &apps, ui, &s, cx)
        }
        Some((list, facts)) => {
            let rows = plan(list, &app.services.originals, facts, &window.saved);
            changes(app, window, &rows, ui, at, cx)
        }
    };
    let close = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        this.services.plan = None;
        cx.notify();
    };
    let panel = card(&p)
        .id("service-plan-dialog")
        .role(Role::Dialog)
        // The questions fit without scrolling, in three columns.
        .w(size_px(if window.changes { 860. } else { 1080. }))
        .max_w(relative(0.92))
        .max_h(relative(0.88))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Cog, p.accent, 40., &p))
                .child(section_title(text::TITLE[at]).flex_1().min_w_0())
                .child(icon_button(
                    "service-plan-close",
                    IconName::X,
                    tr.close,
                    34.,
                    p.surface,
                    Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        close(this, cx)
                    }))),
                    ui,
                    cx,
                )),
        )
        .child(
            crate::app::scroll_list(
                // Each step starts from its top.
                match window.changes {
                    true => "service-plan-changes",
                    false => "service-plan-questions",
                },
                v_flex().flex_1().min_h_0().gap_4().children(body),
                12.,
                cx,
            )
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col(),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .items_center()
                .children(actions),
        );
    Some(crate::app::modal(
        "service-plan-backdrop",
        panel,
        cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
    ))
}

type Parts = (Vec<AnyElement>, Vec<AnyElement>);

/// The first step: what the user does with the PC.
fn questions(
    window: &Window,
    facts: &Facts,
    apps: &[&Service],
    ui: &Ui,
    s: &Settings,
    cx: &mut Context<AflaApp>,
) -> Parts {
    let p = ui.p;
    let at = s.language as usize;
    let tiles = Use::ALL.into_iter().enumerate().map(|(place, use_)| {
        let on = facts.wants(&window.saved, use_);
        let [name, about] = text::question(use_);
        tile(line(name[at].into(), about[at].into(), &p), &p)
            .id(("service-use", place))
            .role(Role::CheckBox)
            .aria_label(name[at])
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                edit(this, cx, |saved| {
                    saved.uses.insert(use_, !on);
                })
            }))
            .children((use_ == Use::Virtual).then(|| {
                small_button(
                    "service-plan-linux",
                    "Linux",
                    Some(IconName::ArrowRight),
                    ButtonKind::Ghost,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.services.plan = None;
                        this.navigate(Page::Linux, cx);
                    }),
                    ui,
                    cx,
                )
            }))
            .child(check_box(on, &p))
    });
    let grid = || h_flex().flex_wrap().gap_x_4().gap_y_1();
    // Keep the last row in its columns.
    let rest = || (0..2).map(|_| div().px_2().w(size_px(TILE)).flex_grow(1.));
    let mut body = vec![body_text(s.explain.pick(text::ASK)[at], &p).into_any_element()];
    let uses = grid().children(tiles).children(rest());
    let any = !apps.is_empty() || !window.startup.is_empty();
    if any {
        let programs = window.startup.iter().map(|entry| {
            let key = entry.key();
            let on = (window.saved.startup.get(&key).copied()).unwrap_or(entry.enabled);
            let was = entry.enabled;
            let about = entry.command.clone().into();
            tile(line(entry.title.clone().into(), about, &p), &p)
                .id(SharedString::from(format!("service-start-{key}")))
                .role(Role::CheckBox)
                .aria_label(entry.title.clone())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    edit(this, cx, |saved| {
                        saved.flipped.remove(&key);
                        match !on == was {
                            true => saved.startup.remove(&key),
                            false => saved.startup.insert(key.clone(), !on),
                        };
                    })
                }))
                .child(check_box(on, &p))
        });
        let programs: Vec<_> = programs.collect();
        let tiles = apps.iter().map(|service| {
            let on = facts.starts(&window.saved, service);
            let name = service.name.to_lowercase();
            tile(described(service, at, &p), &p)
                .id(SharedString::from(format!("service-app-{name}")))
                .role(Role::CheckBox)
                .aria_label(service.title.clone())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    edit(this, cx, |saved| {
                        // The change it makes comes with its tick.
                        saved.flipped.remove(&name);
                        saved.apps.insert(name.clone(), !on);
                    })
                }))
                .child(check_box(on, &p))
        });
        body.push(
            v_flex()
                .gap_1()
                .child(eyebrow(text::APPS[at], &p))
                .child(body_text(text::APPS_NOTE[at], &p).text_xs())
                .child(grid().children(programs).children(tiles).children(rest()))
                .into_any_element(),
        );
    }
    body.push(
        v_flex()
            .gap_1()
            // Alone, the questions need no name.
            .when(any, |part| part.child(eyebrow(text::USES[at], &p)))
            .child(uses)
            .into_any_element(),
    );
    body.push(
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(
                body_text(text::DEFENDER[at], &p)
                    .text_xs()
                    .flex_1()
                    .min_w(size_px(300.)),
            )
            .child(small_button(
                "service-plan-security",
                text::OPEN_SECURITY[at],
                Some(IconName::ShieldCheck),
                ButtonKind::Secondary,
                |_: &ClickEvent, _, cx| cx.open_url("windowsdefender:"),
                ui,
                cx,
            ))
            .into_any_element(),
    );
    let next = step_button("service-plan-next", text::NEXT[at], true, ui, cx);
    (body, vec![next])
}

/// Width of a question; three stand side by side.
const TILE: f32 = 320.;

/// A line of the questions' grid, to tick.
fn tile(line: Div, p: &Palette) -> Div {
    let over = p.raised;
    line.w(size_px(TILE))
        .flex_grow(1.)
        .cursor_pointer()
        .hover(move |tile| tile.bg(over))
}

/// Goes to one of the two steps.
fn step_button(
    id: &'static str,
    label: &'static str,
    changes: bool,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let (icon, kind) = match changes {
        true => (IconName::ArrowRight, ButtonKind::Primary),
        false => (IconName::ArrowLeft, ButtonKind::Ghost),
    };
    button(
        id,
        label,
        Some(icon),
        kind,
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            if let Some(window) = &mut this.services.plan {
                window.changes = changes;
                cx.notify();
            }
        }),
        ui,
        cx,
    )
    .into_any_element()
}

/// The second step: what changes, what was changed, what stays and why.
fn changes(
    app: &AflaApp,
    window: &Window,
    rows: &[Row],
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Parts {
    let p = ui.p;
    let mut body = Vec::new();
    let groups: [(Both, StartKind, bool); 4] = [
        (text::DISABLE, StartKind::Disabled, true),
        (text::MANUAL, StartKind::Manual, true),
        (text::AUTOMATIC, StartKind::Automatic, true),
        (text::OTHERS, StartKind::Manual, false),
    ];
    let group_of = |row: &Row| {
        let State::Change(kind) = row.state else {
            return None;
        };
        // What Windows starts later is automatic too, and an app's service
        // that is disabled goes with the use it belongs to.
        let kind = match kind {
            StartKind::Delayed => StartKind::Automatic,
            kind => kind,
        };
        let windows = row.service.windows || kind != StartKind::Manual;
        groups
            .iter()
            .position(|group| (group.1, group.2) == (kind, windows))
    };
    for (place, (name, _, windows)) in groups.into_iter().enumerate() {
        let some: Vec<&Row> = rows
            .iter()
            .filter(|row| group_of(row) == Some(place))
            .collect();
        if !some.is_empty() {
            body.push(change_group(place, name, !windows, &some, ui, at, cx));
        }
    }
    let programs = starts(window);
    if !programs.is_empty() {
        let lines = programs.iter().map(|&(entry, on, picked)| {
            let key = entry.key();
            let about = if on { text::STARTS } else { text::STAYS };
            line(entry.title.clone().into(), about[at].into(), &p)
                .w_full()
                .id(SharedString::from(format!("service-plan-{key}")))
                .role(Role::CheckBox)
                .aria_label(entry.title.clone())
                .cursor_pointer()
                .hover(|line| line.bg(p.raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    edit(this, cx, |saved| flip(saved, key.clone()))
                }))
                .child(check_box(picked, &p))
        });
        let name = format!("{} ({})", text::PROGRAMS[at], programs.len());
        let group = v_flex()
            .gap_1()
            .child(eyebrow(&name, &p))
            .children(lines.collect::<Vec<_>>());
        body.insert(0, group.into_any_element());
    }
    let nothing = body.is_empty();
    let done: Vec<&Row> = rows.iter().filter(|row| row.state == State::Done).collect();
    if !done.is_empty() {
        let lines = done.iter().map(|row| {
            let service = row.service;
            let one = (service.name.clone(), service.title.clone(), None);
            described(service, at, &p)
                .child(badge(
                    tools(cx).services.starts[service.start as usize],
                    Tone::Accent,
                    &p,
                ))
                .when(!app.services.busy, |line| {
                    line.child(small_button(
                        format!("service-plan-back-{}", service.name),
                        text::RESTORE[at],
                        Some(IconName::RotateCcw),
                        ButtonKind::Ghost,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            change(this, Vec::new(), vec![one.clone()], true, cx)
                        }),
                        ui,
                        cx,
                    ))
                })
        });
        let lines: Vec<_> = lines.collect();
        body.push(
            v_flex()
                .gap_1()
                .child(eyebrow(text::DONE[at], &p))
                .children(lines)
                .into_any_element(),
        );
    }
    if nothing {
        body.insert(0, body_text(text::NOTHING[at], &p).into_any_element());
    }
    let left = rows.iter().filter_map(|row| match &row.state {
        State::Left(why) => Some((row.service, why)),
        _ => None,
    });
    let left: Vec<_> = left
        .map(|(service, why)| {
            let mut said = text::left(why)[at].to_string();
            if let Left::Needed(by) = why {
                said = format!("{said} {by}");
            }
            h_flex()
                .px_2()
                .py_1()
                .gap_3()
                .text_xs()
                .text_color(p.muted)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(service.title.clone()),
                )
                .child(div().flex_shrink_0().child(said))
        })
        .collect();
    if !left.is_empty() {
        body.push(
            v_flex()
                .gap_1()
                .child(eyebrow(text::LEFT[at], &p))
                .children(left)
                .into_any_element(),
        );
    }
    body.push(body_text(text::UNDO[at], &p).text_xs().into_any_element());

    if app.services.busy {
        let (now, all) = window.progress.unwrap_or((1, 1));
        let said = text::WORKING[at]
            .replace("{at}", &now.to_string())
            .replace("{all}", &all.to_string());
        return (body, vec![body_text(said, &p).into_any_element()]);
    }
    let count = |label: Both, count: usize| label[at].replace("{count}", &count.to_string());
    let mut actions = vec![step_button(
        "service-plan-previous",
        text::PREVIOUS[at],
        false,
        ui,
        cx,
    )];
    let back: Vec<Job> = done
        .iter()
        .map(|row| (row.service.name.clone(), row.service.title.clone(), None))
        .collect();
    if !back.is_empty() {
        actions.push(
            button(
                "service-plan-restore",
                count(text::RESTORE_ALL, back.len()),
                Some(IconName::RotateCcw),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    change(this, Vec::new(), back.clone(), true, cx)
                }),
                ui,
                cx,
            )
            .into_any_element(),
        );
    }
    let set: Vec<Job> = rows
        .iter()
        .filter(|row| row.picked)
        .filter_map(|row| match row.state {
            // Back to how it was: the original is put back, and forgotten.
            State::Change(kind) => Some((
                row.service.name.clone(),
                row.service.title.clone(),
                Some(kind)
                    .filter(|kind| app.services.originals.get(&row.service.name) != Some(kind)),
            )),
            _ => None,
        })
        .collect();
    let programs: Vec<(StartupEntry, bool)> = (programs.into_iter())
        .filter(|(_, _, picked)| *picked)
        .map(|(entry, on, _)| (entry.clone(), on))
        .collect();
    if !set.is_empty() || !programs.is_empty() {
        actions.push(
            button(
                "service-plan-apply",
                count(text::APPLY, set.len() + programs.len()),
                Some(IconName::Check),
                ButtonKind::Primary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    change(this, programs.clone(), set.clone(), false, cx)
                }),
                ui,
                cx,
            )
            .into_any_element(),
        );
    }
    (body, actions)
}

/// Those that go to the same start, each with its tick.
fn change_group(
    place: usize,
    name: Both,
    others: bool,
    rows: &[&Row],
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let full = rows.iter().all(|row| row.picked);
    // Those whose tick changes with the button.
    let turned: Vec<String> = rows
        .iter()
        .filter(|row| row.picked == full)
        .map(|row| row.service.name.to_lowercase())
        .collect();
    let lines: Vec<_> = rows
        .iter()
        .map(|row| {
            let name = row.service.name.to_lowercase();
            described(row.service, at, &p)
                .id(SharedString::from(format!("service-plan-{name}")))
                .role(Role::CheckBox)
                .aria_label(row.service.title.clone())
                .cursor_pointer()
                .hover(|line| line.bg(p.raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    edit(this, cx, |saved| flip(saved, name.clone()))
                }))
                .child(check_box(row.picked, &p))
        })
        .collect();
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(eyebrow(&format!("{} ({})", name[at], rows.len()), &p))
                .child(small_button(
                    format!("service-plan-all-{place}"),
                    if full { text::NONE[at] } else { text::ALL[at] },
                    Some(if full {
                        IconName::Close
                    } else {
                        IconName::CheckCheck
                    }),
                    ButtonKind::Ghost,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        edit(this, cx, |saved| {
                            for name in &turned {
                                flip(saved, name.clone());
                            }
                        })
                    }),
                    ui,
                    cx,
                )),
        )
        .when(others, |group| {
            group.child(body_text(text::OTHERS_NOTE[at], &p).text_xs())
        })
        .children(lines)
        .into_any_element()
}

/// A service with what to know of it: ours, or what Windows says.
fn described(service: &Service, at: usize, p: &Palette) -> Div {
    let about = match text::note(&service.name) {
        Some(note) => note[at].into(),
        None if service.description.is_empty() => service.company.clone().into(),
        None => service.description.clone().into(),
    };
    line(service.title.clone().into(), about, p).w_full()
}

fn line(name: SharedString, about: SharedString, p: &Palette) -> Div {
    h_flex()
        .px_2()
        .py_1p5()
        .gap_3()
        .items_center()
        .rounded(px(R_CONTROL))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().truncate().child(name))
                .child(div().text_xs().text_color(p.muted).truncate().child(about)),
        )
}

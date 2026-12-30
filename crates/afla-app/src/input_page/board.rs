//! The keyboard as the page draws it: its language, its size and the shape of
//! its Enter key.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use afla_core::board::{Board, Cap, FN, Row, Shape, Size, Switches, cap, rows, touched, width};
use afla_core::input::{Key, KeyTest, Switch as Tried, italian_sign, sign};
use afla_system::layouts::{self, Layout};
use gpui_kit::component::input::InputState as Field;

use super::*;
use crate::party::live::{self, What};

/// The American layout: its signs are also on keyboards that write in a
/// script the drawing has no letters for.
const AMERICAN: u32 = 0x0409;

/// The layouts of Windows and what the keys write in the chosen one.
#[derive(Default)]
pub struct Letters {
    /// The one in use in Windows.
    now: u32,
    /// The one `keys` is of.
    of: Option<u32>,
    keys: BTreeMap<Key, String>,
    all: Vec<Layout>,
    /// The search of the open list.
    query: Option<Entity<Field>>,
    scroll: UniformListScrollHandle,
    /// Where the keys of the drawing are.
    area: Rc<Cell<Bounds<Pixels>>>,
    /// The rectangle being dragged over them: where it started and where it is.
    sweep: Option<[Point<Pixels>; 2]>,
}

impl Letters {
    /// Follows Windows and the user's choice.
    pub fn follow(&mut self, board: Board) {
        self.now = layouts::in_use();
        let wanted = board.layout.unwrap_or(self.now);
        if self.of != Some(wanted) {
            self.of = Some(wanted);
            self.keys = layouts::letters(AMERICAN).unwrap_or_default();
            self.keys
                .extend(layouts::letters(wanted).unwrap_or_default());
        }
        if self.all.is_empty() {
            self.all = layouts::all();
        }
    }

    /// What is on a key; its number for one without a sign.
    pub fn label(&self, key: Key) -> String {
        if key == FN {
            return "Fn".into();
        }
        /// Italian, whatever the country.
        const ITALIAN: u32 = 0x10;
        let italian = self.of.is_some_and(|of| of & 0x3ff == ITALIAN);
        match (italian.then(|| italian_sign(key)).flatten()).or(sign(key)) {
            Some(sign) => sign.into(),
            None => (self.keys.get(&key).cloned()).unwrap_or_else(|| format!("{key:X}")),
        }
    }

    /// As `label`, where a key has to be told from an empty space.
    pub fn name(&self, key: Key, at: usize) -> String {
        match self.label(key) {
            label if label.is_empty() => text::SPACE[at].into(),
            label => label,
        }
    }

    /// The key that starts something, with the ones held with it.
    pub fn trigger(&self, trigger: Trigger, at: usize) -> String {
        trigger.title(|key| self.name(key, at))
    }

    fn title(&self, id: u32) -> String {
        (self.all.iter())
            .find(|one| one.id == id)
            .map_or_else(|| format!("{id:08x}"), |one| one.name.clone())
    }

    pub fn rows(&self, board: Board) -> Vec<Row> {
        rows(board.size, board.shape(self.of.unwrap_or(AMERICAN)))
    }

    /// Closes the list; false when it wasn't open.
    pub fn close(&mut self) -> bool {
        self.query.take().is_some()
    }
}

fn save(cx: &mut App, change: impl FnOnce(&mut Board)) {
    settings_store::save_view(cx, |s| change(&mut s.board));
}

/// What the keyboard is like: Windows only knows its language, and `told` is
/// what the keyboard says of its switches.
pub fn choices(
    letters: &Letters,
    board: Board,
    told: Option<Switches>,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let kinds = [Switches::Mechanical, Switches::Magnetic, Switches::Other];
    let kinds = [None].into_iter().chain(kinds.map(Some));
    let names = [text::SWITCHES_TOLD].into_iter().chain(text::SWITCH_KINDS);
    let kinds = kinds.zip(names.map(|name| name[at].into())).collect();
    let kinds = segmented("input-switches", kinds, board.kind, ui, cx, |kind, cx| {
        save(cx, |board| board.kind = kind);
    });
    // What the app found, or that the user has to say it.
    let found = board.kind.is_none().then(|| match told {
        Some(kind) => text::SWITCHES_FOUND[at].replace(
            "{kind}",
            &text::SWITCH_KINDS[kind as usize][at].to_lowercase(),
        ),
        None => text::SWITCHES_UNKNOWN[at].into(),
    });
    let words = (board.kind.or(told))
        .map(|kind| text::SWITCH_WORDS[kind as usize])
        .unwrap_or_default();
    let words = words.iter().map(|(name, words)| {
        v_flex()
            .gap_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(name[at]))
            .child(body_text(words[at], &p))
    });
    let sizes = Size::ALL
        .map(|size| (size, format!("{}%", size.percent()).into()))
        .to_vec();
    let sizes = segmented("input-size", sizes, board.size, ui, cx, |size, cx| {
        save(cx, |board| board.size = size);
    });
    let shapes = [None, Some(Shape::Iso), Some(Shape::Ansi)]
        .into_iter()
        .zip(text::SHAPES.map(|name| name[at].into()))
        .collect();
    let shapes = segmented("input-shape", shapes, board.shape, ui, cx, |shape, cx| {
        save(cx, |board| board.shape = shape);
    });
    let automatic = text::AUTOMATIC[at].replace("{name}", &letters.title(letters.now));
    let chosen = match board.layout {
        Some(id) => letters.title(id),
        None => automatic.clone(),
    };
    let open = letters.query.is_some();
    let language = small_button(
        "input-layout",
        chosen,
        Some(if open {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        }),
        ButtonKind::Secondary,
        cx.listener(move |this, _: &ClickEvent, window, cx| {
            let letters = &mut this.input.letters;
            if !letters.close() {
                letters.query =
                    Some(cx.new(|cx| Field::new(window, cx).placeholder(text::LAYOUT_SEARCH[at])));
            }
            cx.notify();
        }),
        ui,
        cx,
    );
    let list = letters
        .query
        .as_ref()
        .map(|query| list(letters, query, automatic, board, ui, at, window, cx));
    card(&p)
        .child(line(text::LAYOUT[at], CHIPS, language, &p))
        .children(list)
        .child(line(text::SIZE[at], CHOICES, sizes, &p))
        .child(line(text::SHAPE[at], CHOICES, shapes, &p))
        .child(line(text::SWITCHES[at], CHOICES, kinds, &p))
        .children(found.map(|found| body_text(found, &p)))
        .children(words)
}

#[expect(clippy::too_many_arguments, reason = "one part of `choices`")]
fn list(
    letters: &Letters,
    query: &Entity<Field>,
    automatic: String,
    board: Board,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let wanted = query.read(cx).value().trim().to_lowercase();
    let mut found = Vec::new();
    if wanted.is_empty() {
        found.push((None, automatic));
    }
    found.extend(
        (letters.all.iter())
            .filter(|one| one.name.to_lowercase().contains(&wanted))
            .map(|one| (Some(one.id), one.name.clone())),
    );
    let none = found.is_empty();
    let row_ui = ui.clone();
    let rows = uniform_list(
        "input-layouts",
        found.len(),
        cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
            found[range]
                .iter()
                .map(|(id, name)| {
                    let id = *id;
                    menu_row(
                        format!("input-layout-{}", id.unwrap_or_default()),
                        if id == board.layout {
                            IconName::Check
                        } else {
                            IconName::Keyboard
                        },
                        name.clone(),
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.input.letters.close();
                            save(cx, |board| board.layout = id);
                            cx.notify();
                        }),
                        &row_ui,
                        cx,
                    )
                })
                .collect::<Vec<_>>()
        }),
    );
    v_flex()
        .gap_2()
        .child(search_box(
            "input-layout-search",
            query,
            false,
            crate::i18n::tr(cx).programs_clear_search,
            window,
            ui,
            cx,
        ))
        .child(if none {
            body_text(text::LAYOUT_NONE[at], &ui.p)
        } else {
            v_flex()
                .h(size_px(240.))
                .child(fast_list("input-layouts", rows, &letters.scroll))
        })
}

/// One for the two pieces of the European Enter.
pub type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// A right click, where its menu opens.
pub type OnRight = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// How a key looks and what a click on it does.
pub struct Skin {
    /// The top of the key.
    pub top: Hsla,
    /// What shows around the top, darker as the side of a real key.
    pub side: Hsla,
    pub sign: Hsla,
    /// One more word under its sign, with its color.
    pub note: Option<(String, Hsla)>,
    /// A bar at its foot, this part of it full.
    pub level: Option<(f32, Hsla)>,
    /// The light of the New Year theme goes under it.
    pub feast: bool,
    /// What it says with the mouse over it.
    pub tip: Option<SharedString>,
    pub on_click: Option<OnClick>,
    pub on_right: Option<OnRight>,
}

impl Skin {
    /// A key at rest; with the New Year theme, in its colors.
    pub fn plain(key: Key, p: &Palette) -> Self {
        let skin = Self::bare(key, p);
        if !p.party {
            return skin;
        }
        // Esc, Enter, the space and the arrows; then the others that don't write.
        let gold = matches!(key, 0x01 | 0x1c | 0x39 | 0x148 | 0x14b | 0x14d | 0x150);
        let writes = sign(key).is_none_or(|sign| sign.len() < 2) && key != FN;
        let (color, part) = match (gold, writes) {
            (true, _) => (p.warm(), 0.3),
            (_, false) => (p.accent, 0.24),
            _ => (p.warm(), 0.05),
        };
        Self {
            top: skin.top.blend(color.opacity(part)),
            side: skin.side.blend(color.opacity(part + 0.25)),
            sign: if gold || !writes { p.text } else { skin.sign },
            feast: true,
            ..skin
        }
    }

    /// The ones that write are lighter than the others.
    pub fn bare(key: Key, p: &Palette) -> Self {
        let writes = sign(key).is_none_or(|sign| sign.len() < 2) && key != FN;
        let light = if p.is_dark { p.selected } else { p.surface };
        Self {
            top: if writes { light } else { p.raised },
            side: p.border,
            sign: if writes { p.text } else { p.muted },
            note: None,
            level: None,
            feast: false,
            tip: None,
            on_click: None,
            on_right: None,
        }
    }

    /// A key that can't be chosen here.
    pub fn away(p: &Palette) -> Self {
        Self {
            top: p.surface,
            side: p.border.opacity(0.5),
            sign: p.muted.opacity(0.45),
            note: None,
            level: None,
            feast: false,
            tip: None,
            on_click: None,
            on_right: None,
        }
    }

    /// With a light under it, which also comes through its sign.
    pub fn lit(self, color: Hsla, p: &Palette) -> Self {
        Self {
            top: self.top.blend(color.opacity(color.a * 0.18)),
            side: self.side.blend(color),
            sign: p.text.blend(color.opacity(color.a * 0.6)),
            ..self
        }
    }

    pub fn chosen(self, p: &Palette) -> Self {
        Self {
            top: p.accent_fill,
            side: p.accent,
            sign: p.on_accent,
            feast: false,
            note: self.note.map(|(note, _)| (note, p.on_accent)),
            level: self.level.map(|(level, _)| (level, p.on_accent)),
            ..self
        }
    }
}

/// The drawing of the keyboard in its case.
pub fn draw(
    letters: &Letters,
    rows: &[Row],
    window: &Window,
    at: usize,
    p: &Palette,
    cx: &mut Context<AflaApp>,
    mut skin: impl FnMut(Key, &mut Context<AflaApp>) -> Skin,
) -> Div {
    /// How many keys wide the widest one is.
    const WIDEST: f32 = 23.;
    /// A small keyboard is drawn a little bigger.
    const BIGGER: f32 = 1.25;
    // The drawing keeps its proportions: its signs follow the window and not
    // the text size, or they would not fit.
    let wide = width(rows);
    let scale = (WIDEST / wide).min(BIGGER);
    let sign = (f32::from(window.viewport_size().width) / 110.).clamp(8., 12.) * scale;
    let lines = rows.iter().map(|row| {
        h_flex().w_full().children(row.iter().map(|(key, width)| {
            let cell = div()
                .relative()
                .flex_shrink_0()
                .w(relative(width / wide))
                .h(px(sign * 3.4));
            if *key == 0 {
                return cell;
            }
            let shape = cap(*key, *width);
            let name = letters.name(*key, at);
            // A long sign gets smaller, or it would touch the edges.
            let label = letters.label(*key);
            let room = width * 3.2 - 0.7;
            let fit = (room / (label.chars().count() as f32 * 0.56)).clamp(0.7, 1.);
            let label = div().text_size(px(sign * fit)).child(label);
            one(cell, *key, shape, name, label, sign, skin(*key, cx), p, cx)
        }))
    });
    let area = letters.area.clone();
    let origin = area.get().origin;
    let sweep = letters.sweep.filter(is_dragged).map(|sweep| {
        let sweep = Bounds::from_corners(sweep[0].min(&sweep[1]), sweep[0].max(&sweep[1]));
        div()
            .absolute()
            .left(sweep.left() - origin.x)
            .top(sweep.top() - origin.y)
            .w(sweep.size.width)
            .h(sweep.size.height)
            .rounded(px(4.))
            .border_1()
            .border_color(p.accent)
            .bg(p.accent.opacity(0.18))
    });
    let measure = canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {});
    div()
        .w(relative(wide * scale / WIDEST))
        .mx_auto()
        .p(px(sign * 0.75))
        .rounded(px(sign * 1.3))
        .bg(p.background)
        .border_1()
        .border_color(p.border_strong)
        .shadow(p.card_shadow())
        .child(
            v_flex()
                .relative()
                .w_full()
                .children(lines)
                .child(measure.absolute().size_full())
                .children(sweep),
        )
}

/// Far enough from where it started not to be a click.
fn is_dragged([from, to]: &[Point<Pixels>; 2]) -> bool {
    (*to - *from).magnitude() > 5.
}

/// What to do with the keys of a rectangle; true to add them to the ones
/// already chosen.
pub type Pick = fn(&mut AflaApp, Vec<Key>, bool, &mut Context<AflaApp>);

/// Whether a click or a drag adds to what is chosen, as in a list of files.
pub fn adds(modifiers: Modifiers) -> bool {
    modifiers.control || modifiers.shift
}

/// The drawing, whose keys are also chosen by dragging a rectangle over them.
pub fn sweeps(
    drawing: Div,
    rows: Vec<Row>,
    pick: Pick,
    cx: &mut Context<AflaApp>,
) -> Stateful<Div> {
    let rows = Rc::new(rows);
    let end = move |this: &mut AflaApp,
                    event: &MouseUpEvent,
                    _: &mut Window,
                    cx: &mut Context<AflaApp>| {
        let letters = &mut this.input.letters;
        let Some(sweep) = letters.sweep.take().filter(is_dragged) else {
            return;
        };
        cx.notify();
        let area = letters.area.get();
        let unit = area.size.width / width(&rows);
        let row = area.size.height / rows.len() as f32;
        let place = |at: Point<Pixels>| ((at.x - area.left()) / unit, (at.y - area.top()) / row);
        let [from, to] = sweep.map(place);
        let keys = touched(&rows, from, to);
        // Inside one key it is still a click, which the key hears.
        let (x, y) = from;
        if keys.is_empty() || keys == touched(&rows, from, (x + 0.01, y + 0.01)) {
            return;
        }
        pick(this, keys, adds(event.modifiers), cx);
    };
    div()
        .id("board-sweep")
        .child(drawing)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, _| {
                this.input.letters.sweep = Some([event.position; 2]);
            }),
        )
        .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
            let sweep = &mut this.input.letters.sweep;
            if event.pressed_button != Some(MouseButton::Left) {
                // It ended out of the window.
                if sweep.take().is_some() {
                    cx.notify();
                }
            } else if let Some([_, to]) = sweep {
                *to = event.position;
                cx.notify();
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(end.clone()))
        .on_mouse_up_out(MouseButton::Left, cx.listener(end))
}

/// A key: its side, its top and its sign. The European Enter is made of two
/// pieces, one over the other.
#[expect(clippy::too_many_arguments, reason = "one part of `draw`")]
fn one(
    cell: Div,
    key: Key,
    shape: Cap,
    name: String,
    label: Div,
    sign: f32,
    skin: Skin,
    p: &Palette,
    cx: &App,
) -> Div {
    /// Around the key and, as a real one, more under its top.
    const GAP: f32 = 1.5;
    const RIM: f32 = 1.;
    const FOOT: f32 = 3.;
    // Each piece: its left and its width in keys of this width, its top and
    // its height in rows.
    let pieces: &[(f32, f32, f32, f32)] = match shape {
        Cap::Plain => &[(0., 1., 0., 1.)],
        Cap::Tall => &[(0., 1., 0., 2.)],
        Cap::Enter => &[(-0.2, 1.2, -1., 1.), (0., 1., -1., 2.)],
    };
    let row = sign * 3.4;
    let place = |(left, width, top, rows): (f32, f32, f32, f32)| {
        div()
            .absolute()
            .left(relative(left))
            .w(relative(width))
            .top(px(top * row))
            .h(px(rows * row))
            .p(px(GAP))
    };
    let group = SharedString::from(format!("key-{key:x}"));
    let clicks = skin.on_click.is_some();
    let side = |piece| {
        place(piece).child(
            div()
                .size_full()
                .rounded(px(6.))
                .bg(skin.side)
                .when(clicks, |side| {
                    side.group_hover(group.clone(), |side| side.bg(p.accent))
                }),
        )
    };
    let top = |piece| {
        place(piece).child(
            div()
                .size_full()
                .p(px(RIM))
                .pb(px(FOOT))
                .child(div().size_full().rounded(px(5.)).bg(skin.top)),
        )
    };
    let words = place(pieces[0])
        .pb(px(FOOT))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .line_height(px(sign * 1.25))
        .text_color(skin.sign)
        .child(label)
        .children(skin.note.map(|(note, color)| {
            div()
                .max_w_full()
                .px(px(2.))
                .text_size(px(sign * 0.82))
                .line_height(px(sign))
                .truncate()
                .text_color(color)
                .child(note)
        }));
    let level = skin.level.map(|(level, color)| {
        place(pieces[0])
            .px(px(GAP + 6.))
            .pb(px(GAP + FOOT + 1.5))
            .flex()
            .items_end()
            .child(
                div()
                    .w_full()
                    .h(px(2.))
                    .rounded_full()
                    .bg(color.opacity(0.22))
                    .child(div().h_full().w(relative(level)).rounded_full().bg(color)),
            )
    });
    let hits = (skin.on_click.iter())
        .flat_map(|click| pieces.iter().enumerate().map(move |piece| (click, piece)))
        .map(|(click, (at, piece))| {
            let click = click.clone();
            place(*piece)
                .id((group.clone(), at))
                .role(Role::Button)
                .aria_label(name.clone())
                .cursor_pointer()
                .on_click(move |event, window, cx| click(event, window, cx))
                .when_some(skin.on_right.clone(), |hit, right| {
                    hit.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                        right(event, window, cx)
                    })
                })
                .when_some(skin.tip.clone(), |hit, tip| {
                    hit.safe_tooltip(cx, move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                    })
                })
        });
    let foot = p.party.then(|| {
        // The Enter of two pieces: under the lower one.
        place(pieces[pieces.len() - 1])
            .p_0()
            .child(live::mark(What::Key(key, skin.feast)))
    });
    cell.group(group.clone())
        .children(foot)
        .children(pieces.iter().copied().map(side))
        .children(pieces.iter().copied().map(top))
        .child(words)
        .children(level)
        .children(hits)
}

/// The colors of a key or a button in a test: what is behind, its edge and its
/// sign.
pub fn marks(held: bool, tried: Option<&Tried>, p: &Palette) -> Option<(Hsla, Hsla, Hsla)> {
    let over = |color: Hsla, part| p.raised.blend(color.opacity(part));
    if held {
        Some((p.accent_fill, p.accent, p.on_accent))
    } else if tried.is_some_and(|tried| tried.bounces > 0) {
        Some((over(p.danger, 0.2), p.danger, p.danger_text))
    } else if tried.is_some_and(|tried| tried.presses > 0) {
        Some((over(p.green, 0.2), over(p.green, 0.6), p.green_text))
    } else {
        None
    }
}

/// The keys tried, in their colors.
pub fn tried(test: &KeyTest, p: Palette) -> impl Fn(Key, &mut Context<AflaApp>) -> Skin {
    move |key, _| {
        let skin = Skin::plain(key, &p);
        match marks(test.held.contains(&key), test.keys.get(&key), &p) {
            Some((top, side, sign)) => Skin {
                top,
                side,
                sign,
                feast: false,
                ..skin
            },
            None => skin,
        }
    }
}

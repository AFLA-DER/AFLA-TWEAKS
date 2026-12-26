//! The keyboard as the page draws it: its language, its size and the shape of
//! its Enter key.

use std::collections::BTreeMap;

use afla_core::board::{Board, Row, Shape, Size, rows, width};
use afla_core::input::{Key, KeyTest, Switch as Tried, sign};
use afla_system::layouts::{self, Layout};
use gpui_kit::component::input::InputState as Field;

use super::*;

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
        match sign(key) {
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

/// What the keyboard is like: Windows only knows its language.
pub fn choices(
    letters: &Letters,
    board: Board,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let line = |name: &'static str, side: AnyElement| {
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(div().w(size_px(150.)).text_sm().child(name))
            .child(side)
    };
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
        .child(headline(
            IconName::Keyboard,
            text::BOARD[at],
            text::BOARD_TEXT[at],
            &p,
        ))
        .child(line(text::LAYOUT[at], language))
        .children(list)
        .child(line(text::SIZE[at], sizes.into_any_element()))
        .child(line(text::SHAPE[at], shapes.into_any_element()))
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

/// The drawing. `look` finishes a key from its number, its cap with the sign on
/// it and how big the sign is.
pub fn draw(
    letters: &Letters,
    rows: &[Row],
    window: &Window,
    mut look: impl FnMut(Key, Div, f32) -> AnyElement,
) -> Div {
    /// How many keys wide the widest one is: every size is drawn to scale.
    const WIDEST: f32 = 23.;
    // The drawing keeps its proportions: its signs follow the window and not
    // the text size, or they would not fit. The last key is written big below.
    let sign = (f32::from(window.viewport_size().width) / 110.).clamp(8., 12.);
    let wide = width(rows);
    v_flex()
        .w(relative(wide / WIDEST))
        .mx_auto()
        .children(rows.iter().map(|row| {
            let mut line = h_flex().w_full();
            for (key, width) in row {
                let cell = div().w(relative(width / wide)).h(px(sign * 3.2)).p(px(1.5));
                line = line.child(if *key == 0 {
                    cell
                } else {
                    let cap = div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .rounded(px(5.))
                        .border_1()
                        .text_size(px(sign))
                        .child(letters.label(*key));
                    cell.child(look(*key, cap, sign))
                });
            }
            line
        }))
}

/// The colors of a key or a button in a test: what is behind, its edge and its
/// sign.
pub fn marks(held: bool, tried: Option<&Tried>, p: &Palette) -> (Hsla, Hsla, Hsla) {
    if held {
        (p.accent_fill, p.accent, p.on_accent)
    } else if tried.is_some_and(|tried| tried.bounces > 0) {
        (p.danger.opacity(0.18), p.danger, p.danger_text)
    } else if tried.is_some_and(|tried| tried.presses > 0) {
        (p.green.opacity(0.18), p.green.opacity(0.6), p.green_text)
    } else {
        (p.track, p.border, p.muted)
    }
}

/// The keys tried, in their colors.
pub fn tried(test: &KeyTest, p: Palette) -> impl Fn(Key, Div, f32) -> AnyElement {
    move |key, cap, _| {
        let (back, edge, front) = marks(test.held.contains(&key), test.keys.get(&key), &p);
        cap.bg(back)
            .border_color(edge)
            .text_color(front)
            .into_any_element()
    }
}

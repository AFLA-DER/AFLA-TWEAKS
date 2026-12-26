//! How a folder looks in Disk space: the bar with the styles, the icons, the
//! map and the preview at the side.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use afla_core::storage::{StorageStyle, blocks};
use afla_system::thumbnails::{self, Picture};

use gpui_kit::component::tooltip::Tooltip;

use super::*;
use crate::i18n::storage as text;

/// The smallest icon cell, its height and its picture; then those of the
/// large ones.
const CELLS: [(f32, f32, f32); 2] = [(116., 134., 60.), (180., 208., 132.)];
const SIDE_WIDTH: f32 = 300.;
/// Blocks on the map; the items past them go together in one.
const MAP_BLOCKS: usize = 150;
/// A block smaller than this has no room for its name.
const NAME_ROOM: (f32, f32) = (64., 34.);
/// How long a file stays chosen before its preview is made: the arrows can
/// run down the list.
const REST: Duration = Duration::from_millis(120);

/// The file, when it changed and the size asked, in pixels.
type Key = (PathBuf, u64, u32);

/// The pictures of the files on screen, and some more.
#[derive(Default)]
pub(super) struct Pictures {
    /// `None` until Windows has made it, and when it has none.
    made: HashMap<Key, Option<Arc<RenderImage>>>,
    order: VecDeque<Key>,
    /// Let go: the graphics card still holds them until the next frame.
    dropped: Vec<Arc<RenderImage>>,
}

pub(super) enum Inside {
    Loading,
    Picture(Arc<RenderImage>),
    Text(SharedString),
    Nothing,
}

/// The file at the side.
pub(super) struct Side {
    path: PathBuf,
    modified: u64,
    inside: Inside,
}

/// Where the items are drawn, known after the first frame.
pub(super) type Area = Rc<Cell<Bounds<Pixels>>>;

/// Keeps `area` up to date; the page is drawn again when its size changes.
pub(super) fn measured(area: &Area) -> impl IntoElement + use<> {
    let area = area.clone();
    canvas(
        move |bounds, window, _| {
            if area.replace(bounds).size != bounds.size {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn cell(style: StorageStyle) -> Option<(f32, f32, f32)> {
    match style {
        StorageStyle::Icons => Some(CELLS[0]),
        StorageStyle::Large => Some(CELLS[1]),
        _ => None,
    }
}

/// Items next to each other in a line of the list.
pub(super) fn columns(area: &Area, s: Settings) -> usize {
    let width = f32::from(area.get().size.width) - SCROLL_ARROW;
    cell(s.storage.style).map_or(1, |(least, _, _)| {
        ((width / (least * s.text_factor())) as usize).max(1)
    })
}

/// A picture as big as it fits in `width` by `height`, never bigger than it is.
fn fitted(image: Arc<RenderImage>, width: f32, height: f32) -> impl IntoElement {
    let size = image.size(0);
    let (wide, high) = (i32::from(size.width) as f32, i32::from(size.height) as f32);
    let scale = (width / wide).min(height / high).min(1.);
    img(image)
        .w(size_px(wide * scale))
        .h(size_px(high * scale))
        .flex_shrink_0()
        .rounded(px(4.))
}

fn image(picture: Option<Picture>) -> Option<Arc<RenderImage>> {
    let picture = picture?;
    // The colors stay in the order Windows and the graphics card use.
    let pixels = image::RgbaImage::from_raw(picture.width, picture.height, picture.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

/// What Windows answers, on the app's side.
fn ask(path: PathBuf, size: u32) -> futures::channel::oneshot::Receiver<Option<Picture>> {
    let (done, answer) = futures::channel::oneshot::channel();
    thumbnails::request(path, size, move |picture| {
        let _ = done.send(picture);
    });
    answer
}

/// The picture of a file, asked for the first time it is on screen.
fn picture(app: &mut AflaApp, key: Key, cx: &mut Context<AflaApp>) -> Option<Arc<RenderImage>> {
    let pictures = &mut app.storage.pictures;
    if let Some(made) = pictures.made.get(&key) {
        return made.clone();
    }
    // Always more than a screen holds, or they would chase each other.
    let most = if key.2 > 128 { 400 } else { 1200 };
    while pictures.order.len() >= most {
        let oldest = pictures.order.pop_front()?;
        pictures
            .dropped
            .extend(pictures.made.remove(&oldest).flatten());
    }
    pictures.made.insert(key.clone(), None);
    pictures.order.push_back(key.clone());
    let answer = ask(key.0.clone(), key.2);
    cx.spawn(async move |this, cx| {
        let made = image(answer.await.ok().flatten());
        let _ = this.update(cx, |this, cx| {
            if let Some(slot) = this.storage.pictures.made.get_mut(&key) {
                *slot = made;
                cx.notify();
            }
        });
    })
    .detach();
    None
}

/// Before each frame: the pictures let go leave the graphics card, and the
/// side follows what is chosen.
pub(super) fn follow_chosen(
    app: &mut AflaApp,
    s: Settings,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) {
    for image in std::mem::take(&mut app.storage.pictures.dropped) {
        cx.drop_image(image, Some(window));
    }
    let tab = app.storage.tab();
    let mut chosen = tab
        .items()
        .iter()
        .filter(|item| tab.selected.contains(&item.name));
    let one = match (chosen.next(), chosen.next()) {
        (Some(item), None) if s.storage.preview && !item.folder => Some(item),
        _ => None,
    };
    let wanted = one.map(|item| (tab.folder.join(&item.name), item.modified));
    let shown = app.storage.side.as_ref();
    if shown.map(|side| (&side.path, side.modified)) == wanted.as_ref().map(|(p, at)| (p, *at)) {
        return;
    }
    // Never a download, nor what a link leads to.
    let readable = one.is_some_and(|item| !item.cloud && !item.link);
    let before = app.storage.side.take();
    if let Some(Inside::Picture(image)) = before.map(|side| side.inside) {
        cx.drop_image(image, Some(window));
    }
    let Some((path, modified)) = wanted else {
        return;
    };
    app.storage.side = Some(Side {
        path: path.clone(),
        modified,
        inside: if readable {
            Inside::Loading
        } else {
            Inside::Nothing
        },
    });
    if !readable {
        return;
    }
    cx.spawn(async move |this, cx| {
        let same = |app: &AflaApp| {
            let side = app.storage.side.as_ref();
            side.is_some_and(|side| side.path == path && side.modified == modified)
        };
        cx.background_executor().timer(REST).await;
        if !this.update(cx, |this, _| same(this)).unwrap_or(false) {
            return;
        }
        let file = path.clone();
        let words = cx
            .background_executor()
            .spawn(async move { storage::text_start(&file) })
            .await;
        let inside = match words {
            Some(words) => Inside::Text(words.into()),
            None => image(ask(path.clone(), 512).await.ok().flatten())
                .map_or(Inside::Nothing, Inside::Picture),
        };
        let _ = this.update(cx, |this, cx| {
            if same(this)
                && let Some(side) = &mut this.storage.side
            {
                side.inside = inside;
                cx.notify();
            }
        });
    })
    .detach();
}

/// Styles on the left; what is shown, the preview and the full view on the
/// right.
pub(super) fn tool_bar(s: Settings, full: bool, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let at = s.language as usize;
    let view = s.storage;
    let styles = [
        StorageStyle::Details,
        StorageStyle::Icons,
        StorageStyle::Large,
        StorageStyle::Map,
    ];
    let styles = segmented_with_icons(
        "storage-style",
        styles
            .into_iter()
            .zip([
                IconName::List,
                IconName::Grid3x3,
                IconName::LayoutGrid,
                IconName::Map,
            ])
            .map(|(style, icon)| (style, text::STYLES[style as usize][at].into(), icon))
            .collect(),
        view.style,
        ui,
        cx,
        |style, cx| settings_store::save_view(cx, |s| s.storage.style = style),
    );
    h_flex()
        .flex_wrap()
        .gap_2()
        .items_center()
        .justify_between()
        .child(styles)
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(small_button(
                    "storage-show",
                    text::SHOW[at],
                    Some(IconName::Eye),
                    ButtonKind::Secondary,
                    cx.listener(|this, event: &ClickEvent, _, cx| {
                        this.storage.menu = Some((MenuKind::Shown, event.position()));
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .child(small_button(
                    "storage-preview",
                    text::PREVIEW[at],
                    Some(IconName::PanelRight),
                    ButtonKind::Choice(view.preview),
                    |_, _, cx| {
                        settings_store::save_view(cx, |s| s.storage.preview = !s.storage.preview)
                    },
                    ui,
                    cx,
                ))
                .child(icon_button(
                    "storage-full",
                    if full {
                        IconName::Minimize2
                    } else {
                        IconName::Maximize2
                    },
                    if full { text::LEAVE_FULL } else { text::FULL }[at],
                    34.,
                    ui.p.surface,
                    Some(Box::new(cx.listener(|this, _: &ClickEvent, window, cx| {
                        act(this, Act::Full, window, cx)
                    }))),
                    ui,
                    cx,
                )),
        )
}

/// The rows of the "Show" menu: they stay open, more than one can change.
pub(super) fn shown_rows(s: Settings, ui: &Ui, cx: &mut Context<AflaApp>) -> Vec<AnyElement> {
    let at = s.language as usize;
    let view = s.storage;
    let hidden = [view.hide_extensions, view.hide_hidden, view.hide_system];
    // Without the hidden files the protected ones are gone too.
    let seen = [!hidden[0], !hidden[1], !hidden[1] && !hidden[2]];
    (0..3)
        .map(|row| {
            menu_row_with(
                format!("storage-shown-{row}"),
                if seen[row] {
                    IconName::Eye
                } else {
                    IconName::EyeOff
                },
                text::SHOWN[row][at],
                Some(text::VISIBLE[usize::from(seen[row])][at].into()),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    settings_store::save_view(cx, |s| {
                        let view = &mut s.storage;
                        match row {
                            0 => view.hide_extensions = seen[0],
                            1 => view.hide_hidden = seen[1],
                            _ => {
                                view.hide_system = seen[2];
                                // Shown only together with the hidden ones.
                                view.hide_hidden &= seen[2];
                            }
                        }
                    });
                    if row > 0 {
                        go(this, None, cx);
                    }
                    cx.notify();
                }),
                ui,
                cx,
            )
        })
        .collect()
}

fn glyph(item: &Item, p: &Palette) -> (IconName, Hsla) {
    if item.folder {
        (IconName::Folder, p.accent_text)
    } else {
        (IconName::File, p.dim)
    }
}

/// A line of icons.
pub(super) fn line(
    app: &mut AflaApp,
    at: usize,
    s: Settings,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let (least, height, side) = cell(s.storage.style)?;
    let p = ui.p;
    let tab = app.storage.tab();
    let columns = tab.columns.max(1);
    let first = at * columns;
    let folder = tab.folder.clone();
    let items: Vec<Item> = tab
        .items()
        .iter()
        .skip(first)
        .take(columns)
        .cloned()
        .collect();
    let mut line = h_flex().w_full().pr(px(SCROLL_ARROW));
    for column in 0..columns {
        let Some(item) = items.get(column) else {
            line = line.child(div().flex_1());
            continue;
        };
        let path = folder.join(&item.name);
        let selected = app.storage.tab().selected.contains(&item.name);
        let cut = app.storage.cut.contains(&path);
        let picture = (!item.folder && !item.cloud && !item.link)
            .then(|| picture(app, (path, item.modified, (side * 1.5) as u32), cx))
            .flatten();
        let name = s.storage.name(item);
        let (icon, color) = glyph(item, &p);
        let face = div()
            .h(size_px(side))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .child(match picture {
                Some(picture) => fitted(picture, least - 26., side).into_any_element(),
                None => Icon::new(icon)
                    .size(size_px(side * 0.6))
                    .text_color(color)
                    .into_any_element(),
            });
        line = line.child(
            div().flex_1().min_w_0().p_1().child(
                handled(
                    v_flex().id(("storage-cell", first + column)),
                    first + column,
                    item.name.clone(),
                    selected,
                    cx,
                )
                .aria_label(name.clone())
                .h(size_px(height - 8.))
                .w_full()
                .p_2()
                .gap_1()
                .items_center()
                .rounded(px(R_INNER))
                .border_1()
                .border_color(if selected {
                    p.accent
                } else {
                    p.accent.opacity(0.)
                })
                .when(cut, |cell| cell.opacity(0.5))
                .when(selected, |cell| cell.bg(p.accent_wash(0.14)))
                .when(!selected, |cell| cell.hover(|cell| cell.bg(p.raised)))
                .child(face)
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_center()
                        .text_xs()
                        .child(name),
                )
                .child(div().text_xs().text_color(p.muted).child(bytes(item.bytes))),
            ),
        );
    }
    Some(line.into_any_element())
}

/// The folder as blocks, the biggest first.
pub(super) fn map(app: &AflaApp, s: Settings, ui: &Ui, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let tab = app.storage.tab();
    let mut order: Vec<usize> = (0..tab.items().len())
        .filter(|at| tab.items()[*at].bytes > 0)
        .collect();
    order.sort_by_key(|at| std::cmp::Reverse(tab.items()[*at].bytes));
    let rest = order.split_off(order.len().min(MAP_BLOCKS));
    let mut sizes: Vec<u64> = order.iter().map(|at| tab.items()[*at].bytes).collect();
    let other: u64 = rest.iter().map(|at| tab.items()[*at].bytes).sum();
    let all = sizes.iter().sum::<u64>() + other;
    if all == 0 {
        return body_text(text::MAP_EMPTY[at], &p).into_any_element();
    }
    // Where the others go among the blocks: the biggest come first.
    let others = sizes.partition_point(|size| *size >= other);
    if other > 0 {
        sizes.insert(others, other);
    }
    let area = app.storage.area.get().size;
    let factor = s.text_factor();
    let placed = blocks(&sizes, area.width.into(), area.height.into());
    let mut map = div().relative().size_full().overflow_hidden();
    for (block, [left, top, width, height]) in placed.into_iter().enumerate() {
        if width < 3. || height < 3. {
            continue;
        }
        let joined = other > 0 && block == others;
        let index = (!joined).then(|| order[block - usize::from(other > 0 && block > others)]);
        let item = index.map(|index| &tab.items()[index]);
        let name = match item {
            Some(item) => s.storage.name(item),
            None => format!("{} {}", text::MORE[at], count(rest.len() as u64)),
        };
        let size = item.map_or(other, |item| item.bytes);
        let share = afla_core::format::percent((size as f64 / all as f64 * 100.) as f32);
        let said = format!("{name} · {} · {share}", bytes(size));
        let selected = item.is_some_and(|item| tab.selected.contains(&item.name));
        let folder = item.is_some_and(|item| item.folder);
        let named = width >= NAME_ROOM.0 * factor && height >= NAME_ROOM.1 * factor;
        let whole = div().id(("storage-block", block));
        let whole = match (index, item) {
            (Some(index), Some(item)) => handled(whole, index, item.name.clone(), selected, cx)
                .hover(|block| block.border_color(p.accent)),
            _ => whole,
        };
        map = map.child(
            whole
                .aria_label(said.clone())
                .safe_tooltip(cx, move |window, cx| {
                    Tooltip::new(said.clone()).build(window, cx)
                })
                .absolute()
                .left(px(left + 1.))
                .top(px(top + 1.))
                .w(px(width - 2.))
                .h(px(height - 2.))
                .overflow_hidden()
                .rounded(px(4.))
                .border_1()
                .border_color(if selected { p.accent } else { p.border_strong })
                .bg(match (selected, folder) {
                    (true, _) => p.accent_wash(0.3),
                    (_, true) => p.accent_wash(0.14),
                    _ => p.raised,
                })
                .when(named, |block| {
                    block
                        .px_2()
                        .py_1()
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .text_color(p.muted)
                                .child(format!("{} · {share}", bytes(size))),
                        )
                }),
        );
    }
    map.into_any_element()
}

/// The preview of the file chosen.
pub(super) fn side(app: &AflaApp, s: Settings, ui: &Ui) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let panel = v_flex()
        .w(size_px(SIDE_WIDTH))
        .h_full()
        .flex_shrink_0()
        .gap_3()
        .p_3()
        .rounded(px(R_INNER))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .overflow_hidden();
    let tab = app.storage.tab();
    let item = app.storage.side.as_ref().and_then(|side| {
        let mut items = tab.items().iter();
        let item = items.find(|item| side.path.file_name() == Some(&item.name))?;
        Some((side, item))
    });
    let Some((side, item)) = item else {
        return panel.child(body_text(text::PICK_ONE[at], &p));
    };
    let inside = match &side.inside {
        Inside::Loading => body_text(text::LOADING[at], &p).into_any_element(),
        Inside::Nothing if item.cloud => body_text(text::IN_CLOUD[at], &p).into_any_element(),
        Inside::Nothing => body_text(text::NO_PREVIEW[at], &p).into_any_element(),
        Inside::Picture(image) => div()
            .w_full()
            .flex()
            .justify_center()
            .child(fitted(image.clone(), SIDE_WIDTH - 28., 300.))
            .into_any_element(),
        Inside::Text(words) => crate::app::scroll_area(
            "storage-words",
            div()
                .id("storage-words")
                .flex_1()
                .min_h_0()
                .w_full()
                .font_family(MONO)
                .text_xs()
                .text_color(p.muted)
                .child(words.clone()),
        )
        .into_any_element(),
    };
    panel
        .child(
            v_flex()
                .gap_1()
                .flex_shrink_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(s.storage.name(item)),
                )
                .child(div().text_xs().text_color(p.muted).child(format!(
                    "{} · {}",
                    bytes(item.bytes),
                    when(item.modified)
                ))),
        )
        .child(inside)
}

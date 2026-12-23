//! The Disk space page (PRD §6.5): the measured folders of a drive, how the
//! list is sorted and what the page never touches. Reading the disk is in
//! `afla_system::storage`.

use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

const NONE: u32 = u32::MAX;

/// A folder of the tree. Only folders are kept, 40 bytes each and their
/// name: the files of the folder on screen are read when it opens.
struct Node {
    name: Box<OsStr>,
    parent: u32,
    first: u32,
    next: u32,
    files: u32,
    bytes: u64,
}

/// The folders of a drive with the size of all they hold, while they are
/// being measured and after. The root is number 0.
pub struct Tree {
    nodes: Vec<Node>,
}

impl Default for Tree {
    fn default() -> Self {
        let mut tree = Self { nodes: Vec::new() };
        tree.push(OsStr::new(""), NONE);
        tree
    }
}

impl Tree {
    pub const ROOT: u32 = 0;

    fn push(&mut self, name: &OsStr, parent: u32) -> u32 {
        self.nodes.push(Node {
            name: name.into(),
            parent,
            first: NONE,
            next: NONE,
            files: 0,
            bytes: 0,
        });
        self.nodes.len() as u32 - 1
    }

    /// Adds an empty folder inside `parent`.
    pub fn add(&mut self, parent: u32, name: &OsStr) -> u32 {
        let id = self.push(name, parent);
        let first = std::mem::replace(&mut self.nodes[parent as usize].first, id);
        self.nodes[id as usize].next = first;
        id
    }

    /// Counts files found right inside `id`, there and in every folder above.
    pub fn grow(&mut self, id: u32, bytes: u64, files: u32) {
        self.climb(id, |node| {
            node.bytes += bytes;
            node.files += files;
        });
    }

    fn climb(&mut self, mut id: u32, change: impl Fn(&mut Node)) {
        while id != NONE {
            let node = &mut self.nodes[id as usize];
            change(node);
            id = node.parent;
        }
    }

    pub fn children(&self, id: u32) -> impl Iterator<Item = u32> {
        let mut next = self.nodes[id as usize].first;
        std::iter::from_fn(move || {
            let id = (next != NONE).then_some(next)?;
            next = self.nodes[id as usize].next;
            Some(id)
        })
    }

    pub fn name(&self, id: u32) -> &OsStr {
        &self.nodes[id as usize].name
    }

    /// Bytes and files of all it holds, as far as it is measured.
    pub fn size(&self, id: u32) -> (u64, u32) {
        let node = &self.nodes[id as usize];
        (node.bytes, node.files)
    }

    pub fn child(&self, id: u32, name: &OsStr) -> Option<u32> {
        self.children(id).find(|child| self.name(*child) == name)
    }

    /// The folder at `path`, from the root of the tree.
    pub fn at(&self, path: &Path) -> Option<u32> {
        path.components()
            .filter_map(|part| match part {
                Component::Normal(name) => Some(name),
                _ => None,
            })
            .try_fold(Self::ROOT, |id, name| self.child(id, name))
    }

    /// Takes a folder and all it holds out of the tree. What is still being
    /// measured inside it no longer counts for the folders above.
    pub fn remove(&mut self, id: u32) {
        let (parent, next) = {
            let node = &self.nodes[id as usize];
            (node.parent, node.next)
        };
        if parent == NONE {
            return;
        }
        let (bytes, files) = self.size(id);
        self.climb(parent, |node| {
            node.bytes -= bytes;
            node.files -= files;
        });
        self.nodes[id as usize].parent = NONE;
        if self.nodes[parent as usize].first == id {
            self.nodes[parent as usize].first = next;
            return;
        }
        let before = self
            .children(parent)
            .find(|child| self.nodes[*child as usize].next == id);
        if let Some(before) = before {
            self.nodes[before as usize].next = next;
        }
    }

    /// The files right inside `id` changed: only they are counted again.
    pub fn set_own_files(&mut self, id: u32, bytes: u64, files: u32) {
        let (mut inside, mut count) = (0, 0);
        for child in self.children(id).collect::<Vec<_>>() {
            let (bytes, files) = self.size(child);
            inside += bytes;
            count += files;
        }
        let (all, every) = self.size(id);
        let (old, before) = (all - inside, every - count);
        self.climb(id, |node| {
            node.bytes = node.bytes - old + bytes;
            node.files = node.files - before + files;
        });
    }
}

/// A line of the page: a folder or a file of the folder on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: OsString,
    pub folder: bool,
    /// A link to somewhere else: listed, never entered nor measured.
    pub link: bool,
    /// Its content is in the cloud and takes no space here.
    pub cloud: bool,
    /// Of a file; a folder's comes from the tree.
    pub bytes: u64,
    /// Seconds since 1970, zero when unknown.
    pub modified: u64,
    /// Windows marks it as hidden, and as its own.
    pub hidden: bool,
    pub system: bool,
}

/// How the items of a folder are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageStyle {
    #[default]
    Details,
    Icons,
    /// Icons twice as big.
    Large,
    /// One block per item, as big as the space it takes.
    Map,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageSort {
    Name,
    #[default]
    Size,
    Modified,
}

/// How the page was left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageView {
    pub sort: StorageSort,
    pub reversed: bool,
    /// The letter of the drive on screen; none: Windows' own.
    pub drive: Option<char>,
    /// The drives of the tabs opened with "+", next to one tab per drive.
    pub extra: [Option<char>; 8],
    pub style: StorageStyle,
    /// What the chosen file holds, at the side.
    pub preview: bool,
    /// Without the app's menu and the page's title.
    pub full: bool,
    pub hide_extensions: bool,
    pub hide_hidden: bool,
    pub hide_system: bool,
}

impl StorageView {
    /// As File Explorer: what is hidden and of Windows at once is a protected
    /// file, which goes away with the hidden ones too.
    pub fn shows(&self, item: &Item) -> bool {
        !(item.hidden && (self.hide_hidden || self.hide_system && item.system))
    }

    /// The name on screen.
    pub fn name(&self, item: &Item) -> String {
        let whole = item.name.to_string_lossy();
        if !self.hide_extensions || item.folder {
            return whole.into_owned();
        }
        let stem = Path::new(&item.name).file_stem();
        stem.map_or(whole.into_owned(), |stem| {
            stem.to_string_lossy().into_owned()
        })
    }
}

/// Places `sizes` (the biggest first, none zero) as blocks that fill `width`
/// by `height`, as square as they can be: left, top, width and height of each.
pub fn blocks(sizes: &[u64], width: f32, height: f32) -> Vec<[f32; 4]> {
    let all: f64 = sizes.iter().map(|size| *size as f64).sum();
    if all <= 0. || width <= 0. || height <= 0. {
        return Vec::new();
    }
    let scale = f64::from(width) * f64::from(height) / all;
    let areas: Vec<f64> = sizes.iter().map(|size| *size as f64 * scale).collect();
    let [mut left, mut top] = [0f64; 2];
    let [mut wide, mut high] = [f64::from(width), f64::from(height)];
    let mut placed = Vec::with_capacity(sizes.len());
    let mut from = 0;
    while from < areas.len() {
        // A strip along the short side takes blocks while they get squarer.
        let side = wide.min(high).max(f64::EPSILON);
        let worst = |sum: f64, biggest: f64, smallest: f64| {
            let deep = sum / side;
            (deep * deep / smallest).max(biggest / (deep * deep))
        };
        let (mut to, mut sum) = (from + 1, areas[from]);
        while to < areas.len()
            && worst(sum + areas[to], areas[from], areas[to])
                <= worst(sum, areas[from], areas[to - 1])
        {
            sum += areas[to];
            to += 1;
        }
        let deep = sum / side;
        let mut along = 0.;
        for area in &areas[from..to] {
            let long = area / deep;
            placed.push(if wide >= high {
                [left, top + along, deep, long].map(|n| n as f32)
            } else {
                [left + along, top, long, deep].map(|n| n as f32)
            });
            along += long;
        }
        if wide >= high {
            left += deep;
            wide -= deep;
        } else {
            top += deep;
            high -= deep;
        }
        from = to;
    }
    placed
}

/// The rows, `height` tall each, that a rectangle drawn from `from` to `to`
/// touches (from the top of the first row).
pub fn rows_touched(from: f32, to: f32, height: f32, count: usize) -> std::ops::Range<usize> {
    let (top, bottom) = (from.min(to), from.max(to));
    if height <= 0. || bottom < 0. {
        return 0..0;
    }
    let first = (top.max(0.) / height) as usize;
    let last = (bottom / height) as usize + 1;
    first.min(count)..last.min(count)
}

/// The biggest and the newest first, names from A; `reversed` turns it over.
pub fn sort(items: &mut [Item], view: StorageView) {
    let name = |item: &Item| item.name.to_string_lossy().to_lowercase();
    items.sort_by_cached_key(name);
    let by = |a: &Item, b: &Item| -> Ordering {
        match view.sort {
            // Folders before files, as in File Explorer.
            StorageSort::Name => b.folder.cmp(&a.folder),
            StorageSort::Size => b.bytes.cmp(&a.bytes),
            StorageSort::Modified => b.modified.cmp(&a.modified),
        }
    };
    if view.sort == StorageSort::Name && view.reversed {
        items.reverse();
    }
    items.sort_by(|a, b| {
        let order = by(a, b);
        if view.reversed && view.sort != StorageSort::Name {
            order.reverse()
        } else {
            order
        }
    });
}

/// Whether the page may rename, move or delete `path`. `kept` are the folders
/// of Windows, of the programs and of the user's account: neither they, nor
/// what holds them, nor (for those marked `true`) what is inside. At the root
/// of a drive, never the files and folders Windows keeps there.
pub fn can_change(path: &Path, kept: &[(OsString, bool)]) -> bool {
    let lower = |path: &Path| path.to_string_lossy().to_lowercase();
    let own = lower(path);
    let Some(parent) = path.parent() else {
        return false;
    };
    // Another program can leave any text on the clipboard: only a plain path
    // compares with the others (no "..", no \\?\, no wildcards).
    let back = |part| matches!(part, std::path::Component::ParentDir);
    if own.contains(['*', '?']) || path.components().any(back) {
        return false;
    }
    if parent.parent().is_none() {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let of_windows = [
            "$recycle.bin",
            "system volume information",
            "recovery",
            "boot",
            "bootmgr",
            "efi",
            "pagefile.sys",
            "hiberfil.sys",
            "swapfile.sys",
            "dumpstack.log.tmp",
            "documents and settings",
            "perflogs",
            // Made by a Windows security update, empty on purpose.
            "inetpub",
        ];
        if of_windows.contains(&name.as_str()) {
            return false;
        }
    }
    kept.iter().all(|(folder, inside)| {
        let kept = lower(Path::new(folder));
        let holds = Path::new(&kept).starts_with(&own);
        let within = *inside && Path::new(&own).starts_with(&kept);
        !holds && !within
    })
}

/// Whether Windows accepts it as a file name.
pub fn valid_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    !name.trim().is_empty()
        && name.chars().count() <= 255
        && !name.ends_with([' ', '.'])
        && !name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !device
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_takes_every_row_it_touches() {
        assert_eq!(rows_touched(10., 95., 44., 9), 0..3);
        // Drawn upwards, and from above the list.
        assert_eq!(rows_touched(95., 50., 44., 9), 1..3);
        assert_eq!(rows_touched(95., -30., 44., 9), 0..3);
        // Past the last row, and only there.
        assert_eq!(rows_touched(90., 900., 44., 3), 2..3);
        assert!(rows_touched(500., 900., 44., 3).is_empty());
        assert!(rows_touched(-20., -5., 44., 3).is_empty());
        assert!(rows_touched(0., 10., 0., 3).is_empty());
    }

    #[test]
    fn sizes_climb_and_go_away_with_the_folder() {
        let mut tree = Tree::default();
        let users = tree.add(Tree::ROOT, OsStr::new("Users"));
        let me = tree.add(users, OsStr::new("me"));
        let other = tree.add(users, OsStr::new("other"));
        tree.grow(me, 100, 2);
        tree.grow(other, 50, 1);
        tree.grow(users, 5, 1);
        assert_eq!(tree.size(Tree::ROOT), (155, 4));
        assert_eq!(tree.at(Path::new(r"Users\me")), Some(me));
        assert_eq!(tree.at(Path::new(r"Users\none")), None);
        assert_eq!(tree.at(Path::new("")), Some(Tree::ROOT));
        // The last of the list, then the first.
        tree.remove(me);
        assert_eq!(tree.size(Tree::ROOT), (55, 2));
        assert_eq!(tree.children(users).collect::<Vec<_>>(), [other]);
        // Still being measured when it was removed.
        tree.grow(me, 999, 9);
        assert_eq!(tree.size(users), (55, 2));
        tree.set_own_files(users, 1, 1);
        assert_eq!(tree.size(Tree::ROOT), (51, 2));
        tree.remove(other);
        assert_eq!(tree.size(Tree::ROOT), (1, 1));
        assert_eq!(tree.children(users).count(), 0);
    }

    fn item(name: &str, folder: bool, bytes: u64, modified: u64) -> Item {
        Item {
            name: name.into(),
            folder,
            link: false,
            cloud: false,
            bytes,
            modified,
            hidden: false,
            system: false,
        }
    }

    #[test]
    fn hidden_items_and_endings_follow_the_choices() {
        let marked = |hidden, system| Item {
            hidden,
            system,
            ..item("nota.pdf.exe", false, 1, 1)
        };
        let all = StorageView::default();
        assert!(all.shows(&marked(true, true)));
        assert_eq!(all.name(&marked(false, false)), "nota.pdf.exe");
        let system = StorageView {
            hide_system: true,
            hide_extensions: true,
            ..all
        };
        assert!(system.shows(&marked(true, false)) && !system.shows(&marked(true, true)));
        // A folder with only the system mark (a custom icon) always shows.
        assert!(system.shows(&marked(false, true)));
        assert_eq!(system.name(&marked(false, false)), "nota.pdf");
        assert_eq!(system.name(&item("v1.2", true, 1, 1)), "v1.2");
        assert_eq!(system.name(&item(".gitignore", false, 1, 1)), ".gitignore");
        let hidden = StorageView {
            hide_hidden: true,
            ..all
        };
        assert!(!hidden.shows(&marked(true, false)) && !hidden.shows(&marked(true, true)));
    }

    #[test]
    fn blocks_fill_the_space_in_proportion() {
        let sizes = [600, 600, 400, 300, 200, 200, 100];
        let placed = blocks(&sizes, 600., 400.);
        assert_eq!(placed.len(), sizes.len());
        for ([left, top, width, height], size) in placed.iter().zip(sizes) {
            assert!((width * height - size as f32 * 100.).abs() < 1.);
            assert!(*left >= -0.1 && left + width <= 600.1);
            assert!(*top >= -0.1 && top + height <= 400.1);
        }
        for (at, a) in placed.iter().enumerate() {
            for b in &placed[at + 1..] {
                let apart =
                    |i: usize| a[i] + a[i + 2] <= b[i] + 0.1 || b[i] + b[i + 2] <= a[i] + 0.1;
                assert!(apart(0) || apart(1), "{a:?} {b:?}");
            }
        }
        assert!(blocks(&[], 10., 10.).is_empty() && blocks(&[1], 0., 10.).is_empty());
    }

    #[test]
    fn the_list_sorts_by_each_column() {
        let names = |view: StorageView| {
            let mut items = vec![
                item("b.txt", false, 5, 9),
                item("Zeta", true, 5, 1),
                item("alfa", true, 1, 5),
            ];
            sort(&mut items, view);
            items
                .iter()
                .map(|item| item.name.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let view = |sort, reversed| StorageView {
            sort,
            reversed,
            ..Default::default()
        };
        assert_eq!(
            names(view(StorageSort::Size, false)),
            ["b.txt", "Zeta", "alfa"]
        );
        assert_eq!(
            names(view(StorageSort::Size, true)),
            ["alfa", "b.txt", "Zeta"]
        );
        assert_eq!(
            names(view(StorageSort::Name, false)),
            ["alfa", "Zeta", "b.txt"]
        );
        assert_eq!(
            names(view(StorageSort::Name, true)),
            ["Zeta", "alfa", "b.txt"]
        );
        assert_eq!(
            names(view(StorageSort::Modified, false)),
            ["b.txt", "alfa", "Zeta"]
        );
    }

    #[test]
    fn windows_and_the_account_s_own_folders_are_left_alone() {
        let kept = [
            (OsString::from(r"C:\Windows"), true),
            (OsString::from(r"C:\Program Files"), true),
            (OsString::from(r"C:\Users\me"), false),
            (OsString::from(r"C:\Users\me\AppData\Local"), false),
        ];
        let can = |path: &str| can_change(Path::new(path), &kept);
        // As another program could write them on the clipboard.
        assert!(!can(r"C:\Giochi\..\Windows"));
        assert!(!can(r"\\?\C:\Windows"));
        assert!(!can(r"C:\Giochi\*"));
        for path in [
            r"C:\",
            r"C:\windows\system32",
            r"C:\Program Files\App",
            r"C:\Users",
            r"C:\Users\me",
            r"C:\Users\me\AppData",
            r"C:\pagefile.sys",
            r"D:\System Volume Information",
        ] {
            assert!(!can(path), "{path}");
        }
        for path in [
            r"C:\Users\me\Downloads\a.zip",
            r"C:\Users\me\AppData\Local\Old",
            r"C:\Windows.old",
            r"D:\Games",
            r"D:\Games\boot",
        ] {
            assert!(can(path), "{path}");
        }
    }

    #[test]
    fn names_windows_refuses_are_told_apart() {
        for name in ["", "  ", "a/b", "con", "LPT1.txt", "end.", "a?b"] {
            assert!(!valid_name(name), "{name}");
        }
        for name in ["note.txt", ".gitignore", "Console", "è qui"] {
            assert!(valid_name(name), "{name}");
        }
    }
}

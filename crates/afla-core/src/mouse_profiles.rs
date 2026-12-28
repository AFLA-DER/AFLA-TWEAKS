//! What the mouse does while a game or a program is open, and how it goes
//! back. `afla_system::mouse_watch` looks at the programs and tells the mouse.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::mouse::{Change, Dial, State};

pub const MOST_PROFILES: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    /// The program, or the folder of a game: what starts it is not always
    /// what plays it.
    pub file: PathBuf,
    pub folder: bool,
    pub off: bool,
    pub dpi: Option<u16>,
    pub dials: BTreeMap<Dial, u16>,
}

impl Profile {
    /// Whether an open program is this one. A single file is known by its
    /// name: an update can change its folder.
    fn is(&self, program: &Path) -> bool {
        is_program(program, &self.file, self.folder)
    }

    fn is_on(&self) -> bool {
        !self.off && !self.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.dpi.is_none() && self.dials.is_empty()
    }

    /// With the values the user has in the mouse now. `on`: the profile of
    /// the game open now, whose values are not the user's.
    pub fn starting_from(mut self, state: &State, on: Option<&Applied>) -> Self {
        let mut usual = state.clone();
        let on = on.filter(|on| on.mouse == state.name && on.set == state.profile);
        for before in on.map(|on| on.back(state)).unwrap_or_default() {
            match before {
                Change::Dial(dial, value) => drop(usual.dials.insert(dial, value)),
                Change::Stages(stages) => usual.stages = stages,
                Change::Colors(_) => {}
            }
        }
        self.dpi = usual.stage().map(|stage| usual.stages[stage][0]);
        usual.dials.remove(&Dial::Stage);
        self.dials = usual.dials;
        self
    }

    /// What has to change in the mouse, with what was there; not what is
    /// already so.
    pub fn changes(&self, state: &State) -> Vec<(Change, Change)> {
        if state.locked {
            return Vec::new();
        }
        let stages = self.dpi.and_then(|dpi| state.with_dpi(dpi));
        let dials = self
            .dials
            .iter()
            .map(|(dial, value)| Change::Dial(*dial, *value));
        (stages.map(Change::Stages).into_iter())
            .chain(dials)
            // On the cable there are fewer rates.
            .filter(|change| match change {
                Change::Dial(Dial::Rate, rate) => state.rates.contains(rate),
                _ => true,
            })
            .filter_map(|change| Some((change.before(state)?, change)))
            .filter(|(before, change)| before != change)
            .map(|(before, change)| (change, before))
            .collect()
    }
}

/// Whether an open program is the file chosen, or one inside the folder chosen.
pub fn is_program(program: &Path, file: &Path, folder: bool) -> bool {
    if folder {
        crate::processes::is_inside(program, file)
    } else {
        exe_name(program) == exe_name(file)
    }
}

/// The name of a program's file, in small letters.
fn exe_name(file: &Path) -> String {
    file.file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profiles {
    pub list: Vec<Profile>,
}

impl Profiles {
    pub fn from_json(text: &str) -> Self {
        let mut read: Self = serde_json::from_str(text).unwrap_or_default();
        let mut seen = Vec::new();
        read.list.retain(|one| {
            let file = one.file.to_string_lossy().to_lowercase();
            let new = !file.is_empty() && !seen.contains(&file) && seen.len() < MOST_PROFILES;
            seen.push(file);
            new
        });
        read
    }

    fn of(&self, program: &Path) -> Option<&Profile> {
        self.list.iter().find(|one| one.is_on() && one.is(program))
    }

    pub fn is_idle(&self) -> bool {
        !self.list.iter().any(Profile::is_on)
    }
}

/// A profile the mouse has now, saved to go back even after a power cut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied {
    pub profile: Profile,
    /// The mouse, and its set of settings.
    pub mouse: String,
    pub set: u8,
    /// What was changed and what was there.
    pub changes: Vec<(Change, Change)>,
}

impl Applied {
    /// What to put back: not what somebody has changed since.
    pub fn back(&self, state: &State) -> Vec<Change> {
        self.changes
            .iter()
            .filter(|(change, _)| change.before(state).as_ref() == Some(change))
            .map(|(_, before)| before.clone())
            .collect()
    }
}

/// The profile the user was last told about, so that each game is announced
/// once: not again when its profile is edited or the app starts again.
#[derive(Debug, Default)]
pub struct Told(Option<PathBuf>);

impl Told {
    /// Nothing to say of this one.
    pub fn knows(&mut self, applied: &Applied) {
        self.0 = Some(applied.profile.file.clone());
    }

    /// After each look: the profile to announce. `wanted`: a program with a
    /// profile is open. `pending`: the mouse didn't take all of it yet.
    pub fn news<'a>(
        &mut self,
        applied: Option<&'a Applied>,
        wanted: bool,
        pending: bool,
    ) -> Option<&'a Profile> {
        if !wanted {
            self.0 = None;
        }
        let applied = applied.filter(|_| wanted && !pending)?;
        if self.0.as_ref() == Some(&applied.profile.file) {
            return None;
        }
        self.knows(applied);
        Some(&applied.profile)
    }
}

/// What to do now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    /// The mouse as it was; another profile may follow.
    Restore,
    Apply(Profile),
}

/// `running` and `front` are the files of the open programs. The program in
/// front wins; behind it, the one already applied stays.
pub fn step(
    all: &Profiles,
    running: &[PathBuf],
    front: Option<&Path>,
    applied: Option<&Applied>,
) -> Step {
    let open = |one: &&Profile| one.is_on() && running.iter().any(|program| one.is(program));
    let now = applied.map(|applied| &applied.profile.file);
    let wanted = front
        .and_then(|front| all.of(front))
        .or_else(|| (all.list.iter()).find(|one| Some(&one.file) == now && open(one)))
        .or_else(|| all.list.iter().find(open));
    match (applied, wanted) {
        (None, None) => Step::Nothing,
        (Some(applied), Some(wanted)) if applied.profile == *wanted => Step::Nothing,
        (Some(_), _) => Step::Restore,
        (None, Some(wanted)) => Step::Apply(wanted.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(file: &str, rate: u16) -> Profile {
        Profile {
            file: file.into(),
            dials: [(Dial::Rate, rate)].into(),
            ..Default::default()
        }
    }

    fn state(rate: u16) -> State {
        State {
            name: String::new(),
            tried: true,
            on_cable: false,
            battery: None,
            profile: 1,
            dials: [(Dial::Rate, rate), (Dial::Stage, 1)].into(),
            stages: vec![[1600, 1600], [400, 400]],
            colors: None,
            rates: crate::mouse::rates(false).to_vec(),
            dpi: crate::mouse::DPI,
            most_stages: 6,
            locked: false,
        }
    }

    #[test]
    fn a_new_profile_starts_from_what_the_mouse_has() {
        let new = Profile::default().starting_from(&state(1000), None);
        assert_eq!(new.dpi, Some(1600));
        assert_eq!(new.dials, [(Dial::Rate, 1000)].into());
        // It changes nothing until the user does.
        assert!(new.changes(&state(1000)).is_empty());
        // A game is open, with a mouse of its own.
        let mut game = profile("game.exe", 8000);
        game.dpi = Some(800);
        let mut playing = state(8000);
        playing.stages[0] = [800, 800];
        let on = Applied {
            changes: game.changes(&state(1000)),
            profile: game,
            mouse: String::new(),
            set: 1,
        };
        assert_eq!(Profile::default().starting_from(&playing, Some(&on)), new);
    }

    #[test]
    fn a_game_has_its_own_mouse_and_then_all_goes_back() {
        let mut game = profile(r"D:\Games\Apex\r5apex_dx12.exe", 8000);
        game.dpi = Some(800);
        let all = Profiles {
            list: vec![game.clone()],
        };
        let open: [PathBuf; 2] = [
            r"C:\Windows\explorer.exe".into(),
            r"E:\R5Apex_dx12.exe".into(),
        ];
        assert_eq!(step(&all, &open[..1], None, None), Step::Nothing);
        assert_eq!(step(&all, &open, None, None), Step::Apply(game.clone()));

        let mut now = state(1000);
        let changes = game.changes(&now);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].0, Change::Stages(vec![[800, 800], [400, 400]]));
        assert_eq!(
            changes[1],
            (
                Change::Dial(Dial::Rate, 8000),
                Change::Dial(Dial::Rate, 1000)
            )
        );
        let applied = Applied {
            profile: game,
            mouse: "a".into(),
            set: 1,
            changes,
        };
        assert_eq!(step(&all, &open, None, Some(&applied)), Step::Nothing);
        assert_eq!(step(&all, &open[..1], None, Some(&applied)), Step::Restore);

        // The user has chosen another rate meanwhile: it stays.
        now.dials.insert(Dial::Rate, 2000);
        now.stages[0] = [800, 800];
        assert_eq!(
            applied.back(&now),
            [Change::Stages(vec![[1600, 1600], [400, 400]])]
        );
    }

    #[test]
    fn the_program_in_front_wins() {
        let all = Profiles {
            list: vec![profile("a.exe", 1000), profile("B.exe", 4000)],
        };
        let open: [PathBuf; 2] = ["a.exe".into(), "b.exe".into()];
        let applied = |at: usize| Applied {
            profile: all.list[at].clone(),
            mouse: String::new(),
            set: 1,
            changes: Vec::new(),
        };
        let is_b = Step::Apply(all.list[1].clone());
        assert_eq!(step(&all, &open, Some(Path::new("b.exe")), None), is_b);
        assert_eq!(
            step(&all, &open, Some(Path::new("b.exe")), Some(&applied(0))),
            Step::Restore
        );
        // Another program in front changes nothing.
        assert_eq!(
            step(&all, &open, Some(Path::new("c.exe")), Some(&applied(1))),
            Step::Nothing
        );
        let mut changed = all.clone();
        changed.list[1].dials.insert(Dial::Rate, 8000);
        assert_eq!(
            step(&changed, &open, None, Some(&applied(1))),
            Step::Restore
        );
        changed.list[1].off = true;
        assert_eq!(
            step(&changed, &open, None, Some(&applied(1))),
            Step::Restore
        );
    }

    #[test]
    fn each_game_is_announced_once() {
        let applied = |file: &str, rate| Applied {
            profile: profile(file, rate),
            mouse: String::new(),
            set: 1,
            changes: Vec::new(),
        };
        let (a, b) = (applied("a.exe", 1000), applied("b.exe", 4000));
        let mut told = Told::default();
        assert_eq!(told.news(None, false, false), None);
        // The mouse sleeps, then takes it.
        assert_eq!(told.news(Some(&a), true, true), None);
        assert_eq!(told.news(Some(&a), true, false), Some(&a.profile));
        assert_eq!(told.news(Some(&a), true, false), None);
        // Edited while the game is open: put back, then given again.
        assert_eq!(told.news(None, true, false), None);
        assert_eq!(told.news(Some(&applied("a.exe", 2000)), true, false), None);
        // Another game, then the first one again.
        assert_eq!(told.news(Some(&b), true, false), Some(&b.profile));
        assert_eq!(told.news(Some(&a), true, false), Some(&a.profile));
        // Closed and opened again.
        assert_eq!(told.news(None, false, false), None);
        assert_eq!(told.news(Some(&a), true, false), Some(&a.profile));
        // The app started again with the game open.
        let mut told = Told::default();
        told.knows(&a);
        assert_eq!(told.news(Some(&a), true, false), None);
    }

    #[test]
    fn a_game_can_be_known_by_its_folder() {
        let mut game = profile(r"D:\Games\Apex", 8000);
        game.folder = true;
        let all = Profiles {
            list: vec![game.clone()],
        };
        let open: [PathBuf; 1] = [r"d:\games\apex\bin\play.exe".into()];
        assert_eq!(step(&all, &open, None, None), Step::Apply(game));
        let other: [PathBuf; 1] = [r"d:\games\apex 2\play.exe".into()];
        assert_eq!(step(&all, &other, None, None), Step::Nothing);
    }

    #[test]
    fn a_rate_the_cable_does_not_have_is_left_out() {
        let mut now = state(1000);
        assert_eq!(profile("a.exe", 1000).changes(&now), []);
        now.on_cable = true;
        now.rates = crate::mouse::rates(true).to_vec();
        assert_eq!(profile("a.exe", 8000).changes(&now), []);
    }

    #[test]
    fn a_file_changed_by_hand() {
        let text = r#"{"list":[{"file":"a.exe","dpi":800},{"file":"A.EXE"},{"name":"x"}]}"#;
        let read = Profiles::from_json(text);
        assert_eq!(read.list.len(), 1);
        assert!(!read.is_idle());
        let written = serde_json::to_string(&read).unwrap();
        assert_eq!(Profiles::from_json(&written), read);
        assert!(Profiles::from_json("?").is_idle());
    }
}

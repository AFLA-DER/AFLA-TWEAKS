//! Windows' power plans (powrprof.dll): the plans, every setting with Windows'
//! own words, and the changes the Power page asks for. Windows lets a normal
//! account do all of it.

use afla_core::power::{Suggested, Supply};

pub use imp::{copy, delete, groups, plans, rename, set, use_plan, values};

/// Gives `plan` the values of a suggested one. Not every PC has every setting,
/// nor every choice of it. Those already right are written too, so the
/// plan has them of its own.
pub fn fill(plan: &str, which: Suggested) -> Result<(), String> {
    let groups = groups(plan)?;
    let settings: Vec<_> = groups.iter().flat_map(|group| &group.settings).collect();
    for (group, id, values) in which.wanted() {
        let there = (settings.iter()).find(|one| one.group == group && one.id == id);
        for (supply, value) in Supply::BOTH.into_iter().zip(values) {
            if there.is_some_and(|one| one.allows(value)) {
                set(plan, group, id, supply, value)?;
            }
        }
    }
    Ok(())
}

/// A plan, a group, a setting, and its value plugged in and on battery.
pub type Value = (String, String, String, [u32; 2]);

/// Whether this PC can run on a battery.
pub fn has_battery() -> bool {
    imp::has_battery()
}

/// How full the battery is, 0 to 100. `None` without one.
#[cfg(windows)]
pub(crate) fn charge() -> Option<u8> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut found = SYSTEM_POWER_STATUS::default();
    // SAFETY: the structure lives until the call returns.
    unsafe { GetSystemPowerStatus(&mut found) }.ok()?;
    // 255: Windows doesn't know.
    Some(found.BatteryLifePercent).filter(|percent| *percent <= 100)
}

#[cfg(not(windows))]
mod imp {
    use afla_core::power::{Group, Plan, Supply};

    pub fn has_battery() -> bool {
        false
    }
    pub fn plans() -> Result<Vec<Plan>, String> {
        Err("Windows only".into())
    }
    pub fn groups(_: &str) -> Result<Vec<Group>, String> {
        Err("Windows only".into())
    }
    pub fn values(_: &[Plan]) -> Result<Vec<super::Value>, String> {
        Err("Windows only".into())
    }
    pub fn use_plan(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn set(_: &str, _: &str, _: &str, _: Supply, _: u32) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn copy(_: &str, _: &str) -> Result<String, String> {
        Err("Windows only".into())
    }
    pub fn rename(_: &str, _: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn delete(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
}

#[cfg(windows)]
mod imp {
    use afla_core::power::{Group, Plan, Setting, Supply, Values};
    use windows::Win32::Foundation::{HLOCAL, LocalFree, WIN32_ERROR};
    use windows::Win32::System::Power::{
        ACCESS_INDIVIDUAL_SETTING, ACCESS_SCHEME, ACCESS_SUBGROUP, GetPwrCapabilities,
        POWER_DATA_ACCESSOR, PowerDeleteScheme, PowerDuplicateScheme, PowerEnumerate,
        PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerReadDescription,
        PowerReadFriendlyName, PowerReadPossibleFriendlyName, PowerReadSettingAttributes,
        PowerReadValueIncrement, PowerReadValueMax, PowerReadValueMin,
        PowerReadValueUnitsSpecifier, PowerSetActiveScheme, PowerWriteACValueIndex,
        PowerWriteDCValueIndex, PowerWriteFriendlyName, SYSTEM_POWER_CAPABILITIES,
    };
    use windows::core::GUID;

    /// Settings outside every group ("require a password on wakeup").
    const NO_GROUP: GUID = GUID::from_u128(0xfea3413e_7e05_4911_9a71_700331f1c294);
    /// `POWER_ATTRIBUTE_HIDE`
    const HIDDEN: u32 = 1;
    /// More choices or settings than this isn't a real list.
    const MOST: u32 = 512;

    fn ok(status: WIN32_ERROR) -> Result<(), String> {
        status
            .ok()
            .map_err(|error| error.message().trim().to_string())
    }

    fn guid(text: &str) -> Result<GUID, String> {
        let digits: String = text.chars().filter(|c| *c != '-').collect();
        (digits.len() == 32)
            .then(|| u128::from_str_radix(&digits, 16).ok())
            .flatten()
            .map(GUID::from_u128)
            .ok_or_else(|| "not a power plan".to_string())
    }

    fn text(id: &GUID) -> String {
        format!("{id:?}").to_lowercase()
    }

    pub fn has_battery() -> bool {
        let mut found = SYSTEM_POWER_CAPABILITIES::default();
        // SAFETY: the structure lives until the call returns.
        let read = unsafe { GetPwrCapabilities(&mut found) };
        read && found.SystemBatteriesPresent
    }

    /// Everything of one kind below a plan and a group, in Windows' order.
    fn every(plan: Option<&GUID>, group: Option<&GUID>, kind: POWER_DATA_ACCESSOR) -> Vec<GUID> {
        (0..MOST)
            .map_while(|index| {
                let mut found = GUID::default();
                let mut size = size_of::<GUID>() as u32;
                // SAFETY: the buffer is a GUID and `size` says so.
                let status = unsafe {
                    PowerEnumerate(
                        None,
                        plan.map(std::ptr::from_ref),
                        group.map(std::ptr::from_ref),
                        kind,
                        index,
                        Some((&raw mut found).cast()),
                        &mut size,
                    )
                };
                status.is_ok().then_some(found)
            })
            .collect()
    }

    /// A text of powrprof: asked twice, for its size in bytes and then for it.
    fn words(read: impl Fn(Option<*mut u8>, *mut u32) -> WIN32_ERROR) -> Option<String> {
        let mut bytes = 0u32;
        let _ = read(None, &mut bytes);
        if bytes < 2 {
            return None;
        }
        let mut units = vec![0u16; bytes.div_ceil(2) as usize];
        read(Some(units.as_mut_ptr().cast()), &mut bytes)
            .is_ok()
            .then(|| {
                let end = units.iter().position(|c| *c == 0).unwrap_or(units.len());
                String::from_utf16_lossy(&units[..end])
            })
    }

    fn name(plan: Option<&GUID>, group: Option<&GUID>, setting: Option<&GUID>) -> Option<String> {
        let [plan, group, setting] =
            [plan, group, setting].map(|guid| guid.map(std::ptr::from_ref));
        // SAFETY: `words` gives a buffer of the size it says.
        words(|into, size| unsafe { PowerReadFriendlyName(None, plan, group, setting, into, size) })
            .filter(|name| !name.is_empty())
    }

    fn description(
        plan: Option<&GUID>,
        group: Option<&GUID>,
        setting: Option<&GUID>,
    ) -> Option<String> {
        let [plan, group, setting] =
            [plan, group, setting].map(|guid| guid.map(std::ptr::from_ref));
        // SAFETY: as in `name`.
        words(|into, size| unsafe { PowerReadDescription(None, plan, group, setting, into, size) })
    }

    fn active() -> Result<GUID, String> {
        let mut plan: *mut GUID = std::ptr::null_mut();
        // SAFETY: Windows allocates the GUID, read once and freed here.
        unsafe {
            ok(PowerGetActiveScheme(None, &mut plan))?;
            let found = *plan;
            LocalFree(Some(HLOCAL(plan.cast())));
            Ok(found)
        }
    }

    pub fn plans() -> Result<Vec<Plan>, String> {
        let now = active()?;
        Ok(every(None, None, ACCESS_SCHEME)
            .iter()
            .map(|plan| Plan {
                id: text(plan),
                name: name(Some(plan), None, None).unwrap_or_else(|| text(plan)),
                description: description(Some(plan), None, None).unwrap_or_default(),
                active: *plan == now,
            })
            .collect())
    }

    /// Every group of a plan with its settings; those outside every group last.
    pub fn groups(plan: &str) -> Result<Vec<Group>, String> {
        let plan = guid(plan)?;
        let mut ids = every(Some(&plan), None, ACCESS_SUBGROUP);
        ids.retain(|group| *group != NO_GROUP);
        ids.push(NO_GROUP);
        Ok(ids
            .iter()
            .map(|group| Group {
                id: text(group),
                name: name(None, Some(group), None).unwrap_or_default(),
                settings: every(Some(&plan), Some(group), ACCESS_INDIVIDUAL_SETTING)
                    .iter()
                    .filter_map(|setting| read(&plan, group, setting))
                    .collect(),
            })
            .filter(|group| !group.settings.is_empty())
            .collect())
    }

    /// The numbers of these plans and nothing else: names, descriptions and
    /// limits take most of the time `groups` needs. Every plan has the same
    /// settings, and listing them is slow too: once is enough.
    pub fn values(plans: &[Plan]) -> Result<Vec<super::Value>, String> {
        let ids: Vec<GUID> = (plans.iter())
            .map(|plan| guid(&plan.id))
            .collect::<Result<_, _>>()?;
        let first = ids.first();
        let mut groups = every(first, None, ACCESS_SUBGROUP);
        if !groups.contains(&NO_GROUP) {
            groups.push(NO_GROUP);
        }
        let mut all = Vec::new();
        for group in &groups {
            for setting in every(first, Some(group), ACCESS_INDIVIDUAL_SETTING) {
                for (plan, id) in plans.iter().zip(&ids) {
                    if let Some(now) = now(id, group, &setting) {
                        all.push((plan.id.clone(), text(group), text(&setting), now));
                    }
                }
            }
        }
        Ok(all)
    }

    /// Plugged in, then on battery; none for a setting without a number.
    fn now(plan: &GUID, group: &GUID, setting: &GUID) -> Option<[u32; 2]> {
        let ids = (
            Some(std::ptr::from_ref(group)),
            Some(std::ptr::from_ref(setting)),
        );
        let plan: *const GUID = plan;
        let mut now = [0u32; 2];
        // SAFETY: GUIDs and numbers live until each call returns.
        unsafe {
            PowerReadACValueIndex(None, Some(plan), ids.0, ids.1, &mut now[0])
                .is_ok()
                .then_some(())?;
            if PowerReadDCValueIndex(None, Some(plan), ids.0, ids.1, &mut now[1]) != 0 {
                now[1] = now[0];
            }
        }
        Some(now)
    }

    /// One without a name or without numbers isn't for the user.
    fn read(plan: &GUID, group: &GUID, setting: &GUID) -> Option<Setting> {
        let ids = (
            Some(std::ptr::from_ref(group)),
            Some(std::ptr::from_ref(setting)),
        );
        let now = now(plan, group, setting)?;
        Some(Setting {
            group: text(group),
            id: text(setting),
            name: name(None, Some(group), Some(setting))?,
            description: description(None, Some(group), Some(setting)).unwrap_or_default(),
            // SAFETY: as above.
            hidden: unsafe { PowerReadSettingAttributes(ids.0, ids.1) } & HIDDEN != 0,
            values: allowed(ids)?,
            now,
        })
    }

    fn allowed(ids: (Option<*const GUID>, Option<*const GUID>)) -> Option<Values> {
        let (mut min, mut max, mut step) = (0u32, 0u32, 1u32);
        // SAFETY: as in `read`; a setting with named choices has no limits.
        let range = unsafe {
            PowerReadValueMin(None, ids.0, ids.1, &mut min).is_ok()
                && PowerReadValueMax(None, ids.0, ids.1, &mut max).is_ok()
        };
        if range && max > min {
            // SAFETY: as above.
            unsafe {
                let _ = PowerReadValueIncrement(None, ids.0, ids.1, &mut step);
            }
            return Some(Values::Range {
                min,
                max,
                step: step.max(1),
                // SAFETY: `words` gives a buffer of the size it says.
                unit: words(|into, size| unsafe {
                    PowerReadValueUnitsSpecifier(None, ids.0, ids.1, into, size)
                })
                .unwrap_or_default(),
            });
        }
        let choices: Vec<(u32, String)> = (0..MOST)
            .map_while(|index| {
                // SAFETY: as above.
                let name = words(|into, size| unsafe {
                    PowerReadPossibleFriendlyName(None, ids.0, ids.1, index, into, size)
                })?;
                Some((index, name))
            })
            .collect();
        (choices.len() > 1).then_some(Values::Choices(choices))
    }

    pub fn use_plan(plan: &str) -> Result<(), String> {
        let plan = guid(plan)?;
        // SAFETY: the GUID lives until the call returns.
        ok(unsafe { PowerSetActiveScheme(None, Some(&plan)) })
    }

    pub fn set(
        plan: &str,
        group: &str,
        setting: &str,
        supply: Supply,
        value: u32,
    ) -> Result<(), String> {
        let (plan, group, setting) = (guid(plan)?, guid(group)?, guid(setting)?);
        // SAFETY: the GUIDs live until the calls return.
        unsafe {
            ok(match supply {
                Supply::PluggedIn => {
                    PowerWriteACValueIndex(None, &plan, Some(&group), Some(&setting), value)
                }
                Supply::Battery => WIN32_ERROR(PowerWriteDCValueIndex(
                    None,
                    &plan,
                    Some(&group),
                    Some(&setting),
                    value,
                )),
            })?;
            // The plan in use takes the new value once it is chosen again.
            if active()? == plan {
                ok(PowerSetActiveScheme(None, Some(&plan)))?;
            }
        }
        Ok(())
    }

    /// A new plan like `plan`, with another name. Returns its GUID.
    pub fn copy(plan: &str, name: &str) -> Result<String, String> {
        let plan = guid(plan)?;
        let mut new: *mut GUID = std::ptr::null_mut();
        // SAFETY: with a null pointer Windows allocates the new GUID, read
        // once and freed here.
        let id = unsafe {
            ok(PowerDuplicateScheme(None, &plan, &mut new))?;
            let found = *new;
            LocalFree(Some(HLOCAL(new.cast())));
            text(&found)
        };
        // Without its name it would look like the plan it comes from.
        if let Err(error) = rename(&id, name) {
            let _ = delete(&id);
            return Err(error);
        }
        Ok(id)
    }

    pub fn rename(plan: &str, name: &str) -> Result<(), String> {
        let plan = guid(plan)?;
        let bytes: Vec<u8> = name
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        // SAFETY: the text ends with a zero and goes with its size.
        ok(unsafe { PowerWriteFriendlyName(None, &plan, None, None, &bytes) })
    }

    /// Windows refuses to delete the plan in use.
    pub fn delete(plan: &str) -> Result<(), String> {
        let plan = guid(plan)?;
        // SAFETY: the GUID lives until the call returns.
        ok(unsafe { PowerDeleteScheme(None, &plan) })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn guids_go_and_come_back() {
            let balanced = afla_core::power::BALANCED;
            assert_eq!(text(&guid(balanced).unwrap()), balanced);
            for wrong in ["", "381b4222", "381b4222-f694-41f0-9685-ff5bb260df2z"] {
                assert!(guid(wrong).is_err(), "{wrong}");
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use afla_core::power::{BALANCED, FIRST, Suggested};

    /// What this PC says; it only reads.
    #[test]
    #[ignore = "reads this PC's power plans"]
    fn what_this_pc_says() {
        let plans = super::plans().unwrap();
        println!("{plans:#?}\nbattery: {}", super::has_battery());
        let active = plans.iter().find(|plan| plan.active).unwrap();
        let since = std::time::Instant::now();
        let groups = super::groups(&active.id).unwrap();
        println!("read in {:?}", since.elapsed());
        for group in &groups {
            println!("{} ({})", group.name, group.id);
            for setting in &group.settings {
                println!(
                    "   {}{} = {:?} {:?}",
                    setting.name,
                    if setting.hidden { " [hidden]" } else { "" },
                    setting.now,
                    setting.values
                );
            }
        }
        let find = |group: &str, id: &str| {
            groups
                .iter()
                .find(|found| found.id == group)
                .and_then(|found| found.settings.iter().find(|setting| setting.id == id))
        };
        for (group, id) in FIRST {
            println!("{id}: {}", find(group, id).is_some());
        }
    }

    /// Makes each plan, reads it back and deletes it: the one in use stays.
    #[test]
    #[ignore = "makes three power plans on this PC and deletes them"]
    fn the_suggested_plans_take_their_values() {
        let before = super::plans().unwrap();
        for which in Suggested::ALL {
            let plan = super::copy(BALANCED, which.name()).unwrap();
            let filled = super::fill(&plan, which);
            let groups = super::groups(&plan);
            let listed = super::plans().unwrap().iter().any(|one| one.id == plan);
            super::delete(&plan).unwrap();
            filled.unwrap();
            assert!(
                listed,
                "{} is not on the list when not in use",
                which.name()
            );
            let groups = groups.unwrap();
            let settings: Vec<_> = groups.iter().flat_map(|group| &group.settings).collect();
            println!("{}", which.name());
            for (group, id, wanted) in which.wanted() {
                match (settings.iter()).find(|one| one.group == group && one.id == id) {
                    Some(one) => {
                        println!("   {} = {:?}", one.name, one.now);
                        assert_eq!(one.now, wanted, "{}", one.name);
                    }
                    None => println!("   not on this PC: {id}"),
                }
            }
        }
        assert_eq!(super::plans().unwrap(), before);
    }
}

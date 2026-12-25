//! Which of Windows' color filters (Accessibility) is on, for who does not
//! tell some colors apart. Read only: Windows' own command for its shortcut
//! turns the filter on if off and off if on, and leaves `Active` as it was.
//! Tried on 25/12/2026, it left the filter on with `Active` at 0, so the page
//! opens Windows' settings instead.

/// Windows' filters, in the order of its numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Gray,
    Inverted,
    GrayInverted,
    /// Deuteranopia.
    GreenWeak,
    /// Protanopia.
    RedWeak,
    /// Tritanopia.
    BlueYellow,
}

const ALL: [Filter; 6] = [
    Filter::Gray,
    Filter::Inverted,
    Filter::GrayInverted,
    Filter::GreenWeak,
    Filter::RedWeak,
    Filter::BlueYellow,
];

/// The filter that is on. `running`: the accessibility tools Windows has on,
/// by comma; `active`: its setting, that can be behind; `kinds`: the filter in
/// use and the chosen one. Without either, the first one is the default.
fn on(
    running: &str,
    active: Option<u32>,
    kinds: [Option<u32>; 2],
) -> Result<Option<Filter>, String> {
    let listed = running
        .split(',')
        .any(|tool| tool.trim().eq_ignore_ascii_case("colorfiltering"));
    if !listed && active.unwrap_or(0) == 0 {
        return Ok(None);
    }
    let kind = kinds[0].or(kinds[1]).unwrap_or(0);
    let filter = ALL.get(kind as usize).copied();
    filter.map(Some).ok_or(format!("unknown filter {kind}"))
}

/// The filter that is on now, if any.
#[cfg(windows)]
pub fn read() -> Result<Option<Filter>, String> {
    const KEY: &str = r"Software\Microsoft\ColorFiltering";
    const TOOLS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Accessibility";
    const IN_USE: &str =
        r"Software\Microsoft\Windows NT\CurrentVersion\Accessibility\ATConfig\colorfiltering";
    use crate::tweaks::{read_dword, read_text};
    on(
        &read_text(TOOLS, "Configuration")?.unwrap_or_default(),
        read_dword(KEY, "Active")?,
        [
            read_dword(IN_USE, "FilterType")?,
            read_dword(KEY, "FilterType")?,
        ],
    )
}

#[cfg(not(windows))]
pub fn read() -> Result<Option<Filter>, String> {
    Err("Windows only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_filter_that_is_on_counts() {
        let set = |active, kind| on("", active, [None, kind]);
        assert_eq!(set(None, None), Ok(None));
        assert_eq!(set(Some(0), Some(3)), Ok(None));
        assert_eq!(set(Some(1), None), Ok(Some(Filter::Gray)));
        assert_eq!(set(Some(1), Some(5)), Ok(Some(Filter::BlueYellow)));
        // A number of a later Windows: on, but which one is not known.
        assert!(set(Some(1), Some(9)).is_err());
    }

    /// As it was found on 25/12/2026, after Windows' command.
    #[test]
    fn a_running_filter_counts_even_with_its_setting_off() {
        let now = on("magnifier,colorfiltering", Some(0), [Some(3), Some(0)]);
        assert_eq!(now, Ok(Some(Filter::GreenWeak)));
        assert_eq!(on("magnifier", Some(0), [None, Some(3)]), Ok(None));
    }
}

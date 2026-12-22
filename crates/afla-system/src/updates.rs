//! Asks GitHub for the latest release, with the `curl.exe` that ships with
//! Windows 10 and 11 (no network library in the app). Called only with
//! automatic updates, or when the user clicks "Check now"; it sends nothing
//! but the request itself.

use std::process::Command;

/// Most time the check may take, in seconds.
const TIMEOUT_SECS: &str = "10";

/// The body of a GET to `url` (a GitHub "latest release" address), or why it failed.
pub fn fetch(url: &str) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("only https addresses are allowed".into());
    }
    let mut command = Command::new("curl.exe");
    command.args([
        "--silent",
        "--show-error",
        "--fail",
        "--location",
        "--max-time",
        TIMEOUT_SECS,
        "--user-agent",
        "AFLA-TWEAKS-update-check",
        "--header",
        "Accept: application/vnd.github+json",
        url,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// No console window flashes while curl runs.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

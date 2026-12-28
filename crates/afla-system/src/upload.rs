//! One connection of the network test's upload, with Windows' own HTTP
//! (WinHTTP), which says how much of what is sent reached the other side.
//! What a program hands over is not that: it can wait on the PC for seconds.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_CONNECTION_STATS_V0,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryOption,
    WinHttpSendRequest, WinHttpSetTimeouts, WinHttpWriteData,
};
use windows::Win32::Networking::WinSock::TCP_INFO_v0;
use windows::core::{HSTRING, PCWSTR, w};

/// One of WinHTTP's three kinds of handles, closed when it is dropped.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Option<Self> {
        (!handle.is_null()).then_some(Self(handle))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by `new`'s caller, and closed only here.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn stats(request: &Handle) -> Option<TCP_INFO_v0> {
    let mut stats = TCP_INFO_v0::default();
    let mut size = size_of::<TCP_INFO_v0>() as u32;
    // SAFETY: the structure this option fills, with its size.
    unsafe {
        WinHttpQueryOption(
            request.0,
            WINHTTP_OPTION_CONNECTION_STATS_V0,
            Some((&raw mut stats).cast()),
            &mut size,
        )
    }
    .ok()?;
    Some(stats)
}

/// How much of `sent` the other side has: not what is on its way, nor what
/// Windows still keeps. What it sends twice counts once.
fn arrived(sent: u64, stats: &TCP_INFO_v0) -> u64 {
    (sent.min(stats.BytesOut)).saturating_sub(stats.BytesInFlight.into())
}

/// Sends `piece` made-up bytes to `path` until `over`, and adds to `moved`
/// those the other side has received. `None`: it stopped before the end.
pub fn send(
    host: &str,
    path: &str,
    piece: u32,
    moved: &AtomicU64,
    over: &AtomicBool,
) -> Option<()> {
    const WAIT_MS: i32 = 5000;
    const LOOK: Duration = Duration::from_millis(50);
    let zeros = [0u8; 16 * 1024];
    // SAFETY: the texts live until each call returns, and the handles until
    // the end, closed from the last one.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            PCWSTR::null(),
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, WAIT_MS, WAIT_MS, WAIT_MS, WAIT_MS).ok()?;
        let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            w!("POST"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let kind: Vec<u16> = "Content-Type: application/octet-stream"
            .encode_utf16()
            .collect();
        WinHttpSendRequest(request.0, Some(&kind), None, 0, piece, 0).ok()?;
        let (mut sent, mut before) = (0, 0);
        let mut looked = Instant::now();
        // Handing it over ends before the last of it arrives.
        while before < piece.into() {
            if over.load(Ordering::Relaxed) {
                return None;
            }
            let size = (piece - sent).min(zeros.len() as u32);
            if size == 0 {
                std::thread::sleep(LOOK / 5);
            } else {
                let data = Some(zeros.as_ptr().cast());
                let mut written = 0;
                WinHttpWriteData(request.0, data, size, &mut written).ok()?;
                sent += written;
            }
            if looked.elapsed() >= LOOK {
                looked = Instant::now();
                let now = arrived(sent.into(), &stats(&request)?).max(before);
                moved.fetch_add(now - before, Ordering::Relaxed);
                before = now;
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "sends 2 MB to the test's server"]
    fn all_of_a_piece_is_counted_to_its_end() {
        let moved = AtomicU64::new(0);
        let (host, path) = ("speed.cloudflare.com", "/__up");
        let since = Instant::now();
        let end = send(host, path, 2_000_000, &moved, &AtomicBool::new(false));
        println!("{end:?} in {:?}", since.elapsed());
        assert!(end.is_some());
        assert_eq!(moved.load(Ordering::Relaxed), 2_000_000);
    }

    #[test]
    fn only_what_arrived_counts() {
        let stats = |out, flying| TCP_INFO_v0 {
            BytesOut: out,
            BytesInFlight: flying,
            ..Default::default()
        };
        // Some went twice, or is the connection's own.
        assert_eq!(arrived(1000, &stats(1100, 200)), 800);
        // Some still waits on this PC.
        assert_eq!(arrived(1000, &stats(600, 200)), 400);
        assert_eq!(arrived(0, &stats(900, 200)), 0);
    }
}

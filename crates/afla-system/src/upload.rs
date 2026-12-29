//! One connection of the network test's upload. Windows says how much of what
//! is sent reached the other side. What a program hands over is not that: it
//! can wait on the PC for seconds.

use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::os::windows::io::AsRawSocket;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinSock::{
    LINGER, SIO_TCP_INFO, SO_LINGER, SOCKET, SOL_SOCKET, TCP_INFO_v0, WSAIoctl, setsockopt,
};

fn socket(stream: &TcpStream) -> SOCKET {
    SOCKET(stream.as_raw_socket() as usize)
}

fn stats(stream: &TcpStream) -> Option<TCP_INFO_v0> {
    let version = 0u32;
    let mut stats = TCP_INFO_v0::default();
    let mut size = 0;
    // SAFETY: the version asked for and the structure it fills, with their
    // sizes; the socket is open as long as `stream`.
    let failed = unsafe {
        WSAIoctl(
            socket(stream),
            SIO_TCP_INFO,
            Some((&raw const version).cast()),
            size_of::<u32>() as u32,
            Some((&raw mut stats).cast()),
            size_of::<TCP_INFO_v0>() as u32,
            &mut size,
            None,
            None,
        )
    };
    (failed == 0).then_some(stats)
}

/// Once closed, what still waits on this PC is thrown away: it would slow
/// down what the test measures next.
fn drop_the_rest(stream: &TcpStream) {
    let now = LINGER {
        l_onoff: 1,
        l_linger: 0,
    };
    // SAFETY: reads as many bytes as the structure has.
    let bytes =
        unsafe { std::slice::from_raw_parts((&raw const now).cast::<u8>(), size_of::<LINGER>()) };
    // SAFETY: the socket is open as long as `stream`.
    unsafe { setsockopt(socket(stream), SOL_SOCKET, SO_LINGER, Some(bytes)) };
}

/// How much of `sent` the other side has: not what is on its way, nor what
/// Windows still keeps. What it sends twice counts once.
fn arrived(sent: u64, stats: &TCP_INFO_v0) -> u64 {
    (sent.min(stats.BytesOut)).saturating_sub(stats.BytesInFlight.into())
}

/// Sends `piece` made-up bytes to `path` until `over`, and adds to `moved`
/// those the other side has received. `None`: it stopped before the end.
/// They are all zeros, so they travel without encryption.
pub fn send(
    host: &str,
    path: &str,
    piece: u32,
    moved: &AtomicU64,
    over: &AtomicBool,
) -> Option<()> {
    const WAIT: Duration = Duration::from_secs(5);
    const LOOK: Duration = Duration::from_millis(50);
    let zeros = [0u8; 16 * 1024];
    let mut stream = ((host, 80).to_socket_addrs().ok()?)
        .find_map(|address| TcpStream::connect_timeout(&address, WAIT).ok())?;
    stream.set_write_timeout(Some(WAIT)).ok()?;
    drop_the_rest(&stream);
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/octet-stream\r\n\
         Content-Length: {piece}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).ok()?;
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
            sent += stream.write(&zeros[..size as usize]).ok()? as u32;
        }
        if looked.elapsed() >= LOOK {
            looked = Instant::now();
            let now = arrived(sent.into(), &stats(&stream)?).max(before);
            moved.fetch_add(now - before, Ordering::Relaxed);
            before = now;
        }
    }
    Some(())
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

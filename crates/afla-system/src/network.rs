//! Measures the connection for the Network page (PRD §6.8): pings as
//! Windows' own `ping` sends them, downloads (with Windows' curl) and uploads
//! of made-up bytes to Cloudflare's speed test, questions to DNS servers.
//! Nothing here needs the administrator, and nothing runs until asked.

use std::io::Read;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use afla_core::network::{
    DnsTime, Link, PUBLIC_DNS, Pings, Report, dns_answered, dns_in_use, dns_query, dns_to_compare,
    median,
};

/// The address the pings go to: Cloudflare's, like the speed test's server.
const TARGET: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);
const HOST: &str = "speed.cloudflare.com";
/// One request for each connection, and as many connections as a browser opens.
const PIECE: u64 = 50_000_000;
const CONNECTIONS: usize = 6;
/// A direction is measured for this long, or until this many bytes.
const TRANSFER: Duration = Duration::from_secs(8);
const MOST_DOWN: u64 = 400_000_000;
const MOST_UP: u64 = 200_000_000;
/// How often the transfer is looked at.
const LOOK: Duration = Duration::from_millis(200);
/// The first looks, a second of them, say no speed: the connections open, and
/// what is sent still fills the PC's own buffers.
const OPENING: usize = 5;
const PINGS: usize = 100;
/// Names every DNS server is asked for.
const NAMES: [&str; 4] = [
    "example.com",
    "wikipedia.org",
    "microsoft.com",
    "google.com",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ping,
    Download,
    Upload,
    Dns,
}

/// What the page shows while the test runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub phase: Phase,
    /// Megabits per second now, in the two transfers.
    pub speed: Option<f32>,
}

/// The whole test, about half a minute. `None`: stopped.
pub fn test(stop: &AtomicBool, tell: impl Fn(Step) + Sync) -> Option<Report> {
    let stopped = || stop.load(Ordering::Relaxed);
    let step = |phase, speed| tell(Step { phase, speed });
    let mut report = Report {
        link: link(),
        ..Report::default()
    };
    step(Phase::Ping, None);
    std::thread::scope(|scope| {
        let router = report
            .link
            .gateway
            .map(|gateway| scope.spawn(move || ping_many(gateway, PINGS / 2, stop)));
        report.idle = ping_many(TARGET, PINGS, stop);
        report.router = router
            .and_then(|router| router.join().ok())
            .unwrap_or_default();
    });
    for phase in [Phase::Download, Phase::Upload] {
        if stopped() {
            return None;
        }
        step(phase, None);
        let over = AtomicBool::new(false);
        let (speed, pings) = std::thread::scope(|scope| {
            let pings = scope.spawn(|| ping_until(TARGET, &over, stop));
            let speed = transfer(phase, stop, |speed| step(phase, Some(speed)));
            over.store(true, Ordering::Relaxed);
            (speed, pings.join().unwrap_or_default())
        });
        match phase {
            Phase::Upload => (report.up, report.loaded_up) = (speed, pings),
            _ => (report.down, report.loaded_down) = (speed, pings),
        }
    }
    if stopped() {
        return None;
    }
    step(Phase::Dns, None);
    // The upload just over may still fill the line: the first questions
    // would get lost in it.
    std::thread::sleep(Duration::from_secs(1));
    report.dns = dns_times(&report.link.dns);
    (!stopped()).then_some(report)
}

/// How long each DNS server takes, the ones in use included; the quickest
/// first, those that don't answer last.
fn dns_times(in_use: &[Ipv4Addr]) -> Vec<DnsTime> {
    let mut times: Vec<DnsTime> = std::thread::scope(|scope| {
        let asked: Vec<_> = dns_to_compare(in_use)
            .into_iter()
            .map(|address| scope.spawn(move || (address, ask_service(address))))
            .collect();
        asked
            .into_iter()
            .filter_map(|asked| asked.join().ok())
            .map(|(address, ms)| DnsTime {
                address,
                ms,
                in_use: dns_in_use(address, in_use),
            })
            .collect()
    });
    times.sort_by(|a, b| {
        let key = |time: &DnsTime| time.ms.unwrap_or(f32::MAX);
        key(a).total_cmp(&key(b))
    });
    times
}

/// The server's time; if it stays silent, that of the service's other address.
fn ask_service(server: Ipv4Addr) -> Option<f32> {
    ask_dns((server, 53).into()).or_else(|| {
        let service = PUBLIC_DNS
            .iter()
            .find(|public| [public.address, public.second].contains(&server))?;
        let other = if server == service.address {
            service.second
        } else {
            service.address
        };
        ask_dns((other, 53).into())
    })
}

/// `None`: none of the questions had an answer, in none of the rounds.
fn ask_dns(server: SocketAddr) -> Option<f32> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(server).ok()?;
    let mut times = Vec::new();
    for round in 0..3u16 {
        for (at, name) in NAMES.iter().enumerate() {
            // Unlikely to match an answer to someone else's question.
            let id = (std::process::id() as u16) ^ (round * 16 + at as u16);
            let since = Instant::now();
            let until = since + Duration::from_millis(800);
            if socket.send(&dns_query(id, name)).is_err() {
                continue;
            }
            let mut packet = [0; 1500];
            // An answer that comes late to an earlier question is skipped.
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                let _ = socket.set_read_timeout(Some(left.max(Duration::from_millis(1))));
                match socket.recv(&mut packet) {
                    Ok(size) if dns_answered(id, &packet[..size]) => {
                        times.push(since.elapsed().as_secs_f32() * 1000.);
                        break;
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        }
    }
    median(times)
}

/// Moves made-up bytes over several connections and gives the speed in
/// megabits per second. The first quarter, while it gathers speed, is left
/// out.
fn transfer(phase: Phase, stop: &AtomicBool, live: impl Fn(f32)) -> Option<f32> {
    let moved = AtomicU64::new(0);
    let over = AtomicBool::new(false);
    let most = if phase == Phase::Upload {
        MOST_UP
    } else {
        MOST_DOWN
    };
    std::thread::scope(|scope| {
        for _ in 0..CONNECTIONS {
            scope.spawn(|| connection(phase, &moved, &over));
        }
        let since = Instant::now();
        let mut samples = vec![(0., 0u64)];
        while since.elapsed() < TRANSFER
            && moved.load(Ordering::Relaxed) < most
            && !stop.load(Ordering::Relaxed)
        {
            std::thread::sleep(LOOK);
            samples.push((since.elapsed().as_secs_f32(), moved.load(Ordering::Relaxed)));
            // Over the last two seconds, so the number doesn't jump.
            let from = samples.len().saturating_sub(11).max(OPENING);
            if samples.len() > from + 1 {
                live(speed(&samples[from..]));
            }
        }
        over.store(true, Ordering::Relaxed);
        let end = samples[samples.len() - 1];
        let start = samples
            .iter()
            .position(|sample| sample.0 >= end.0 / 4.)
            .unwrap_or(0);
        (end.1 > 0).then(|| speed(&samples[start..]))
    })
}

/// Megabits per second between the first and the last sample.
fn speed(samples: &[(f32, u64)]) -> f32 {
    match (samples.first(), samples.last()) {
        (Some(first), Some(last)) if last.0 > first.0 => {
            (last.1 - first.1) as f32 * 8. / 1_000_000. / (last.0 - first.0)
        }
        _ => 0.,
    }
}

/// One connection, a request after the other until `over`.
fn connection(phase: Phase, moved: &AtomicU64, over: &AtomicBool) {
    let mut failures = 0;
    while !over.load(Ordering::Relaxed) && failures < 3 {
        let before = moved.load(Ordering::Relaxed);
        if phase == Phase::Upload {
            #[cfg(windows)]
            crate::upload::send(HOST, "/__up", PIECE as u32, moved, over);
        } else if let Ok(mut child) = curl() {
            // Cut short: nothing of it is needed any more.
            if !receive(&mut child, moved, over) {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
        if moved.load(Ordering::Relaxed) == before {
            failures += 1;
        }
    }
}

/// The processes that moved the test's data for this program, ended ones too.
static HELPERS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub(crate) fn helpers() -> Vec<u32> {
    HELPERS.lock().map(|all| all.clone()).unwrap_or_default()
}

fn curl() -> std::io::Result<Child> {
    let program = crate::processes::windows_dir().join(r"System32\curl.exe");
    let mut command: Command = crate::leftovers::quiet(&program.to_string_lossy());
    command
        .args(["--silent", "--fail", "--max-time", "20"])
        .arg(format!("https://{HOST}/__down?bytes={PIECE}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let child = command.spawn()?;
    if let Ok(mut all) = HELPERS.lock() {
        all.push(child.id());
    }
    Ok(child)
}

fn receive(child: &mut Child, moved: &AtomicU64, over: &AtomicBool) -> bool {
    let Some(mut pipe) = child.stdout.take() else {
        return false;
    };
    let mut buffer = vec![0; 128 * 1024];
    while !over.load(Ordering::Relaxed) {
        match pipe.read(&mut buffer) {
            Ok(0) => return true,
            Ok(size) => moved.fetch_add(size as u64, Ordering::Relaxed),
            Err(_) => return false,
        };
    }
    false
}

/// `count` pings, one every 40 ms or as soon as the one before ends.
fn ping_many(to: Ipv4Addr, count: usize, stop: &AtomicBool) -> Pings {
    let mut pings = Pings::default();
    ping_while(to, &mut pings, |done| {
        // Pings are blocked: no need to wait for all of them.
        let silent = done.0.len() >= 5 && done.0.iter().all(Option::is_none);
        done.0.len() < count && !silent && !stop.load(Ordering::Relaxed)
    });
    pings
}

fn ping_until(to: Ipv4Addr, over: &AtomicBool, stop: &AtomicBool) -> Pings {
    let mut pings = Pings::default();
    ping_while(to, &mut pings, |_| {
        !over.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed)
    });
    pings
}

#[cfg(not(windows))]
fn ping_while(_: Ipv4Addr, _: &mut Pings, _: impl Fn(&Pings) -> bool) {}

#[cfg(not(windows))]
pub fn link() -> Link {
    Link::default()
}

#[cfg(windows)]
fn ping_while(to: Ipv4Addr, pings: &mut Pings, more: impl Fn(&Pings) -> bool) {
    use windows::Win32::NetworkManagement::IpHelper::{
        ICMP_ECHO_REPLY, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho,
    };
    const DATA: [u8; 32] = [b'a'; 32];
    const WAIT_MS: u32 = 1000;
    // SAFETY: closed below, on the only way out.
    let Ok(handle) = (unsafe { IcmpCreateFile() }) else {
        return;
    };
    // Room for the reply, its data and an error message, aligned as it wants.
    let mut reply = [0u64; (size_of::<ICMP_ECHO_REPLY>() + DATA.len() + 8).div_ceil(8) + 1];
    while more(pings) {
        let since = Instant::now();
        // SAFETY: both buffers live until the call returns, with their sizes.
        let answers = unsafe {
            IcmpSendEcho(
                handle,
                u32::from_ne_bytes(to.octets()),
                DATA.as_ptr().cast(),
                DATA.len() as u16,
                None,
                reply.as_mut_ptr().cast(),
                size_of_val(&reply) as u32,
                WAIT_MS,
            )
        };
        let took = since.elapsed();
        // SAFETY: Windows wrote at least one reply there when it says so.
        let status = (answers > 0)
            .then(|| unsafe { std::ptr::read(reply.as_ptr().cast::<ICMP_ECHO_REPLY>()) }.Status);
        pings
            .0
            .push((status == Some(0)).then_some(took.as_secs_f32() * 1000.));
        if let Some(rest) = Duration::from_millis(40).checked_sub(took) {
            std::thread::sleep(rest);
        }
    }
    // SAFETY: opened above and used no more.
    let _ = unsafe { IcmpCloseHandle(handle) };
}

/// The cable and Wi-Fi cards of this PC, connected or not, as `{GUID}`; not
/// those that programs add (VPNs, virtual machines).
#[cfg(windows)]
pub fn cards() -> Vec<String> {
    use windows::Win32::NetworkManagement::IpHelper::{IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211};
    let mut cards: Vec<String> = hardware_cards(|row| {
        [IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211]
            .contains(&row.Type)
            .then(|| format!("{{{:?}}}", row.InterfaceGuid).to_lowercase())
    })
    .unwrap_or_default();
    // Always in the same order.
    cards.sort();
    cards
}

/// The kinds of the network cards of this PC (`IF_TYPE_...`), `None` when
/// they can't be read.
#[cfg(windows)]
pub fn card_kinds() -> Option<Vec<u32>> {
    hardware_cards(|row| Some(row.Type))
}

/// A Wi-Fi card is connected, also under a VPN.
#[cfg(windows)]
pub fn wifi_connected() -> bool {
    use windows::Win32::NetworkManagement::IpHelper::IF_TYPE_IEEE80211;
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    let up = |row: &windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2| {
        (row.Type == IF_TYPE_IEEE80211 && row.OperStatus == IfOperStatusUp).then_some(())
    };
    hardware_cards(up).is_some_and(|cards| !cards.is_empty())
}

#[cfg(windows)]
fn hardware_cards<T>(
    read: impl Fn(&windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2) -> Option<T>,
) -> Option<Vec<T>> {
    use windows::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };
    const HARDWARE: u8 = 1;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: Windows makes the table, read once and freed below.
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let count = (*table).NumEntries as usize;
        let rows =
            std::slice::from_raw_parts((&raw const (*table).Table).cast::<MIB_IF_ROW2>(), count);
        let cards = rows
            .iter()
            .filter(|row| row.InterfaceAndOperStatusFlags._bitfield & HARDWARE != 0)
            .filter_map(read)
            .collect();
        FreeMibTable(table.cast());
        Some(cards)
    }
}

/// The connection Windows would use to reach the Internet now.
#[cfg(windows)]
pub fn link() -> Link {
    use afla_core::network::Medium;
    use windows::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, GetBestInterface, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::Networking::WinSock::{
        AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6,
    };

    let mut index = 0;
    // SAFETY: the number lives until the call returns.
    unsafe { GetBestInterface(u32::from_ne_bytes(TARGET.octets()), &mut index) };
    // As Microsoft suggests: 15 KB, and more if Windows asks for it.
    let mut size = 15_000u32;
    let mut buffer: Vec<u64> = Vec::new();
    for _ in 0..3 {
        buffer = vec![0; (size as usize).div_ceil(8)];
        // SAFETY: the buffer has the size given and lives until the end.
        let status = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC.0.into(),
                GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST,
                None,
                Some(buffer.as_mut_ptr().cast()),
                &mut size,
            )
        };
        const TOO_SMALL: u32 = 111;
        match status {
            0 => break,
            TOO_SMALL => buffer.clear(),
            _ => return Link::default(),
        }
    }
    if buffer.is_empty() {
        return Link::default();
    }
    // SAFETY: the family says which kind it is, and it lives in the buffer.
    let ipv4 = |address: *const SOCKADDR| {
        (!address.is_null())
            .then(|| unsafe { std::ptr::read_unaligned(address.cast::<SOCKADDR_IN>()) })
            .filter(|address| address.sin_family == AF_INET)
            .map(|address| Ipv4Addr::from(unsafe { address.sin_addr.S_un.S_addr }.to_ne_bytes()))
    };
    let ipv6 = |address: *const SOCKADDR| {
        // SAFETY: as above; the family comes first in every kind.
        (!address.is_null() && unsafe { (*address).sa_family } == AF_INET6)
            .then(|| unsafe { std::ptr::read_unaligned(address.cast::<SOCKADDR_IN6>()) })
            .map(|address| Ipv6Addr::from(unsafe { address.sin6_addr.u.Byte }))
            // What Windows lists when a card has none (fec0:0:0:ffff::1).
            .filter(|address| address.segments()[0] != 0xfec0)
    };
    let mut next: *const IP_ADAPTER_ADDRESSES_LH = buffer.as_ptr().cast();
    // SAFETY: a list Windows wrote in the buffer, ended by a null.
    while let Some(adapter) = unsafe { next.as_ref() } {
        next = adapter.Next;
        // SAFETY: the plain form of a union both of whose forms are numbers.
        if unsafe { adapter.Anonymous1.Anonymous.IfIndex } != index {
            continue;
        }
        let mut found = Link {
            // SAFETY: a text of the buffer that ends with a zero.
            name: unsafe { adapter.FriendlyName.to_string() }.unwrap_or_default(),
            medium: match adapter.IfType {
                6 => Medium::Cable,
                71 => Medium::Wifi,
                _ => Medium::Other,
            },
            speed: adapter.ReceiveLinkSpeed,
            // SAFETY: as the name.
            adapter: unsafe { adapter.AdapterName.to_string() }.unwrap_or_default(),
            ..Link::default()
        };
        // SAFETY: lists in the same buffer, ended by a null.
        unsafe {
            let mut gateway = adapter.FirstGatewayAddress;
            while let Some(address) = gateway.as_ref() {
                found.gateway = found.gateway.or(ipv4(address.Address.lpSockaddr));
                gateway = address.Next;
            }
            let mut dns = adapter.FirstDnsServerAddress;
            while let Some(server) = dns.as_ref() {
                found.dns.extend(ipv4(server.Address.lpSockaddr));
                found.dns6.extend(ipv6(server.Address.lpSockaddr));
                dns = server.Next;
            }
        }
        return found;
    }
    Link::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card counts every byte on the cable or in the air: with nothing
    /// else at work, a few percent more than the test, for the addresses and
    /// the answers around the data.
    #[cfg(windows)]
    #[test]
    #[ignore = "runs the whole network test, up to some hundreds of MB"]
    fn the_test_says_what_the_card_counts() {
        let card = || {
            let all = hardware_cards(|row| Some((row.InOctets, row.OutOctets))).unwrap();
            all.iter()
                .fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1))
        };
        let since = Instant::now();
        let over = AtomicBool::new(false);
        let steps = Mutex::new(Vec::new());
        let (report, seen) = std::thread::scope(|scope| {
            let seen = scope.spawn(|| {
                let mut seen = Vec::new();
                while !over.load(Ordering::Relaxed) {
                    seen.push((since.elapsed().as_secs_f32(), card()));
                    std::thread::sleep(Duration::from_millis(50));
                }
                seen
            });
            let report = test(&AtomicBool::new(false), |step| {
                let at = since.elapsed().as_secs_f32();
                steps.lock().unwrap().push((at, step));
            });
            over.store(true, Ordering::Relaxed);
            (report.unwrap(), seen.join().unwrap())
        });
        let rate = |from: f32, to: f32, up: bool| {
            let inside: Vec<_> = (seen.iter())
                .filter(|sample| (from..=to).contains(&sample.0))
                .map(|(at, (down, sent))| (*at, if up { *sent } else { *down }))
                .collect();
            speed(&inside)
        };
        for (phase, said) in [(Phase::Download, report.down), (Phase::Upload, report.up)] {
            let up = phase == Phase::Upload;
            let steps = steps.lock().unwrap();
            let mine: Vec<_> = steps
                .iter()
                .filter(|(_, step)| step.phase == phase)
                .collect();
            let (start, end) = (mine[0].0, mine[mine.len() - 1].0);
            let from = start + (end - start) / 4.;
            println!(
                "{phase:?}: test {said:?}, card {:.1} in the same seconds, {:.1} in all, before {:.2}",
                rate(from, end, up),
                rate(start, end, up),
                rate(0., steps[1].0.min(start), up),
            );
            for (at, step) in mine.iter().skip(5).step_by(5) {
                println!(
                    "  {:4.1} s  test {:6.1}  card {:6.1}",
                    at - start,
                    step.speed.unwrap_or(0.),
                    rate(at - 2., *at, up)
                );
            }
        }
    }

    #[test]
    fn the_speed_is_between_two_samples() {
        assert_eq!(speed(&[(0., 0), (1., 1_000_000)]), 8.);
        assert_eq!(speed(&[(1., 5), (3., 2_000_005)]), 8.);
        assert_eq!(speed(&[(1., 5)]), 0.);
    }

    #[test]
    fn a_dns_server_that_misses_the_first_questions_is_asked_again() {
        let server = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let address = server.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut packet = [0; 512];
            for question in 0.. {
                let Ok((size, from)) = server.recv_from(&mut packet) else {
                    return;
                };
                if question >= NAMES.len() {
                    packet[2] |= 0x80;
                    let _ = server.send_to(&packet[..size], from);
                }
            }
        });
        assert!(ask_dns(address).is_some());
    }

    /// Uses the Internet for half a minute, as the page does.
    #[test]
    #[ignore]
    fn measures_the_real_connection() {
        let last = std::sync::Mutex::new(None);
        let report = test(&AtomicBool::new(false), |step| {
            *last.lock().unwrap() = Some(step);
        })
        .unwrap();
        println!(
            "medium {:?} speed {} gateway {} dns {}",
            report.link.medium,
            report.link.speed,
            report.link.gateway.is_some(),
            report.link.dns.len()
        );
        println!(
            "ping {:?} jitter {:?} loss {:?} router {:?}",
            report.idle.median(),
            report.idle.jitter(),
            report.idle.loss(),
            report.router.median()
        );
        println!(
            "down {:?} up {:?} bloat {:?} ({} + {} pings)",
            report.down,
            report.up,
            report.bufferbloat(),
            report.loaded_down.0.len(),
            report.loaded_up.0.len()
        );
        for dns in &report.dns {
            println!("dns {:?} {:?} in use {}", dns.name(), dns.ms, dns.in_use);
        }
        println!("{:?}", afla_core::network::advice(&report));
    }
}

//! The connection test of the Network page (PRD §6.8): what the numbers mean
//! and what to advise. Measuring is in `afla_system::network`.

use std::net::Ipv4Addr;

/// How the PC reaches the Internet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Medium {
    Cable,
    Wifi,
    /// A VPN, a phone's connection...
    #[default]
    Other,
}

/// The connection in use, read from Windows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    pub name: String,
    pub medium: Medium,
    /// Speed between the PC and the router, in bits per second.
    pub speed: u64,
    pub gateway: Option<Ipv4Addr>,
    pub dns: Vec<Ipv4Addr>,
}

/// The answers to a run of pings, in order; `None`: lost.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pings(pub Vec<Option<f32>>);

impl Pings {
    fn times(&self) -> Vec<f32> {
        self.0.iter().flatten().copied().collect()
    }

    /// The one in the middle: a single slow answer doesn't move it.
    pub fn median(&self) -> Option<f32> {
        median(self.times())
    }

    /// How much one answer differs from the next, on average.
    pub fn jitter(&self) -> Option<f32> {
        let times = self.times();
        let steps: Vec<f32> = times
            .windows(2)
            .map(|two| (two[1] - two[0]).abs())
            .collect();
        (!steps.is_empty()).then(|| steps.iter().sum::<f32>() / steps.len() as f32)
    }

    /// Lost answers in percent. Unknown when none came: many networks simply
    /// don't answer pings.
    pub fn loss(&self) -> Option<f32> {
        let lost = self.0.iter().filter(|ping| ping.is_none()).count();
        (lost < self.0.len()).then(|| lost as f32 / self.0.len() as f32 * 100.)
    }
}

pub fn median(mut values: Vec<f32>) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied()
}

/// A public DNS service, or the ones in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DnsServer {
    pub name: &'static str,
    pub address: Ipv4Addr,
}

pub const PUBLIC_DNS: [DnsServer; 5] = [
    DnsServer {
        name: "Cloudflare",
        address: Ipv4Addr::new(1, 1, 1, 1),
    },
    DnsServer {
        name: "Google",
        address: Ipv4Addr::new(8, 8, 8, 8),
    },
    DnsServer {
        name: "Quad9",
        address: Ipv4Addr::new(9, 9, 9, 9),
    },
    DnsServer {
        name: "OpenDNS",
        address: Ipv4Addr::new(208, 67, 222, 222),
    },
    DnsServer {
        name: "AdGuard",
        address: Ipv4Addr::new(94, 140, 14, 14),
    },
];

/// How fast a DNS server answers; `None`: it doesn't.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DnsTime {
    pub address: Ipv4Addr,
    pub ms: Option<f32>,
    /// Windows uses it now.
    pub in_use: bool,
}

impl DnsTime {
    /// The service's name, if it is a known one.
    pub fn name(&self) -> Option<&'static str> {
        PUBLIC_DNS
            .iter()
            .find(|server| server.address == self.address)
            .map(|server| server.name)
    }
}

/// The question "which address has `name`?" as a DNS server reads it.
pub fn dns_query(id: u16, name: &str) -> Vec<u8> {
    let mut packet = id.to_be_bytes().to_vec();
    // Recursion wanted, one question.
    packet.extend([1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    for part in name.split('.') {
        packet.push(part.len() as u8);
        packet.extend(part.as_bytes());
    }
    // End of the name, type A, class Internet.
    packet.extend([0, 0, 1, 0, 1]);
    packet
}

/// Whether it is the answer to question `id`, without an error.
pub fn dns_answered(id: u16, packet: &[u8]) -> bool {
    packet.len() >= 12
        && packet[..2] == id.to_be_bytes()
        && packet[2] & 0x80 != 0
        && packet[3] & 0x0F == 0
}

/// The numbers of a test. What could not be measured is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub link: Link,
    /// To the Internet and to the router, with the connection at rest.
    pub idle: Pings,
    pub router: Pings,
    /// To the Internet while downloading and uploading.
    pub loaded_down: Pings,
    pub loaded_up: Pings,
    /// Megabits per second.
    pub down: Option<f32>,
    pub up: Option<f32>,
    /// The quickest first.
    pub dns: Vec<DnsTime>,
}

impl Report {
    /// How many milliseconds the connection slows down when it is busy: the
    /// worse of the two directions.
    pub fn bufferbloat(&self) -> Option<f32> {
        let idle = self.idle.median()?;
        [&self.loaded_down, &self.loaded_up]
            .into_iter()
            .filter_map(Pings::median)
            .map(|loaded| (loaded - idle).max(0.))
            .max_by(f32::total_cmp)
    }

    /// The quickest server and how many milliseconds it gains on the one in
    /// use, when it is worth changing.
    pub fn better_dns(&self) -> Option<(DnsTime, f32)> {
        let best = *self.dns.iter().find(|dns| dns.ms.is_some())?;
        let now = self
            .dns
            .iter()
            .filter(|dns| dns.in_use)
            .find_map(|dns| dns.ms)?;
        let gain = now - best.ms?;
        (!best.in_use && gain >= 5.).then_some((best, gain))
    }
}

/// The usual school marks for bufferbloat, from the added milliseconds.
pub fn bufferbloat_grade(added: f32) -> &'static str {
    match added {
        ..5. => "A+",
        5. ..30. => "A",
        30. ..60. => "B",
        60. ..200. => "C",
        200. ..400. => "D",
        _ => "F",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Advice {
    /// On Wi-Fi: a cable is steadier.
    Cable,
    /// The router itself answers slowly or loses packets.
    Router,
    /// Packets get lost on the way.
    Loss,
    /// The delay grows when the connection is busy.
    Bufferbloat,
    /// The Internet is far away even at rest, with the router quick.
    Provider,
    /// The cable link is slower than 1 Gbit/s and holds the download back.
    SlowCable,
    /// The medium can't be told: a VPN may be in the way.
    Vpn,
    Dns(DnsTime, f32),
    /// Nothing to fix.
    AllGood,
}

pub fn advice(report: &Report) -> Vec<Advice> {
    let mut advice = Vec::new();
    let over = |value: Option<f32>, limit: f32| value.is_some_and(|value| value > limit);
    let router = over(report.router.median(), 10.) || over(report.router.loss(), 2.);
    let loss = over(report.idle.loss(), 1.);
    let shaky = over(report.idle.jitter(), 8.);
    let slow = over(report.idle.median(), 60.);
    let bloat = over(report.bufferbloat(), 60.);
    if report.link.medium == Medium::Wifi && (router || loss || shaky || bloat || slow) {
        advice.push(Advice::Cable);
    }
    if router {
        advice.push(Advice::Router);
    }
    if loss {
        advice.push(Advice::Loss);
    }
    if bloat {
        advice.push(Advice::Bufferbloat);
    }
    if slow && !router {
        advice.push(Advice::Provider);
    }
    let link = report.link.speed as f32 / 1_000_000.;
    if report.link.medium == Medium::Cable && link <= 100. && over(report.down, link * 0.85) {
        advice.push(Advice::SlowCable);
    }
    if report.link.medium == Medium::Other {
        advice.push(Advice::Vpn);
    }
    if let Some((dns, gain)) = report.better_dns() {
        advice.push(Advice::Dns(dns, gain));
    }
    if advice.is_empty() {
        advice.push(Advice::AllGood);
    }
    advice
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pings(times: &[f32], lost: usize) -> Pings {
        let mut all: Vec<Option<f32>> = times.iter().copied().map(Some).collect();
        all.extend(std::iter::repeat_n(None, lost));
        Pings(all)
    }

    #[test]
    fn pings_give_delay_jitter_and_loss() {
        let some = pings(&[10., 12., 11., 50.], 1);
        assert_eq!(some.median(), Some(12.));
        assert_eq!(some.jitter(), Some((2. + 1. + 39.) / 3.));
        assert_eq!(some.loss(), Some(20.));
        // No answer at all: pings are blocked, not lost.
        let none = pings(&[], 5);
        assert_eq!(
            (none.median(), none.jitter(), none.loss()),
            (None, None, None)
        );
    }

    #[test]
    fn a_question_and_its_answer() {
        let mut packet = dns_query(0x1234, "example.com");
        assert_eq!(packet.len(), 12 + 1 + 7 + 1 + 3 + 1 + 4);
        assert_eq!(packet[12], 7);
        assert!(!dns_answered(0x1234, &packet));
        packet[2] |= 0x80;
        assert!(dns_answered(0x1234, &packet));
        assert!(!dns_answered(0x1235, &packet));
        // "No such name".
        packet[3] |= 3;
        assert!(!dns_answered(0x1234, &packet));
        assert!(!dns_answered(0x1234, &[]));
    }

    fn good() -> Report {
        let dns = |last: u8, ms, in_use| DnsTime {
            address: Ipv4Addr::new(192, 168, 1, last),
            ms: Some(ms),
            in_use,
        };
        Report {
            link: Link {
                medium: Medium::Cable,
                speed: 1_000_000_000,
                ..Link::default()
            },
            idle: pings(&[12., 13., 12.], 0),
            router: pings(&[1., 1., 1.], 0),
            loaded_down: pings(&[20., 22.], 0),
            loaded_up: pings(&[18., 18.], 0),
            down: Some(400.),
            up: Some(100.),
            dns: vec![dns(1, 10., false), dns(2, 12., true)],
        }
    }

    #[test]
    fn a_good_connection_needs_no_advice() {
        assert_eq!(good().bufferbloat(), Some(10.));
        assert_eq!(advice(&good()), [Advice::AllGood]);
    }

    #[test]
    fn each_problem_has_its_advice() {
        let mut report = good();
        report.link.medium = Medium::Wifi;
        report.loaded_up = pings(&[300., 310.], 0);
        report.idle = pings(&[12., 13., 12.], 2);
        report.dns[1].ms = Some(40.);
        assert_eq!(
            advice(&report),
            [
                Advice::Cable,
                Advice::Loss,
                Advice::Bufferbloat,
                Advice::Dns(report.dns[0], 30.)
            ]
        );
        let mut report = good();
        report.link.speed = 100_000_000;
        report.down = Some(94.);
        assert_eq!(advice(&report), [Advice::SlowCable]);
    }

    #[test]
    fn grades_follow_the_added_delay() {
        for (added, grade) in [(0., "A+"), (29., "A"), (59., "B"), (60., "C"), (900., "F")] {
            assert_eq!(bufferbloat_grade(added), grade);
        }
    }
}

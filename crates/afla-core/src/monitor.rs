//! Live monitor: what is measured, the last minute of each measure for the
//! graphs, and the lowest, average and highest values of a measurement as
//! long as the user wants. Reading is in `afla_system::sensors`.

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

/// The part of the PC a measure is about; the number tells apart two graphics
/// cards or two disks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    Cpu,
    Memory,
    Gpu(u32),
    Disk(u32),
    Network,
    Battery,
}

/// What is measured, in the order it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Quantity {
    Usage,
    Frequency,
    /// The quickest core.
    TopFrequency,
    MemoryFrequency,
    Temperature,
    Power,
    Fan,
    Used,
    Available,
    Committed,
    Cached,
    Read,
    Write,
    /// How long a disk takes to answer.
    Response,
    Download,
    Upload,
    Charge,
    /// Watts out of the battery.
    Discharge,
    /// Watts into the battery.
    Charging,
    /// How much of its first capacity the battery still holds.
    Health,
    /// What it holds now when full, and when it was new.
    FullCapacity,
    DesignCapacity,
    /// How many times it was charged in all.
    Cycles,
    Processes,
    Threads,
    Handles,
    /// Of a core, not of a thread (`core_temps`).
    CoreTemperature(u16),
    CoreUsage(u16),
    CoreFrequency(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Percent,
    Mhz,
    Celsius,
    Watts,
    Rpm,
    WattHours,
    Bytes,
    BytesPerSecond,
    Milliseconds,
    Count,
}

impl Quantity {
    pub fn unit(self) -> Unit {
        use Quantity::*;
        match self {
            Usage | Charge | Health | CoreUsage(_) => Unit::Percent,
            Frequency | TopFrequency | MemoryFrequency | CoreFrequency(_) => Unit::Mhz,
            Temperature | CoreTemperature(_) => Unit::Celsius,
            Power | Discharge | Charging => Unit::Watts,
            FullCapacity | DesignCapacity => Unit::WattHours,
            Fan => Unit::Rpm,
            Used | Available | Committed | Cached => Unit::Bytes,
            Read | Write | Download | Upload => Unit::BytesPerSecond,
            Response => Unit::Milliseconds,
            Processes | Threads | Handles | Cycles => Unit::Count,
        }
    }

    /// A value as the app writes it; `bits`: the network's traffic in bits.
    pub fn text(self, value: f64, bits: bool) -> String {
        if bits && matches!(self, Self::Download | Self::Upload) {
            crate::format::bit_rate(value.max(0.).round() as u64)
        } else {
            self.unit().text(value)
        }
    }

    /// Whether it stays the same while it is measured: no lowest nor highest.
    pub fn fixed(self) -> bool {
        matches!(
            self,
            Self::Health | Self::FullCapacity | Self::DesignCapacity | Self::Cycles
        )
    }

    /// The processor's core or thread it is about, for those that are about one.
    pub fn core(self) -> Option<u16> {
        match self {
            Self::CoreUsage(core) | Self::CoreFrequency(core) | Self::CoreTemperature(core) => {
                Some(core)
            }
            _ => None,
        }
    }

    /// Shown only with every thread of the processor.
    pub fn per_thread(self) -> bool {
        matches!(self, Self::CoreUsage(_) | Self::CoreFrequency(_))
    }
}

impl Unit {
    /// A value as the app writes it: "62%", "4,31 GHz", "71 °C".
    pub fn text(self, value: f64) -> String {
        use crate::format;
        let decimal = |value: f64, decimals| format!("{value:.decimals$}").replace('.', ",");
        let whole = value.max(0.).round() as u64;
        match self {
            Self::Percent => format::percent(value as f32),
            Self::Mhz => format::frequency(whole),
            Self::Celsius => format::temperature(value),
            Self::Watts => format!("{} W", decimal(value, 1)),
            Self::WattHours => format!("{} Wh", decimal(value, 1)),
            Self::Rpm => format!("{} rpm", format::count(whole)),
            Self::Bytes => format::bytes(whole),
            Self::BytesPerSecond => format::rate(whole),
            Self::Milliseconds => format!("{} ms", decimal(value, if value < 10. { 1 } else { 0 })),
            Self::Count => format::count(whole),
        }
    }
}

pub type Sensor = (Part, Quantity);

/// One reading of every sensor this PC has.
pub type Reading = Vec<(Sensor, f64)>;

/// The names of the parts, and what doesn't change while the PC is on.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    pub names: BTreeMap<Part, String>,
    /// The memory in the PC and in each graphics card, in bytes.
    pub totals: BTreeMap<Part, u64>,
    /// The processor's cores and threads.
    pub processor: Option<(u32, u32)>,
}

/// How far back the graphs go.
pub const GRAPH_SECONDS: f64 = 60.;

/// The last minute of every sensor.
#[derive(Clone, Debug, Default)]
pub struct Recent(BTreeMap<Sensor, VecDeque<(f64, f32)>>);

impl Recent {
    /// `now`: seconds from any fixed moment.
    pub fn push(&mut self, now: f64, reading: &Reading) {
        for (sensor, value) in reading {
            let points = self.0.entry(*sensor).or_default();
            points.push_back((now, *value as f32));
            // One older than the edge stays: the line reaches it.
            while points
                .get(1)
                .is_some_and(|(at, _)| now - at > GRAPH_SECONDS)
            {
                points.pop_front();
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every sensor that gave something.
    pub fn sensors(&self) -> impl Iterator<Item = &Sensor> {
        self.0.keys()
    }

    /// The points of a sensor: how many seconds ago, and the value.
    pub fn points(&self, sensor: Sensor) -> Vec<(f32, f32)> {
        let Some(points) = self.0.get(&sensor) else {
            return Vec::new();
        };
        let last = points.back().map_or(0., |(at, _)| *at);
        points
            .iter()
            .map(|(at, value)| ((last - at) as f32, *value))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stat {
    pub now: f64,
    pub min: f64,
    pub max: f64,
    /// Value times seconds, for an average that an uneven rhythm doesn't move.
    sum: f64,
    weight: f64,
}

impl Stat {
    pub fn average(&self) -> f64 {
        if self.weight > 0. {
            self.sum / self.weight
        } else {
            self.now
        }
    }
}

/// The lowest, average and highest values from a moment on, for as long as
/// `limit` says; without a limit, until it starts again.
#[derive(Clone, Debug, Default)]
pub struct Measurement {
    pub stats: BTreeMap<Sensor, Stat>,
    pub limit: Option<u32>,
    started: Option<f64>,
    last: f64,
}

impl Measurement {
    pub fn lasting(seconds: u32) -> Self {
        Self {
            limit: Some(seconds),
            ..Self::default()
        }
    }

    /// Seconds measured so far.
    pub fn elapsed(&self) -> f64 {
        let passed = self.started.map_or(0., |started| self.last - started);
        self.limit.map_or(passed, |limit| passed.min(limit.into()))
    }

    pub fn finished(&self) -> bool {
        self.limit
            .is_some_and(|limit| self.elapsed() >= limit.into())
    }

    /// It ends here, with what it has.
    pub fn stop(&mut self) {
        self.limit = Some(self.elapsed() as u32);
    }

    /// Leaves out what these sensors gave, also once the time is over.
    pub fn forget(&mut self, which: impl Fn(&Sensor) -> bool) {
        self.stats.retain(|sensor, _| !which(sensor));
    }

    /// Adds a reading; nothing changes any more once the time is over.
    pub fn push(&mut self, now: f64, reading: &Reading) {
        if self.finished() {
            return;
        }
        // How long the values before this reading lasted. A long gap (the PC
        // slept, the window was minimized) counts as a short one.
        let step = match self.started {
            None => {
                self.started = Some(now);
                0.
            }
            Some(_) => (now - self.last).clamp(0., 10.),
        };
        self.last = now;
        for (sensor, value) in reading {
            let stat = self.stats.entry(*sensor).or_insert(Stat {
                now: *value,
                min: *value,
                max: *value,
                sum: 0.,
                weight: 0.,
            });
            stat.sum += value * step;
            stat.weight += step;
            stat.now = *value;
            stat.min = stat.min.min(*value);
            stat.max = stat.max.max(*value);
        }
    }
}

/// The lengths offered with a click, in seconds; any other in minutes.
pub const LENGTHS: [u32; 5] = [30, 60, 300, 600, 1800];
pub const MAX_MINUTES: u16 = 720;

/// How the Live monitor page was left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorView {
    /// The table with lowest, average and highest values.
    pub complete: bool,
    /// Every thread of the processor in the table too.
    pub cores: bool,
    /// The network's traffic in bits instead of bytes.
    pub bits: bool,
    /// How long a measurement lasts, in seconds.
    pub seconds: u32,
}

impl Default for MonitorView {
    fn default() -> Self {
        Self {
            complete: false,
            cores: false,
            bits: false,
            seconds: 60,
        }
    }
}

impl MonitorView {
    pub fn sanitized(self) -> Self {
        Self {
            seconds: self.seconds.clamp(LENGTHS[0], u32::from(MAX_MINUTES) * 60),
            ..self
        }
    }
}

/// The graphics card in a performance counter's name, as Windows numbers it:
/// "pid_12_luid_0x00000000_0x0000D1B5_phys_0_eng_0_engtype_3D" gives
/// "0x00000000_0x0000d1b5" and "eng_0".
pub fn gpu_instance(name: &str) -> Option<(String, &str)> {
    let rest = &name[name.find("luid_")? + 5..];
    let at = rest.find("_phys_")?;
    let engine = rest.find("eng_").map_or("", |eng| {
        let engine = &rest[eng..];
        engine
            .match_indices('_')
            .nth(1)
            .map_or(engine, |(end, _)| &engine[..end])
    });
    Some((rest[..at].to_lowercase(), engine))
}

/// How busy each graphics card is: its busiest engine, all processes together,
/// as Task Manager counts it.
pub fn gpu_usage<'a>(engines: impl IntoIterator<Item = (&'a str, f64)>) -> BTreeMap<String, f64> {
    let mut by_engine: BTreeMap<(String, &str), f64> = BTreeMap::new();
    for (name, value) in engines {
        if let Some(key) = gpu_instance(name) {
            *by_engine.entry(key).or_default() += value;
        }
    }
    let mut cards = BTreeMap::new();
    for ((card, _), value) in by_engine {
        let busiest: &mut f64 = cards.entry(card).or_default();
        *busiest = busiest.max(value.clamp(0., 100.));
    }
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    const USAGE: Sensor = (Part::Cpu, Quantity::Usage);

    #[test]
    fn a_measurement_stops_at_its_time_and_weighs_by_it() {
        let mut measured = Measurement::lasting(4);
        measured.push(100., &vec![(USAGE, 10.)]);
        measured.push(101., &vec![(USAGE, 50.)]);
        assert!(!measured.finished());
        measured.push(104., &vec![(USAGE, 20.)]);
        assert!(measured.finished());
        measured.push(105., &vec![(USAGE, 100.)]);
        let stat = measured.stats[&USAGE];
        assert_eq!((stat.min, stat.max, stat.now), (10., 50., 20.));
        // 50 for one second, 20 for three.
        assert_eq!(stat.average(), 27.5);
        assert_eq!(measured.elapsed(), 4.);
    }

    #[test]
    fn a_measurement_stopped_early_keeps_its_values() {
        let mut measured = Measurement::lasting(60);
        let cpu = (Part::Cpu, Quantity::Usage);
        for (now, value) in [(10., 20.), (13.5, 40.)] {
            measured.push(now, &vec![(cpu, value)]);
        }
        measured.stop();
        assert!(measured.finished());
        measured.push(20., &vec![(cpu, 90.)]);
        assert_eq!((measured.elapsed(), measured.stats[&cpu].max), (3., 40.));
    }

    #[test]
    fn a_measurement_without_a_limit_goes_on() {
        let mut measured = Measurement::default();
        assert_eq!(measured.elapsed(), 0.);
        measured.push(1., &vec![(USAGE, 3.)]);
        assert_eq!(measured.stats[&USAGE].average(), 3.);
        measured.push(5000., &vec![(USAGE, 3.)]);
        assert!(!measured.finished());
    }

    #[test]
    fn sensors_turned_off_go_even_from_a_finished_measurement() {
        let core = (Part::Cpu, Quantity::CoreTemperature(3));
        let mut measured = Measurement::lasting(1);
        measured.push(0., &vec![(USAGE, 10.), (core, 60.)]);
        measured.push(2., &vec![(USAGE, 20.), (core, 61.)]);
        assert!(measured.finished());
        measured.forget(|(_, quantity)| matches!(quantity, Quantity::CoreTemperature(_)));
        assert_eq!(measured.stats.keys().collect::<Vec<_>>(), [&USAGE]);
    }

    #[test]
    fn the_graph_keeps_a_minute() {
        let mut recent = Recent::default();
        for second in 0..100 {
            recent.push(f64::from(second), &vec![(USAGE, f64::from(second))]);
        }
        let points = recent.points(USAGE);
        assert_eq!(points.last(), Some(&(0., 99.)));
        assert!((60. ..=61.).contains(&points[0].0));
        assert!(recent.points((Part::Memory, Quantity::Used)).is_empty());
    }

    #[test]
    fn a_card_is_as_busy_as_its_busiest_engine() {
        let usage = gpu_usage([
            (
                "pid_1_luid_0x00000000_0x0000D1B5_phys_0_eng_0_engtype_3D",
                30.,
            ),
            (
                "pid_2_luid_0x00000000_0x0000D1B5_phys_0_eng_0_engtype_3D",
                25.,
            ),
            (
                "pid_2_luid_0x00000000_0x0000D1B5_phys_0_eng_12_engtype_Copy",
                40.,
            ),
            (
                "pid_2_luid_0x00000000_0x00010A2B_phys_0_eng_1_engtype_3D",
                170.,
            ),
            ("nonsense", 5.),
        ]);
        assert_eq!(usage["0x00000000_0x0000d1b5"], 55.);
        assert_eq!(usage["0x00000000_0x00010a2b"], 100.);
        assert_eq!(usage.len(), 2);
        assert_eq!(
            gpu_instance("luid_0x00000000_0x0000DFF7_phys_0"),
            Some(("0x00000000_0x0000dff7".into(), ""))
        );
    }

    #[test]
    fn values_read_as_the_app_writes_them() {
        assert_eq!(Unit::Celsius.text(71.4), "71 °C");
        assert_eq!(Unit::Watts.text(25.44), "25,4 W");
        assert_eq!(Unit::Rpm.text(2150.), "2.150 rpm");
        assert_eq!(Unit::Milliseconds.text(0.25), "0,2 ms");
        assert_eq!(Unit::Mhz.text(4312.), "4,31 GHz");
        assert_eq!(Unit::WattHours.text(76.04), "76,0 Wh");
        assert_eq!(Quantity::Upload.text(1_200_000., true), "9,6 Mbit/s");
        assert_eq!(Quantity::Upload.text(2_097_152., false), "2 MB/s");
        // Only the network's: disks are sold in bytes.
        assert_eq!(Quantity::Read.text(2_097_152., true), "2 MB/s");
        assert_eq!(
            MonitorView {
                seconds: 1,
                ..Default::default()
            }
            .sanitized()
            .seconds,
            30
        );
    }
}

//! What the Live monitor page shows: use, frequencies, temperatures, power and
//! traffic of the PC's parts. Everything comes from Windows itself, without
//! administrator rights and without a driver of ours. What a PC doesn't tell
//! is left out. Reads only.
//!
//! The processor's temperature is the thermal zone its firmware declares
//! (ACPI): Windows gives programs no temperature core by core.

use afla_core::monitor::{Part, Parts, Quantity, Reading};

/// Keep one alive while the page is open: many values are measured between two
/// readings.
pub struct Sensors(imp::Sensors);

impl Sensors {
    pub fn open() -> Option<Self> {
        imp::Sensors::open().map(Self)
    }

    pub fn parts(&self) -> Parts {
        self.0.parts()
    }

    pub fn read(&mut self) -> Reading {
        self.0.read()
    }
}

/// The degrees of each graphics card, without the counters: 0 while one is
/// asleep, or never says them.
#[cfg(windows)]
pub fn card_degrees() -> Vec<f64> {
    imp::card_degrees()
}

/// The counter of the temperatures the firmware declares.
pub(crate) const THERMAL_ZONE: &str = r"\Thermal Zone Information(*)\High Precision Temperature";

/// In tenths of kelvin; the hottest zone. Some firmware declares zones that
/// don't measure anything.
pub(crate) fn hottest_zone(zones: &[(String, f64)]) -> Option<f64> {
    let degrees = zones.iter().map(|(_, tenths)| tenths / 10. - 273.15);
    degrees
        .filter(|degrees| (5. ..=125.).contains(degrees))
        .max_by(f64::total_cmp)
}

/// What a battery says of itself, in milliwatt-hours.
#[derive(Clone, Copy, Debug, Default)]
struct Battery {
    design: u32,
    full: u32,
    /// Zero when it doesn't count them.
    cycles: u32,
    /// Its capacities are only good to compare with each other.
    relative: bool,
}

/// The memory in bytes and the processor time in seconds of a process, also
/// of one that nobody may open.
#[cfg(windows)]
pub(crate) fn process(name: &str) -> Option<(u64, f64)> {
    imp::process(name)
}

/// The health of the PC's batteries, all together. What they don't say is
/// left out.
fn wear(batteries: &[Battery]) -> Reading {
    let known: Vec<_> = batteries
        .iter()
        // All ones: Windows doesn't know.
        .filter(|battery| {
            [battery.design, battery.full]
                .iter()
                .all(|capacity| (1..u32::MAX).contains(capacity))
        })
        .collect();
    let mut out = Reading::new();
    let mut add = |quantity, value| out.push(((Part::Battery, quantity), value));
    let sum = |of: fn(&Battery) -> u32| -> f64 { known.iter().map(|b| f64::from(of(b))).sum() };
    let (design, full) = (sum(|b| b.design), sum(|b| b.full));
    if design > 0. {
        // A new one may hold a little more than it declares.
        add(Quantity::Health, (full / design * 100.).min(100.));
        if known.iter().all(|battery| !battery.relative) {
            add(Quantity::FullCapacity, full / 1000.);
            add(Quantity::DesignCapacity, design / 1000.);
        }
    }
    let cycles = batteries.iter().map(|battery| battery.cycles).max();
    if let Some(cycles) = cycles.filter(|cycles| (1..100_000).contains(cycles)) {
        add(Quantity::Cycles, f64::from(cycles));
    }
    out
}

#[cfg(windows)]
mod imp {
    use std::collections::BTreeMap;

    use afla_core::monitor::{Part, Parts, Quantity, Reading, gpu_instance, gpu_usage};
    use windows::Wdk::Graphics::Direct3D::{
        D3DKMT_ADAPTER_PERFDATA, D3DKMT_ADAPTERINFO, D3DKMT_ADAPTERREGISTRYINFO,
        D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2, D3DKMT_NODE_PERFDATA, D3DKMT_QUERYADAPTERINFO,
        D3DKMT_SEGMENTSIZEINFO, D3DKMTCloseAdapter, D3DKMTEnumAdapters2, D3DKMTQueryAdapterInfo,
        KMTQAITYPE_ADAPTERPERFDATA, KMTQAITYPE_ADAPTERREGISTRYINFO, KMTQAITYPE_ADAPTERTYPE,
        KMTQAITYPE_GETSEGMENTSIZE, KMTQAITYPE_NODEPERFDATA, KMTQUERYADAPTERINFOTYPE,
    };
    use windows::Wdk::System::SystemInformation::{
        NtQuerySystemInformation, SystemProcessInformation,
    };
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW,
        CM_Get_Device_Interface_ListW, CR_SUCCESS,
    };
    use windows::Win32::Foundation::{
        CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, STATUS_INFO_LENGTH_MISMATCH,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{
        IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR,
        STORAGE_PROPERTY_ID, STORAGE_PROPERTY_QUERY, STORAGE_TEMPERATURE_DATA_DESCRIPTOR,
        StorageDeviceProperty, StorageDeviceTemperatureProperty,
    };
    use windows::Win32::System::Power::{
        BATTERY_CAPACITY_RELATIVE, BATTERY_INFORMATION, BATTERY_QUERY_INFORMATION,
        BatteryInformation, CallNtPowerInformation, GUID_DEVICE_BATTERY,
        IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_TAG, SYSTEM_BATTERY_STATE,
        SystemBatteryState,
    };
    use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    use windows::Win32::System::Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount};
    use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;
    use windows::core::{HSTRING, Owned, PCWSTR};

    use crate::counters::Counters;

    const COUNTERS: [&str; 13] = [
        r"\Processor Information(*)\% Processor Utility",
        r"\Processor Information(*)\% Processor Performance",
        r"\Processor Information(_Total)\Processor Frequency",
        super::THERMAL_ZONE,
        r"\Energy Meter(*)\Power",
        r"\GPU Engine(*)\Utilization Percentage",
        r"\GPU Adapter Memory(*)\Dedicated Usage",
        r"\PhysicalDisk(*)\% Idle Time",
        r"\PhysicalDisk(*)\Disk Read Bytes/sec",
        r"\PhysicalDisk(*)\Disk Write Bytes/sec",
        r"\PhysicalDisk(*)\Avg. Disk sec/Transfer",
        r"\Network Interface(*)\Bytes Received/sec",
        r"\Network Interface(*)\Bytes Sent/sec",
    ];

    /// A graphics card: its handle is closed with it.
    struct Card {
        handle: u32,
        /// As the counters write it.
        luid: String,
        name: String,
        memory: u64,
    }

    impl Drop for Card {
        fn drop(&mut self) {
            let close = D3DKMT_CLOSEADAPTER {
                hAdapter: self.handle,
            };
            unsafe {
                let _ = D3DKMTCloseAdapter(&close);
            }
        }
    }

    struct Drive {
        number: u32,
        handle: HANDLE,
        name: String,
    }

    impl Drop for Drive {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }

    pub struct Sensors {
        counters: Counters,
        cards: Vec<Card>,
        drives: Vec<Drive>,
        /// The battery's health: it changes over months, so it is read once.
        wear: Reading,
    }

    impl Sensors {
        pub fn open() -> Option<Self> {
            let counters = Counters::open(&COUNTERS)?;
            let drives = (0..16).filter_map(drive).collect();
            Some(Self {
                counters,
                cards: cards(),
                drives,
                wear: super::wear(&batteries()),
            })
        }

        pub fn parts(&self) -> Parts {
            let mut parts = Parts::default();
            if let Some(name) = crate::installed::machine_text(
                r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                "ProcessorNameString",
            ) {
                parts.names.insert(Part::Cpu, name.trim().to_string());
            }
            // SAFETY: a plain question.
            let threads = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
            parts.processor = sysinfo::System::physical_core_count()
                .ok()
                .filter(|_| threads > 0)
                .map(|cores| (cores as u32, threads));
            if let Some(memory) = performance() {
                let total = memory.PhysicalTotal as u64 * memory.PageSize as u64;
                parts.totals.insert(Part::Memory, total);
            }
            for (at, card) in self.cards.iter().enumerate() {
                let part = Part::Gpu(at as u32);
                parts.names.insert(part, card.name.clone());
                if card.memory > 0 {
                    parts.totals.insert(part, card.memory);
                }
            }
            for drive in &self.drives {
                parts
                    .names
                    .insert(Part::Disk(drive.number), drive.name.clone());
            }
            parts
        }

        pub fn read(&mut self) -> Reading {
            let mut out = Reading::new();
            if self.counters.collect() {
                self.processor(&mut out);
                self.graphics(&mut out);
                self.disks(&mut out);
                self.network(&mut out);
            }
            memory(&mut out);
            counts(&mut out);
            battery(&mut out);
            out.extend(&self.wear);
            out
        }

        fn processor(&self, out: &mut Reading) {
            let mut add = |quantity, value: f64| out.push(((Part::Cpu, quantity), value));
            for (name, value) in self.counters.values(0) {
                if name == "_Total" {
                    add(Quantity::Usage, value.clamp(0., 100.));
                }
            }
            let base = self.counters.values(2).first().map(|(_, mhz)| *mhz);
            let mut top = 0f64;
            // Group and number inside it: "0,7". Processors in more groups
            // (over 64) go on counting.
            let cores = |values: Vec<(String, f64)>| {
                let mut cores: Vec<((u16, u16), f64)> = values
                    .into_iter()
                    .filter_map(|(name, value)| {
                        let (group, number) = name.split_once(',')?;
                        Some(((group.parse().ok()?, number.parse().ok()?), value))
                    })
                    .collect();
                cores.sort_by_key(|(place, _)| *place);
                cores
            };
            if let Some(base) = base {
                let speed = self.counters.values(1);
                if let Some((_, share)) = speed.iter().find(|(name, _)| name == "_Total") {
                    add(Quantity::Frequency, base * share / 100.);
                }
                for (at, (_, share)) in cores(speed).into_iter().enumerate() {
                    let mhz = base * share / 100.;
                    top = top.max(mhz);
                    add(Quantity::CoreFrequency(at as u16), mhz);
                }
            }
            if top > 0. {
                add(Quantity::TopFrequency, top);
            }
            for (at, (_, use_)) in cores(self.counters.values(0)).into_iter().enumerate() {
                add(Quantity::CoreUsage(at as u16), use_.clamp(0., 100.));
            }
            if let Some(degrees) = super::hottest_zone(&self.counters.values(3)) {
                add(Quantity::Temperature, degrees);
            }
            // The whole processor (package), in milliwatts.
            let watts: f64 = self
                .counters
                .values(4)
                .into_iter()
                .filter(|(name, _)| name.ends_with("_PKG"))
                .map(|(_, milliwatts)| milliwatts / 1000.)
                .sum();
            if watts > 0. {
                add(Quantity::Power, watts);
            }
        }

        fn graphics(&self, out: &mut Reading) {
            let engines = self.counters.values(5);
            let usage = gpu_usage(engines.iter().map(|(name, value)| (name.as_str(), *value)));
            let memory: BTreeMap<String, f64> = self
                .counters
                .values(6)
                .iter()
                .filter_map(|(name, bytes)| Some((gpu_instance(name)?.0, *bytes)))
                .collect();
            for (at, card) in self.cards.iter().enumerate() {
                let part = Part::Gpu(at as u32);
                let mut add = |quantity, value: f64| out.push(((part, quantity), value));
                add(
                    Quantity::Usage,
                    usage.get(&card.luid).copied().unwrap_or(0.),
                );
                if card.memory > 0
                    && let Some(used) = memory.get(&card.luid)
                {
                    add(Quantity::Used, *used);
                }
                // Engine 0 is the 3D one.
                let mut node = D3DKMT_NODE_PERFDATA::default();
                if query(card.handle, KMTQAITYPE_NODEPERFDATA, &mut node) && node.Frequency > 0 {
                    add(Quantity::Frequency, node.Frequency as f64 / 1e6);
                }
                let mut data = D3DKMT_ADAPTER_PERFDATA::default();
                if query(card.handle, KMTQAITYPE_ADAPTERPERFDATA, &mut data) {
                    if data.MemoryFrequency > 0 {
                        add(Quantity::MemoryFrequency, data.MemoryFrequency as f64 / 1e6);
                    }
                    if let Some(degrees) = degrees(&data) {
                        add(Quantity::Temperature, degrees);
                    }
                    if data.FanRPM > 0 && data.FanRPM < 20_000 {
                        add(Quantity::Fan, f64::from(data.FanRPM));
                    }
                }
            }
        }

        fn disks(&self, out: &mut Reading) {
            for (index, quantity) in [
                (7, Quantity::Usage),
                (8, Quantity::Read),
                (9, Quantity::Write),
                (10, Quantity::Response),
            ] {
                // "0 C: D:": the drive's number, then its letters.
                for (name, value) in self.counters.values(index) {
                    let Ok(number) = name.split(' ').next().unwrap_or_default().parse() else {
                        continue;
                    };
                    let value = match quantity {
                        Quantity::Usage => (100. - value).clamp(0., 100.),
                        Quantity::Response => value * 1000.,
                        _ => value,
                    };
                    out.push(((Part::Disk(number), quantity), value));
                }
            }
            for drive in &self.drives {
                if let Some(degrees) = temperature(drive.handle) {
                    out.push(((Part::Disk(drive.number), Quantity::Temperature), degrees));
                }
            }
        }

        fn network(&self, out: &mut Reading) {
            for (index, quantity) in [(11, Quantity::Download), (12, Quantity::Upload)] {
                let total: f64 = self
                    .counters
                    .values(index)
                    .iter()
                    .map(|(_, bytes)| bytes)
                    .sum();
                out.push(((Part::Network, quantity), total));
            }
        }
    }

    fn performance() -> Option<PERFORMANCE_INFORMATION> {
        let mut info = PERFORMANCE_INFORMATION::default();
        let size = size_of::<PERFORMANCE_INFORMATION>() as u32;
        // SAFETY: Windows writes at most `size` bytes.
        unsafe { GetPerformanceInfo(&mut info, size) }.ok()?;
        Some(info)
    }

    fn memory(out: &mut Reading) {
        let Some(info) = performance() else { return };
        let bytes = |pages: usize| pages as f64 * info.PageSize as f64;
        let used = info.PhysicalTotal.saturating_sub(info.PhysicalAvailable);
        for (quantity, value) in [
            (
                Quantity::Usage,
                used as f64 / info.PhysicalTotal.max(1) as f64 * 100.,
            ),
            (Quantity::Used, bytes(used)),
            (Quantity::Available, bytes(info.PhysicalAvailable)),
            (Quantity::Committed, bytes(info.CommitTotal)),
            (Quantity::Cached, bytes(info.SystemCache)),
        ] {
            out.push(((Part::Memory, quantity), value));
        }
    }

    /// Processes, threads and handles, counted as Task Manager does: the sum
    /// over the list of processes. The totals of `GetPerformanceInfo` leave
    /// out the threads of the idle process and add handles of the kernel.
    fn counts(out: &mut Reading) {
        let Some([processes, threads, handles]) = process_totals() else {
            return;
        };
        for (quantity, count) in [
            (Quantity::Processes, processes),
            (Quantity::Threads, threads),
            (Quantity::Handles, handles),
        ] {
            out.push(((Part::Cpu, quantity), f64::from(count)));
        }
    }

    pub(super) fn process_totals() -> Option<[u32; 3]> {
        let mut totals = [0u32; 3];
        each_process(|entry| {
            totals[0] += 1;
            totals[1] += entry.NumberOfThreads;
            totals[2] += entry.HandleCount;
        })?;
        Some(totals)
    }

    pub(super) fn process(name: &str) -> Option<(u64, f64)> {
        let mut found = None;
        each_process(|entry| {
            let image = &entry.ImageName;
            if image.Buffer.is_null() {
                return;
            }
            // SAFETY: the name is in the same buffer as the entry.
            let letters = unsafe {
                std::slice::from_raw_parts(image.Buffer.0, usize::from(image.Length) / 2)
            };
            if String::from_utf16_lossy(letters).eq_ignore_ascii_case(name) {
                // In the reserved bytes: the memory only it uses, then, from
                // the 32nd, its own time and the system's, in 100 ns.
                let number = |at: usize| {
                    let bytes = entry.Reserved1[at..at + 8].try_into();
                    u64::from_le_bytes(bytes.unwrap_or_default())
                };
                found = Some((number(0), (number(32) + number(40)) as f64 / 1e7));
            }
        })?;
        found
    }

    /// Goes through every process, as Windows itself lists them.
    fn each_process(mut see: impl FnMut(&SYSTEM_PROCESS_INFORMATION)) -> Option<()> {
        // In u64s, so that every entry is aligned.
        let mut buffer = vec![0u64; 64 * 1024];
        for _ in 0..4 {
            let size = std::mem::size_of_val(buffer.as_slice()) as u32;
            let mut needed = 0u32;
            // SAFETY: Windows writes at most `size` bytes into the buffer.
            let status = unsafe {
                NtQuerySystemInformation(
                    SystemProcessInformation,
                    buffer.as_mut_ptr().cast(),
                    size,
                    &mut needed,
                )
            };
            if status == STATUS_INFO_LENGTH_MISMATCH {
                // With room for the processes started in the meantime.
                buffer.resize((needed.max(size) as usize + 64 * 1024) / 8, 0);
                continue;
            }
            status.ok().ok()?;
            let mut at = 0usize;
            loop {
                // SAFETY: Windows chains the entries inside the buffer: each
                // begins `NextEntryOffset` bytes after the one before.
                let entry = unsafe {
                    buffer
                        .as_ptr()
                        .byte_add(at)
                        .cast::<SYSTEM_PROCESS_INFORMATION>()
                        .read_unaligned()
                };
                see(&entry);
                if entry.NextEntryOffset == 0 {
                    return Some(());
                }
                at += entry.NextEntryOffset as usize;
            }
        }
        None
    }

    fn battery(out: &mut Reading) {
        let mut state = SYSTEM_BATTERY_STATE::default();
        let size = size_of::<SYSTEM_BATTERY_STATE>() as u32;
        // SAFETY: Windows writes at most `size` bytes.
        let status = unsafe {
            CallNtPowerInformation(
                SystemBatteryState,
                None,
                0,
                Some(&mut state as *mut _ as *mut _),
                size,
            )
        };
        if status.is_err() || !state.BatteryPresent || state.MaxCapacity == 0 {
            return;
        }
        let charge = f64::from(state.RemainingCapacity) / f64::from(state.MaxCapacity) * 100.;
        out.push(((Part::Battery, Quantity::Charge), charge.min(100.)));
        // Milliwatts with a sign: negative while it discharges.
        let watts = f64::from(state.Rate as i32) / 1000.;
        if state.Discharging && watts < 0. {
            out.push(((Part::Battery, Quantity::Discharge), -watts));
        } else if state.Charging && watts > 0. {
            out.push(((Part::Battery, Quantity::Charging), watts));
        }
    }

    /// What each battery of the PC says of itself.
    fn batteries() -> Vec<super::Battery> {
        let mut size = 0;
        // SAFETY: Windows writes the size it needs, then at most that many
        // characters: names with a zero after each and one more at the end.
        let names = unsafe {
            let which = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
            let class = &GUID_DEVICE_BATTERY;
            if CM_Get_Device_Interface_List_SizeW(&mut size, class, PCWSTR::null(), which)
                != CR_SUCCESS
            {
                return Vec::new();
            }
            let mut names = vec![0u16; size as usize];
            if CM_Get_Device_Interface_ListW(class, PCWSTR::null(), &mut names, which) != CR_SUCCESS
            {
                return Vec::new();
            }
            names
        };
        names
            .split(|c| *c == 0)
            .filter(|name| !name.is_empty())
            .filter_map(|name| battery_info(&HSTRING::from_wide(name)))
            .map(|info| super::Battery {
                design: info.DesignedCapacity,
                full: info.FullChargedCapacity,
                cycles: info.CycleCount,
                relative: info.Capabilities & BATTERY_CAPACITY_RELATIVE != 0,
            })
            .collect()
    }

    /// Only questions: nothing of the battery is set.
    fn battery_info(path: &HSTRING) -> Option<BATTERY_INFORMATION> {
        // SAFETY: a plain open, closed when dropped; each question gets the
        // structures Windows documents for it, with their sizes.
        unsafe {
            let handle = Owned::new(
                CreateFileW(
                    path,
                    (GENERIC_READ | GENERIC_WRITE).0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                )
                .ok()?,
            );
            let mut question = BATTERY_QUERY_INFORMATION {
                InformationLevel: BatteryInformation,
                ..Default::default()
            };
            let mut written = 0;
            // The tag of the battery in the slot now; zero: none.
            let no_wait = 0u32;
            DeviceIoControl(
                *handle,
                IOCTL_BATTERY_QUERY_TAG,
                Some(&no_wait as *const _ as *const _),
                size_of::<u32>() as u32,
                Some(&mut question.BatteryTag as *mut _ as *mut _),
                size_of::<u32>() as u32,
                Some(&mut written),
                None,
            )
            .ok()?;
            let mut info = BATTERY_INFORMATION::default();
            DeviceIoControl(
                *handle,
                IOCTL_BATTERY_QUERY_INFORMATION,
                Some(&question as *const _ as *const _),
                size_of::<BATTERY_QUERY_INFORMATION>() as u32,
                Some(&mut info as *mut _ as *mut _),
                size_of::<BATTERY_INFORMATION>() as u32,
                Some(&mut written),
                None,
            )
            .ok()?;
            (question.BatteryTag != 0).then_some(info)
        }
    }

    fn query<T>(adapter: u32, what: KMTQUERYADAPTERINFOTYPE, data: &mut T) -> bool {
        let mut request = D3DKMT_QUERYADAPTERINFO {
            hAdapter: adapter,
            Type: what,
            pPrivateDriverData: data as *mut T as *mut _,
            PrivateDriverDataSize: size_of::<T>() as u32,
        };
        // SAFETY: every caller passes the structure Windows documents for
        // `what`, and its size.
        unsafe { D3DKMTQueryAdapterInfo(&mut request) }.is_ok()
    }

    /// The graphics cards: not Windows' software one nor screens without one.
    /// In tenths of a degree; 0 while the card sleeps.
    fn degrees(data: &D3DKMT_ADAPTER_PERFDATA) -> Option<f64> {
        Some(f64::from(data.Temperature) / 10.).filter(|degrees| (5. ..=125.).contains(degrees))
    }

    pub fn card_degrees() -> Vec<f64> {
        cards()
            .iter()
            .filter_map(|card| {
                let mut data = D3DKMT_ADAPTER_PERFDATA::default();
                query(card.handle, KMTQAITYPE_ADAPTERPERFDATA, &mut data)
                    .then(|| degrees(&data).unwrap_or(0.))
            })
            .collect()
    }

    fn cards() -> Vec<Card> {
        let mut found = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut list = D3DKMT_ENUMADAPTERS2 {
            NumAdapters: found.len() as u32,
            pAdapters: found.as_mut_ptr(),
        };
        // SAFETY: Windows writes at most `NumAdapters` entries.
        if unsafe { D3DKMTEnumAdapters2(&mut list) }.is_err() {
            return Vec::new();
        }
        let mut cards: Vec<Card> = found[..(list.NumAdapters as usize).min(16)]
            .iter()
            .filter_map(|adapter| {
                // Made first: dropping it closes the handle.
                let mut card = Card {
                    handle: adapter.hAdapter,
                    luid: format!(
                        "0x{:08x}_0x{:08x}",
                        adapter.AdapterLuid.HighPart, adapter.AdapterLuid.LowPart
                    ),
                    name: String::new(),
                    memory: 0,
                };
                // Bit 0: it draws; bit 2: it is only software.
                let mut kind = 0u32;
                let known = query(card.handle, KMTQAITYPE_ADAPTERTYPE, &mut kind);
                if !known || kind & 0b101 != 0b001 {
                    return None;
                }
                let mut names = D3DKMT_ADAPTERREGISTRYINFO::default();
                if query(card.handle, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut names) {
                    let name = names.AdapterString;
                    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
                    card.name = String::from_utf16_lossy(&name[..end]);
                }
                let mut sizes = D3DKMT_SEGMENTSIZEINFO::default();
                if query(card.handle, KMTQAITYPE_GETSEGMENTSIZE, &mut sizes) {
                    card.memory = sizes.DedicatedVideoMemorySize;
                }
                Some(card)
            })
            .collect();
        // The one with the most memory first: the dedicated card.
        cards.sort_by_key(|card| std::cmp::Reverse(card.memory));
        cards
    }

    /// Opened without rights on what it holds: only its properties.
    fn drive(number: u32) -> Option<Drive> {
        let path = HSTRING::from(format!(r"\\.\PhysicalDrive{number}"));
        // SAFETY: a plain open; the handle is closed with the drive.
        let handle = unsafe {
            CreateFileW(
                &path,
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .ok()?;
        let mut drive = Drive {
            number,
            handle,
            name: String::new(),
        };
        let mut buffer = [0u64; 128];
        if let Some(size) = property(handle, StorageDeviceProperty, &mut buffer)
            && size >= size_of::<STORAGE_DEVICE_DESCRIPTOR>()
        {
            // SAFETY: Windows filled the structure; the text is read inside
            // the bytes it wrote.
            let (offset, bytes) = unsafe {
                let start = buffer.as_ptr() as *const u8;
                let descriptor = &*(start as *const STORAGE_DEVICE_DESCRIPTOR);
                (
                    descriptor.ProductIdOffset as usize,
                    std::slice::from_raw_parts(start, size),
                )
            };
            if offset > 0 && offset < size {
                let text = &bytes[offset..];
                let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
                drive.name = String::from_utf8_lossy(&text[..end]).trim().to_string();
            }
        }
        Some(drive)
    }

    /// Asks a drive for one of its properties; the bytes Windows wrote.
    fn property(handle: HANDLE, what: STORAGE_PROPERTY_ID, out: &mut [u64]) -> Option<usize> {
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: what,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        let mut written = 0;
        // SAFETY: the sizes are those of the buffers.
        unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some(&query as *const _ as *const _),
                size_of::<STORAGE_PROPERTY_QUERY>() as u32,
                Some(out.as_mut_ptr() as *mut _),
                size_of_val(out) as u32,
                Some(&mut written),
                None,
            )
        }
        .ok()?;
        Some((written as usize).min(size_of_val(out)))
    }

    fn temperature(handle: HANDLE) -> Option<f64> {
        let mut buffer = [0u64; 64];
        let size = property(handle, StorageDeviceTemperatureProperty, &mut buffer)?;
        if size < size_of::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>() {
            return None;
        }
        // SAFETY: Windows filled the structure, its first sensor included.
        let data = unsafe { &*(buffer.as_ptr() as *const STORAGE_TEMPERATURE_DATA_DESCRIPTOR) };
        let degrees = f64::from(data.TemperatureInfo[0].Temperature);
        (data.InfoCount > 0 && (1. ..=125.).contains(&degrees)).then_some(degrees)
    }
}

#[cfg(not(windows))]
mod imp {
    use afla_core::monitor::{Parts, Reading};

    pub struct Sensors;

    impl Sensors {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn parts(&self) -> Parts {
            Parts::default()
        }
        pub fn read(&mut self) -> Reading {
            Reading::new()
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_battery_s_health_is_what_it_still_holds() {
        let battery = Battery {
            design: 76_000,
            full: 60_800,
            cycles: 0,
            relative: false,
        };
        let text = |batteries: &[Battery]| -> Vec<(Quantity, String)> {
            wear(batteries)
                .into_iter()
                .map(|((_, quantity), value)| (quantity, quantity.unit().text(value)))
                .collect()
        };
        let health = |text: &str| (Quantity::Health, text.to_string());
        assert_eq!(
            text(&[battery]),
            [
                health("80%"),
                (Quantity::FullCapacity, "60,8 Wh".into()),
                (Quantity::DesignCapacity, "76,0 Wh".into()),
            ]
        );
        // Two in one PC, and one that only compares its own numbers.
        let second = Battery {
            design: 24_000,
            full: 24_500,
            cycles: 120,
            relative: true,
        };
        assert_eq!(
            text(&[battery, second]),
            [health("85%"), (Quantity::Cycles, "120".into())]
        );
        let unknown = Battery {
            design: u32::MAX,
            ..battery
        };
        assert!(text(&[]).is_empty() && text(&[unknown]).is_empty());
    }

    #[test]
    fn the_basics_are_read_on_any_pc() {
        let mut sensors = Sensors::open().expect("performance counters");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let reading = sensors.read();
        let value = |part, quantity| {
            reading
                .iter()
                .find(|(sensor, _)| *sensor == (part, quantity))
                .map(|(_, value)| *value)
        };
        let memory = value(Part::Memory, Quantity::Usage).expect("memory");
        assert!((1. ..=100.).contains(&memory));
        assert!(value(Part::Cpu, Quantity::Processes).expect("processes") > 5.);
        if let Some(usage) = value(Part::Cpu, Quantity::Usage) {
            assert!((0. ..=100.).contains(&usage));
        }
    }

    /// The list holds this process too, and the idle process, whose threads
    /// (one for each processor at least) `GetPerformanceInfo` leaves out.
    #[test]
    #[cfg(windows)]
    fn processes_threads_and_handles_are_counted_over_the_whole_list() {
        let [processes, threads, handles] = imp::process_totals().expect("the process list");
        assert!(processes > 10);
        assert!(threads > processes);
        assert!(handles > threads);
    }

    #[test]
    #[ignore = "prints what this PC's sensors say; reads only"]
    fn what_this_pc_says() {
        let started = std::time::Instant::now();
        let mut sensors = Sensors::open().expect("performance counters");
        eprintln!("opened in {:?}: {:#?}", started.elapsed(), sensors.parts());
        for _ in 0..2 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let started = std::time::Instant::now();
            let reading = sensors.read();
            eprintln!("read in {:?}", started.elapsed());
            for ((part, quantity), value) in reading {
                eprintln!("  {part:?} {quantity:?} {}", quantity.unit().text(value));
            }
        }
    }
}

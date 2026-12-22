//! What the Live monitor page shows: use, frequencies, temperatures, power and
//! traffic of the PC's parts. Everything comes from Windows itself, without
//! administrator rights and without a driver of ours. What a PC doesn't tell
//! is left out. Reads only.
//!
//! The processor's temperature is the thermal zone its firmware declares
//! (ACPI): Windows gives programs no temperature core by core.

use afla_core::monitor::{Parts, Reading};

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
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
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
        CallNtPowerInformation, SYSTEM_BATTERY_STATE, SystemBatteryState,
    };
    use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    use windows::core::HSTRING;

    use crate::counters::Counters;

    const COUNTERS: [&str; 13] = [
        r"\Processor Information(*)\% Processor Utility",
        r"\Processor Information(*)\% Processor Performance",
        r"\Processor Information(_Total)\Processor Frequency",
        r"\Thermal Zone Information(*)\High Precision Temperature",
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
    }

    impl Sensors {
        pub fn open() -> Option<Self> {
            let counters = Counters::open(&COUNTERS)?;
            let drives = (0..16).filter_map(drive).collect();
            Some(Self {
                counters,
                cards: cards(),
                drives,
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
            battery(&mut out);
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
            // In tenths of kelvin; the hottest zone. Some firmware declares
            // zones that don't measure anything.
            let hottest = self
                .counters
                .values(3)
                .into_iter()
                .map(|(_, tenths)| tenths / 10. - 273.15)
                .filter(|degrees| (5. ..=125.).contains(degrees))
                .max_by(f64::total_cmp);
            if let Some(degrees) = hottest {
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
                    // In tenths of a degree; 0 while the card sleeps.
                    let degrees = f64::from(data.Temperature) / 10.;
                    if (5. ..=125.).contains(&degrees) {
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
        for (quantity, count) in [
            (Quantity::Processes, info.ProcessCount),
            (Quantity::Threads, info.ThreadCount),
            (Quantity::Handles, info.HandleCount),
        ] {
            out.push(((Part::Cpu, quantity), f64::from(count)));
        }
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
    use afla_core::monitor::{Part, Quantity};

    use super::Sensors;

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

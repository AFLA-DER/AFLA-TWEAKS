//! Live system data for AFLA TWEAKS.
//!
//! Only [`tweaks`] changes anything on the PC, and only when the user asks;
//! everything else here just reads. The monitor reads through `sysinfo`; the
//! rest of the app only sees [`afla_core`] types, so the source can be swapped
//! for native Windows APIs.

pub mod admin_tweaks;
pub mod advice;
pub mod app_watch;
pub mod atomic_file;
#[cfg(windows)]
pub mod battery_icon;
pub mod browser;
pub mod clean_driver;
pub mod cleanup;
#[cfg(windows)]
mod com;
pub mod console;
pub mod core_temps;
mod counters;
pub mod desktop;
pub mod devices;
pub mod disk_test;
pub mod disk_wear;
pub mod display;
pub mod dns;
pub mod driver_copy;
pub mod driver_setup;
pub mod drivers;
pub mod epic;
pub mod events;
pub mod exe_info;
pub mod file_clipboard;
pub mod graphics;
pub mod hid;
pub mod home;
pub mod input;
pub mod install;
pub mod installed;
pub mod key_colors;
mod key_ear;
pub mod key_lights;
#[cfg(windows)]
pub mod key_show;
pub mod keyboard_device;
pub mod launch;
pub mod layouts;
pub mod leftovers;
pub mod linux;
pub mod look;
pub mod macro_player;
pub mod magnetic;
pub mod maker_apps;
pub mod memory;
pub mod mouse_device;
pub mod mouse_watch;
pub mod msi;
pub mod native_ssd;
pub mod net_usage;
pub mod network;
pub mod power;
pub mod processes;
pub mod profile_inspector;
pub mod program_window;
pub mod protected;
pub mod ram_chip;
pub mod recovery;
pub mod remap;
pub mod repairs;
pub mod resident;
pub mod schedule;
pub mod screen_watch;
pub mod sensors;
pub mod services;
pub mod session;
mod shortcut_arrow;
pub mod shortcuts;
pub mod signature;
pub mod startup;
pub mod storage;
pub mod tasks;
pub mod thumbnails;
pub mod toast;
pub mod tray;
pub mod tweaks;
pub mod updates;
#[cfg(windows)]
mod upload;
pub mod usb;
pub mod via;
pub mod winget;

use std::time::Instant;

use afla_core::{
    CpuReading, DiskReading, GpuReading, MemoryReading, NetworkReading, ProcessInfo, SystemSnapshot,
};
use sysinfo::{
    DiskKind, Disks, Gpus, Networks, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind,
};

/// This thread gives way to the others: many of them reading folders at once
/// must not slow the window down.
fn give_way() {
    #[cfg(windows)]
    // SAFETY: the handle stands for this thread and needs no closing.
    unsafe {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

/// Takes repeated readings of the system.
///
/// CPU usage and network speed are measured between two readings, so keep one
/// `Sampler` alive and call [`Sampler::sample`] at a steady interval.
pub struct Sampler {
    system: System,
    disks: Option<Disks>,
    networks: Option<Networks>,
    gpus: Option<Gpus>,
    /// Graphics use per process (Windows performance counters).
    gpu_usage: Option<processes::GpuUsage>,
    last_sample: Instant,
}

impl Sampler {
    pub fn new() -> Result<Self, String> {
        let mut system = System::new().map_err(|error| format!("{error:?}"))?;
        // First reading: gives the next sample a baseline for CPU usage.
        system.refresh_cpu_usage();
        system.refresh_cpu_frequency();
        refresh_processes(&mut system);
        Ok(Self {
            system,
            // Each source is optional: a missing one never stops the others.
            disks: Disks::new_with_refreshed_list().ok(),
            networks: Networks::new_with_refreshed_list().ok(),
            gpus: Gpus::new_with_refreshed_list().ok(),
            gpu_usage: processes::GpuUsage::new(),
            last_sample: Instant::now(),
        })
    }

    /// For the Processes page: without the sources it doesn't show.
    pub fn for_processes() -> Result<Self, String> {
        let mut system = System::new().map_err(|error| format!("{error:?}"))?;
        system.refresh_cpu_usage();
        refresh_processes(&mut system);
        Ok(Self {
            system,
            disks: None,
            networks: None,
            gpus: None,
            gpu_usage: processes::GpuUsage::new(),
            last_sample: Instant::now(),
        })
    }

    pub fn sample(&mut self) -> SystemSnapshot {
        let elapsed = self.last_sample.elapsed().as_secs_f64().max(0.001);
        self.last_sample = Instant::now();

        self.system.refresh_cpu_usage();
        self.system.refresh_cpu_frequency();
        self.system.refresh_memory();
        refresh_processes(&mut self.system);

        let cpus = self.system.cpus();
        let logical_cores = cpus.len().max(1);
        let cpu = CpuReading {
            brand: cpus
                .first()
                .map(|cpu| cpu.brand().trim().to_string())
                .unwrap_or_default(),
            logical_cores,
            usage_percent: self.system.global_cpu_usage(),
            per_core_percent: cpus.iter().map(|cpu| cpu.usage()).collect(),
            frequency_mhz: cpus.iter().map(|cpu| cpu.frequency()).max().unwrap_or(0),
        };

        let memory = MemoryReading {
            used_bytes: self.system.used_memory(),
            total_bytes: self.system.total_memory(),
        };

        let gpu_by_pid = self.gpu_usage.as_mut().map(|gpu| gpu.sample());
        let with_window = processes::window_pids();
        let windows_dir = processes::windows_dir();
        let processes = self
            .system
            .processes()
            .values()
            .map(|process| {
                let pid = process.pid().as_u32();
                let details = processes::details_of(pid);
                let exe_path = process.exe().map(|path| path.to_path_buf());
                ProcessInfo {
                    pid,
                    name: process.name().to_string_lossy().into_owned(),
                    // sysinfo reports a share of one core; divide to get a share of the whole CPU.
                    // PID 0 is the "System Idle Process": what the CPU doesn't use.
                    cpu_percent: if pid == 0 {
                        0.
                    } else {
                        process.cpu_usage() / logical_cores as f32
                    },
                    // Its private working set, as Task Manager shows it; sysinfo's
                    // working set also counts memory shared with other processes.
                    memory_bytes: details.private_memory.unwrap_or(process.memory()),
                    kind: afla_core::processes::kind_of(
                        exe_path.as_deref(),
                        with_window.contains(&pid),
                        &windows_dir,
                    ),
                    exe_path,
                    // A process missing from the readings isn't using the GPU.
                    gpu_percent: gpu_by_pid
                        .as_ref()
                        .map(|gpu| gpu.get(&pid).copied().unwrap_or(0.)),
                    priority: details.priority,
                    // From the program's file: the app fills it in from its cache.
                    publisher: None,
                }
            })
            .collect();

        SystemSnapshot {
            cpu,
            memory,
            gpus: self.read_gpus(),
            disks: self.read_disks(),
            network: self.read_network(elapsed),
            processes,
            uptime_secs: System::uptime().unwrap_or(0),
        }
    }

    fn read_disks(&mut self) -> Vec<DiskReading> {
        let Some(disks) = self.disks.as_mut() else {
            return Vec::new();
        };
        disks.refresh(true);
        disk_readings(disks)
    }

    fn read_network(&mut self, elapsed_secs: f64) -> NetworkReading {
        let Some(networks) = self.networks.as_mut() else {
            return NetworkReading::default();
        };
        networks.refresh(true);
        let (received, transmitted) = networks.iter().fold((0u64, 0u64), |(rx, tx), (_, data)| {
            (rx + data.received(), tx + data.transmitted())
        });
        NetworkReading {
            download_per_sec: (received as f64 / elapsed_secs) as u64,
            upload_per_sec: (transmitted as f64 / elapsed_secs) as u64,
        }
    }

    fn read_gpus(&mut self) -> Vec<GpuReading> {
        let Some(gpus) = self.gpus.as_mut() else {
            return Vec::new();
        };
        gpus.refresh(true);
        gpus.iter()
            .map(|gpu| GpuReading {
                name: gpu.model().unwrap_or("GPU").trim().to_string(),
                usage_percent: gpu.usage().map(|usage| usage.clamp(0.0, 100.0)),
                memory_used_bytes: gpu.used_memory(),
                memory_total_bytes: gpu.total_memory(),
            })
            .collect()
    }
}

/// The PC's drives now.
pub fn disks() -> Vec<DiskReading> {
    Disks::new_with_refreshed_list().map_or_else(|_| Vec::new(), |disks| disk_readings(&disks))
}

fn disk_readings(disks: &Disks) -> Vec<DiskReading> {
    let mut readings: Vec<DiskReading> = disks
        .iter()
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| DiskReading {
            mount: disk.mount_point().display().to_string(),
            label: disk.name().to_string_lossy().into_owned(),
            total_bytes: disk.total_space(),
            available_bytes: disk.available_space(),
            is_ssd: match disk.kind() {
                DiskKind::SSD => Some(true),
                DiskKind::HDD => Some(false),
                _ => None,
            },
            removable: disk.is_removable(),
        })
        .collect();
    readings.sort_by(|a, b| a.mount.cmp(&b.mount));
    readings
}

fn refresh_processes(system: &mut System) {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_disk_usage()
            .with_exe(UpdateKind::OnlyIfNotSet),
    );
}

#[cfg(all(test, windows))]
mod tests {
    use afla_core::monitor::Quantity;

    use super::*;

    #[test]
    fn every_process_windows_counts_is_listed() {
        let mut sampler = Sampler::for_processes().unwrap();
        let mut sensors = sensors::Sensors::open().unwrap();
        // One may start or end between the two readings: tried a few times.
        let same = (0..20).any(|_| {
            let listed = sampler.sample().processes;
            let idle = listed.iter().find(|process| process.pid == 0).unwrap();
            assert_eq!(idle.cpu_percent, 0.);
            assert!(!idle.name.is_empty());
            let counted = sensors
                .read()
                .iter()
                .find(|((_, quantity), _)| *quantity == Quantity::Processes)
                .map(|(_, count)| *count as usize);
            counted == Some(listed.len())
        });
        assert!(same);
    }
}

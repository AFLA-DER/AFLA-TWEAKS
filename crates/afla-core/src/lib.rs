//! Shared data types for AFLA TWEAKS.
//!
//! This crate has no UI and makes no operating-system calls, so every other
//! crate can depend on it and its logic can be unit-tested anywhere.

pub mod advice;
pub mod ajazz;
pub mod ajazz_aj200p;
pub mod app_measure;
pub mod arbiter_keys;
pub mod asus_boards;
pub mod asus_mouse;
pub mod atk_keys;
pub mod atk_nearlink;
pub mod attackshark_keys;
pub mod aula;
pub mod aula_keys;
pub mod backup;
pub mod battery_icon;
pub mod board;
pub mod bytech;
pub mod changelog;
pub mod cleanup;
pub mod compx;
pub mod core_temps;
pub mod corsair_bragi;
pub mod dareu_keys;
pub mod darmoshark;
pub mod disk_test;
pub mod disk_wear;
pub mod distributions;
pub mod driver_choices;
pub mod drivers;
pub mod easing;
pub mod eightbitdo;
pub mod emergency_kit;
pub mod endgame;
pub mod epic;
pub mod events;
pub mod finalmouse;
pub mod format;
pub mod gearhub;
pub mod graphics;
pub mod gwolves;
pub mod health;
pub mod history;
pub mod holtek_keys;
pub mod home;
pub mod hsv;
pub mod huawei;
pub mod hyperx;
pub mod hyperx2;
pub mod incott;
pub mod input;
pub mod install_progress;
pub mod intellimouse;
pub mod key_colors;
pub mod key_inside;
pub mod key_lights;
pub mod key_show;
pub mod keyboard;
pub mod keychron;
pub mod keymap;
pub mod kone_xp;
pub mod ksnake;
pub mod leftovers;
pub mod light;
pub mod linux;
pub mod linux_keys;
pub mod log;
pub mod logitech;
pub mod logitech_keys;
pub mod look;
pub mod macros;
pub mod magnetic;
pub mod mchose;
pub mod mchose_keys;
pub mod memory;
pub mod mm712;
pub mod monitor;
pub mod motospeed;
pub mod mouse;
pub mod mouse_profiles;
pub mod net_usage;
pub mod network;
pub mod night_light;
pub mod ninjutso;
pub mod notifications;
pub mod originals;
pub mod party;
pub mod power;
pub mod processes;
pub mod profile;
pub mod pulsar;
pub mod ram_chip;
pub mod rapoo;
pub mod razer;
pub mod razer_keys;
pub mod redgear;
pub mod redragon;
pub mod redragon_compx;
pub mod redragon_keys;
pub mod redragon_m690;
pub mod remap;
pub mod repairs;
pub mod roccat;
pub mod schedule;
pub mod screen_rules;
pub mod screens;
pub mod search;
pub mod service_plan;
pub mod services;
pub mod settings;
pub mod sinowealth;
pub mod slider;
pub mod startup;
pub mod storage;
pub mod tasks;
pub mod title_bar;
pub mod transfer;
pub mod tray;
pub mod tweak_file;
pub mod tweaks;
pub mod updates;
pub mod usb;
pub mod utechsmart;
pub mod vaxee;
pub mod wallhack;
pub mod web_search;
pub mod window_state;
pub mod winget;
pub mod wlmouse_4k;
pub mod wooting_keys;
pub mod wuque_keys;
pub mod xiaomi;
pub mod xvi;

use std::path::PathBuf;

/// One reading of the whole system, taken at a single moment.
#[derive(Clone, Debug, Default)]
pub struct SystemSnapshot {
    pub cpu: CpuReading,
    pub memory: MemoryReading,
    pub gpus: Vec<GpuReading>,
    pub disks: Vec<DiskReading>,
    pub network: NetworkReading,
    pub processes: Vec<ProcessInfo>,
    /// Seconds since Windows started.
    pub uptime_secs: u64,
}

impl SystemSnapshot {
    /// The Windows drive (C:), or the first drive when C: is missing.
    pub fn system_disk(&self) -> Option<&DiskReading> {
        self.disks
            .iter()
            .find(|disk| disk.mount.to_ascii_uppercase().starts_with("C:"))
            .or_else(|| self.disks.first())
    }

    /// The busiest graphics card, when Windows reports one.
    pub fn main_gpu(&self) -> Option<&GpuReading> {
        self.gpus
            .iter()
            .filter(|gpu| gpu.usage_percent.is_some())
            .max_by(|a, b| {
                let a = a.usage_percent.unwrap_or(0.0);
                let b = b.usage_percent.unwrap_or(0.0);
                a.total_cmp(&b)
            })
            .or_else(|| self.gpus.first())
    }
}

#[derive(Clone, Debug, Default)]
pub struct CpuReading {
    /// Marketing name, e.g. "AMD Ryzen 7 7800X3D 8-Core Processor".
    pub brand: String,
    pub logical_cores: usize,
    /// Total usage across all cores, 0-100.
    pub usage_percent: f32,
    /// Usage of each logical core, 0-100.
    pub per_core_percent: Vec<f32>,
    /// Current frequency reported by Windows, in MHz.
    pub frequency_mhz: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryReading {
    pub used_bytes: u64,
    pub total_bytes: u64,
}

impl MemoryReading {
    /// Used memory as a share of the total, 0-100.
    pub fn used_percent(&self) -> f32 {
        share(self.used_bytes, self.total_bytes)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpuReading {
    pub name: String,
    /// 0-100, when Windows reports it.
    pub usage_percent: Option<f32>,
    pub memory_used_bytes: Option<u64>,
    pub memory_total_bytes: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiskReading {
    /// Mount point, e.g. "C:\".
    pub mount: String,
    /// Volume label, e.g. "Windows". Can be empty.
    pub label: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    /// `Some(true)` for SSD, `Some(false)` for HDD, `None` when unknown.
    pub is_ssd: Option<bool>,
    pub removable: bool,
}

impl DiskReading {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    /// Used space as a share of the total, 0-100.
    pub fn used_percent(&self) -> f32 {
        share(self.used_bytes(), self.total_bytes)
    }
}

/// Network throughput summed over every adapter, in bytes per second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetworkReading {
    pub download_per_sec: u64,
    pub upload_per_sec: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    /// Share of the whole CPU (all cores), 0-100, like Task Manager shows it.
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub exe_path: Option<PathBuf>,
    /// Busiest graphics engine it uses, 0-100, like Task Manager's GPU column;
    /// `None` when Windows doesn't say.
    pub gpu_percent: Option<f32>,
    /// Its priority class; `None` when Windows doesn't let us read it.
    pub priority: Option<processes::Priority>,
    /// Who made the program (the company in its file), when known.
    pub publisher: Option<String>,
    /// App, background process or Windows process.
    pub kind: processes::ProcessKind,
}

/// Processes of the same program grouped together, as people think of "apps".
#[derive(Clone, Debug, PartialEq)]
pub struct AppGroup {
    /// Executable name, e.g. "chrome.exe".
    pub name: String,
    pub exe_path: Option<PathBuf>,
    pub process_count: usize,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

/// Groups processes by executable name, busiest first.
pub fn group_by_app(processes: &[ProcessInfo]) -> Vec<AppGroup> {
    let mut groups: Vec<AppGroup> = Vec::new();
    for process in processes {
        let key = process.name.to_lowercase();
        match groups
            .iter_mut()
            .find(|group| group.name.to_lowercase() == key)
        {
            Some(group) => {
                group.process_count += 1;
                group.cpu_percent += process.cpu_percent;
                group.memory_bytes += process.memory_bytes;
                if group.exe_path.is_none() {
                    group.exe_path = process.exe_path.clone();
                }
            }
            None => groups.push(AppGroup {
                name: process.name.clone(),
                exe_path: process.exe_path.clone(),
                process_count: 1,
                cpu_percent: process.cpu_percent,
                memory_bytes: process.memory_bytes,
            }),
        }
    }
    groups.sort_by(|a, b| {
        b.cpu_percent
            .total_cmp(&a.cpu_percent)
            .then(b.memory_bytes.cmp(&a.memory_bytes))
    });
    groups
}

fn share(part: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (part as f64 / total as f64 * 100.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_percent_handles_zero_total() {
        let memory = MemoryReading {
            used_bytes: 10,
            total_bytes: 0,
        };
        assert_eq!(memory.used_percent(), 0.0);
    }

    #[test]
    fn used_percent_is_a_share_of_total() {
        let memory = MemoryReading {
            used_bytes: 8,
            total_bytes: 32,
        };
        assert_eq!(memory.used_percent(), 25.0);
    }

    fn process(name: &str, cpu: f32, memory: u64) -> ProcessInfo {
        ProcessInfo {
            pid: 1,
            name: name.to_string(),
            cpu_percent: cpu,
            memory_bytes: memory,
            exe_path: None,
            gpu_percent: None,
            priority: None,
            publisher: None,
            kind: processes::ProcessKind::Background,
        }
    }

    #[test]
    fn groups_processes_of_the_same_app() {
        let groups = group_by_app(&[
            process("chrome.exe", 1.0, 100),
            process("Code.exe", 3.0, 50),
            process("CHROME.EXE", 2.5, 200),
        ]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].name, "chrome.exe");
        assert_eq!(groups[0].process_count, 2);
        assert_eq!(groups[0].cpu_percent, 3.5);
        assert_eq!(groups[0].memory_bytes, 300);
    }

    #[test]
    fn system_disk_prefers_c() {
        let disk = |mount: &str| DiskReading {
            mount: mount.to_string(),
            ..Default::default()
        };
        let snapshot = SystemSnapshot {
            disks: vec![disk("D:\\"), disk("C:\\")],
            ..Default::default()
        };
        assert_eq!(snapshot.system_disk().unwrap().mount, "C:\\");
    }
}

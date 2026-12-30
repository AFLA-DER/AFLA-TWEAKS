//! Reversible Windows tweaks: which ones exist, and the journal that keeps the
//! original values so every change can be undone exactly.
//!
//! Most tweaks touch only the current user's settings. The ones that write under
//! HKEY_LOCAL_MACHINE or the user's `Software\Policies` need the administrator:
//! the window reads them, the resident (Pro mode) writes them.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TweakId {
    /// Windows Game Mode on.
    GameMode,
    /// Xbox Game Bar background recording off.
    GameDvr,
    /// Submenus open after 100 ms instead of 400 ms.
    MenuDelay,
    /// No minimize/maximize window animations.
    WindowAnimations,
    /// Startup apps launch without the built-in wait.
    StartupDelay,
    /// "Enhance pointer precision" (mouse acceleration) off.
    PointerPrecision,
    /// No ads or suggestions in Start, Settings and the lock screen.
    AdsSuggestions,
    /// No "search highlights" pictures in the search box.
    SearchHighlights,
    /// File extensions shown in Explorer.
    FileExtensions,
    /// Hidden files shown in Explorer.
    HiddenFiles,
    /// Window transparency effects off.
    Transparency,
    /// Shaking a window no longer minimizes the others.
    AeroShake,
    /// The full right-click menu of Windows 10 (Pro only).
    ClassicContextMenu,
    /// Storage Sense cleans temporary files by itself (Pro only).
    StorageSense,
    /// The Shift/Ctrl/Num Lock shortcuts that open accessibility pop-ups off.
    AccessibilityHotkeys,
    /// Calls no longer lower the volume of other sounds.
    CallDucking,
    // With the administrator (Pro only), from Microsoft's documented policies.
    /// Windows no longer keeps the activity history (Timeline).
    ActivityHistory,
    /// Nobody can be invited to control the PC with Remote Assistance.
    RemoteAssistance,
    /// Paths longer than 260 characters, for the programs that support them.
    LongPaths,
    /// Office sends no telemetry (shown only with Office installed).
    OfficeTelemetry,
    /// Feature updates arrive one year later.
    DeferFeatureUpdates,
    /// No restarts for updates between 6:00 and 23:00.
    ActiveHours,
    /// Updates are not shared with other PCs.
    UpdateSharing,
    /// No search indexing on battery.
    IndexOnBattery,
    /// Removable drives are not indexed.
    RemovableIndexing,
    /// Search does not use the location.
    SearchLocation,
    /// Hardware-accelerated GPU scheduling on.
    GpuScheduling,
    /// USB devices are never suspended while plugged in.
    UsbSuspend,
    /// The PCI Express link stays awake while plugged in.
    PciePower,
    /// Disks never stop by themselves while plugged in.
    DiskSleep,
    /// The Wi-Fi card at full power while plugged in.
    WifiPower,
    /// Windows no longer slows down background programs.
    PowerThrottling,
    /// Shutting down really shuts down (no Fast startup).
    FastStartup,
    /// No local name requests to the whole network (LLMNR).
    LocalNames,
    /// Network traffic is not held back while audio or video plays.
    NetworkThrottling,
    /// TCP answers at once instead of gathering small packets (Nagle, delayed
    /// acknowledgments).
    TcpDelays,
    /// The desktop is drawn without overlay planes (MPO), against flickering.
    OverlayPlanes,
    /// No hibernation, and no file for it on the system drive.
    Hibernation,
    /// The arrow on the icons of shortcuts hidden, for every user.
    ShortcutArrow,
    // Since 0.5 (28/12/2026).
    /// Old games in full screen take the screen for themselves.
    FullscreenOptimizations,
    /// Games that use Windows' multimedia scheduler get its high class.
    GamePriority,
    /// Background work keeps 10% of the processor instead of 20% while audio or games play.
    SystemResponsiveness,
    /// The graphics card has 10 seconds to answer instead of 2.
    GpuTimeout,
    /// Memory integrity off: faster games, less protection.
    MemoryIntegrity,
    /// Virtualization-based security off: faster games, less protection.
    VirtualizationSecurity,
    /// The processor's protections against Spectre and Meltdown off.
    CpuMitigations,
    /// Nothing opens by itself when a drive is plugged in.
    AutoPlay,
    /// Bluetooth headphones keep a volume of their own.
    BluetoothVolume,
    /// The Print Screen key copies the screen instead of opening Snipping Tool.
    PrintScreenKey,
    /// Alt+Shift and Ctrl+Shift no longer change the keyboard's language.
    LanguageHotkeys,
    /// No network while the PC is in modern standby.
    StandbyNetwork,
    /// Automatic maintenance never wakes the PC.
    MaintenanceWake,
    /// A program's request for a precise timer holds for the whole PC, as before Windows 10 2004.
    TimerRequests,
    /// No NetBIOS name requests on public networks.
    NetbiosNames,
    /// IPv4 before IPv6, with both still on.
    IpOrder,
    /// No connecting by itself to suggested open Wi-Fi networks.
    OpenHotspots,
    /// File Explorer no longer guesses each folder's type.
    FolderTypes,
    /// No Gallery in File Explorer's side list.
    ExplorerGallery,
    /// Alt+Tab shows windows only, not Edge's tabs.
    AltTabTabs,
    /// Scroll bars always wide.
    WideScrollbars,
    /// JPEG wallpapers without recompression.
    WallpaperQuality,
    /// No widgets: their button, their board, the lock screen, their processes.
    Widgets,
    /// The Start search only looks on this PC.
    WebSearch,
    /// Windows closes by itself the programs that hold up a shutdown.
    StopHungApps,
    /// At shutdown, services have 2 seconds to close instead of 5.
    ServiceStop,
    /// No second, short name (8.3) for each new file.
    ShortNames,
    /// The crash screen shows its technical values.
    BlueScreenDetails,
    /// After a crash the PC waits instead of restarting.
    BlueScreenStays,
    /// A crash saves a small file instead of gigabytes of memory.
    SmallDumps,
    /// Starting and shutting down, Windows says what it is doing.
    VerboseStatus,
    /// The sign-in screen's picture stays sharp.
    SignInBlur,
    /// Windows Update no longer installs drivers.
    DriverUpdates,
    /// Store apps update only when the user says so.
    StoreUpdates,
    /// Store apps stop when their window closes.
    BackgroundApps,
    /// Edge doesn't start with Windows nor stay open when closed.
    EdgeBackground,
    /// Windows' services share fewer processes.
    ServiceGroups,
    /// Windows no longer installs suggested apps by itself.
    SuggestedApps,
    /// No "finish setting up your device" nor welcome pages after updates.
    SetupReminders,
    /// No Microsoft account reminders in Settings and Start.
    AccountNotices,
    /// NVMe drives with Windows' own new driver instead of the SCSI one.
    NativeSsd,
    /// Apps don't get the advertising identifier.
    AdvertisingId,
    /// Diagnostic data is not used for tips and ads.
    TailoredExperiences,
    /// Websites don't read the list of languages.
    WebLanguages,
    /// Windows never asks for feedback.
    FeedbackRequests,
    /// The voice is not sent to Microsoft's online recognition.
    OnlineSpeech,
    /// What is typed and handwritten is not gathered into a personal dictionary.
    TypingData,
    /// The Windows search doesn't look in the accounts' online files.
    CloudSearch,
    /// The Windows search doesn't keep what was searched.
    SearchHistory,
    /// No suggestions to go on with what was open on the phone.
    DeviceResume,
    /// Only the required diagnostic data goes to Microsoft.
    RequiredDiagnostics,
    /// No crash reports to Microsoft.
    ErrorReports,
    /// No Recall and no snapshots of the screen.
    Recall,
    /// No Click to Do.
    ClickToDo,
    /// The clipboard is not shared with other devices.
    CloudClipboard,
    /// No sharing with nearby devices and the phone.
    OtherDevices,
    /// Location off for the whole PC.
    Location,
    // The second round of 28/12/2026, up to a hundred on the page.
    /// The controller's logo button no longer opens Xbox Game Bar.
    GameBarButton,
    /// Windows' plain error beep off.
    SystemBeep,
    /// Windows no longer looks for a proxy on the network (WPAD).
    ProxySearch,
    /// A site's name is asked to one network, not to all of them at once.
    DnsEverywhere,
    /// No layouts over the maximize button nor at the top of the screen.
    SnapLayouts,
    /// No Home in File Explorer's side list.
    ExplorerHome,
    /// No online files in File Explorer's Home.
    CloudFiles,
    /// New shortcuts without "- Shortcut" in their name.
    ShortcutNames,
    /// Each folder window in a process of its own.
    SeparateFolders,
    /// Windows no longer writes when each file was last read.
    LastAccess,
    /// After an update's restart Windows doesn't sign in by itself.
    RestartSignIn,
    /// The settings are not copied to the Microsoft account.
    SettingsSync,
    /// No list of the installed programs for Microsoft.
    AppInventory,
    /// Edge without its sidebar, shopping offers and suggestions.
    EdgeSuggestions,
}

impl TweakId {
    pub const ALL: [TweakId; 110] = [
        TweakId::GameMode,
        TweakId::GameDvr,
        TweakId::StartupDelay,
        TweakId::MenuDelay,
        TweakId::WindowAnimations,
        TweakId::PointerPrecision,
        TweakId::AdsSuggestions,
        TweakId::SearchHighlights,
        TweakId::FileExtensions,
        TweakId::HiddenFiles,
        TweakId::Transparency,
        TweakId::AeroShake,
        TweakId::ClassicContextMenu,
        TweakId::StorageSense,
        TweakId::AccessibilityHotkeys,
        TweakId::CallDucking,
        TweakId::ActivityHistory,
        TweakId::RemoteAssistance,
        TweakId::LongPaths,
        TweakId::OfficeTelemetry,
        TweakId::DeferFeatureUpdates,
        TweakId::ActiveHours,
        TweakId::UpdateSharing,
        TweakId::IndexOnBattery,
        TweakId::RemovableIndexing,
        TweakId::SearchLocation,
        TweakId::GpuScheduling,
        TweakId::UsbSuspend,
        TweakId::PciePower,
        TweakId::DiskSleep,
        TweakId::WifiPower,
        TweakId::PowerThrottling,
        TweakId::FastStartup,
        TweakId::LocalNames,
        TweakId::NetworkThrottling,
        TweakId::TcpDelays,
        TweakId::OverlayPlanes,
        TweakId::Hibernation,
        TweakId::ShortcutArrow,
        TweakId::FullscreenOptimizations,
        TweakId::GamePriority,
        TweakId::SystemResponsiveness,
        TweakId::GpuTimeout,
        TweakId::MemoryIntegrity,
        TweakId::VirtualizationSecurity,
        TweakId::CpuMitigations,
        TweakId::AutoPlay,
        TweakId::BluetoothVolume,
        TweakId::PrintScreenKey,
        TweakId::LanguageHotkeys,
        TweakId::StandbyNetwork,
        TweakId::MaintenanceWake,
        TweakId::TimerRequests,
        TweakId::NetbiosNames,
        TweakId::IpOrder,
        TweakId::OpenHotspots,
        TweakId::FolderTypes,
        TweakId::ExplorerGallery,
        TweakId::AltTabTabs,
        TweakId::WideScrollbars,
        TweakId::WallpaperQuality,
        TweakId::Widgets,
        TweakId::WebSearch,
        TweakId::StopHungApps,
        TweakId::ServiceStop,
        TweakId::ShortNames,
        TweakId::BlueScreenDetails,
        TweakId::BlueScreenStays,
        TweakId::SmallDumps,
        TweakId::VerboseStatus,
        TweakId::SignInBlur,
        TweakId::DriverUpdates,
        TweakId::StoreUpdates,
        TweakId::BackgroundApps,
        TweakId::EdgeBackground,
        TweakId::ServiceGroups,
        TweakId::SuggestedApps,
        TweakId::SetupReminders,
        TweakId::AccountNotices,
        TweakId::NativeSsd,
        TweakId::AdvertisingId,
        TweakId::TailoredExperiences,
        TweakId::WebLanguages,
        TweakId::FeedbackRequests,
        TweakId::OnlineSpeech,
        TweakId::TypingData,
        TweakId::CloudSearch,
        TweakId::SearchHistory,
        TweakId::DeviceResume,
        TweakId::RequiredDiagnostics,
        TweakId::ErrorReports,
        TweakId::Recall,
        TweakId::ClickToDo,
        TweakId::CloudClipboard,
        TweakId::OtherDevices,
        TweakId::Location,
        TweakId::GameBarButton,
        TweakId::SystemBeep,
        TweakId::ProxySearch,
        TweakId::DnsEverywhere,
        TweakId::SnapLayouts,
        TweakId::ExplorerHome,
        TweakId::CloudFiles,
        TweakId::ShortcutNames,
        TweakId::SeparateFolders,
        TweakId::LastAccess,
        TweakId::RestartSignIn,
        TweakId::SettingsSync,
        TweakId::AppInventory,
        TweakId::EdgeSuggestions,
    ];

    pub fn key(self) -> &'static str {
        match self {
            TweakId::GameMode => "game_mode",
            TweakId::GameDvr => "game_dvr",
            TweakId::MenuDelay => "menu_delay",
            TweakId::WindowAnimations => "window_animations",
            TweakId::StartupDelay => "startup_delay",
            TweakId::PointerPrecision => "pointer_precision",
            TweakId::AdsSuggestions => "ads_suggestions",
            TweakId::SearchHighlights => "search_highlights",
            TweakId::FileExtensions => "file_extensions",
            TweakId::HiddenFiles => "hidden_files",
            TweakId::Transparency => "transparency",
            TweakId::AeroShake => "aero_shake",
            TweakId::ClassicContextMenu => "classic_context_menu",
            TweakId::StorageSense => "storage_sense",
            TweakId::AccessibilityHotkeys => "accessibility_hotkeys",
            TweakId::CallDucking => "call_ducking",
            TweakId::ActivityHistory => "activity_history",
            TweakId::RemoteAssistance => "remote_assistance",
            TweakId::LongPaths => "long_paths",
            TweakId::OfficeTelemetry => "office_telemetry",
            TweakId::DeferFeatureUpdates => "defer_feature_updates",
            TweakId::ActiveHours => "active_hours",
            TweakId::UpdateSharing => "update_sharing",
            TweakId::IndexOnBattery => "index_on_battery",
            TweakId::RemovableIndexing => "removable_indexing",
            TweakId::SearchLocation => "search_location",
            TweakId::GpuScheduling => "gpu_scheduling",
            TweakId::UsbSuspend => "usb_suspend",
            TweakId::PciePower => "pcie_power",
            TweakId::DiskSleep => "disk_sleep",
            TweakId::WifiPower => "wifi_power",
            TweakId::PowerThrottling => "power_throttling",
            TweakId::FastStartup => "fast_startup",
            TweakId::LocalNames => "local_names",
            TweakId::NetworkThrottling => "network_throttling",
            TweakId::TcpDelays => "tcp_delays",
            TweakId::OverlayPlanes => "overlay_planes",
            TweakId::Hibernation => "hibernation",
            TweakId::ShortcutArrow => "shortcut_arrow",
            TweakId::FullscreenOptimizations => "fullscreen_optimizations",
            TweakId::GamePriority => "game_priority",
            TweakId::SystemResponsiveness => "system_responsiveness",
            TweakId::GpuTimeout => "gpu_timeout",
            TweakId::MemoryIntegrity => "memory_integrity",
            TweakId::VirtualizationSecurity => "virtualization_security",
            TweakId::CpuMitigations => "cpu_mitigations",
            TweakId::AutoPlay => "auto_play",
            TweakId::BluetoothVolume => "bluetooth_volume",
            TweakId::PrintScreenKey => "print_screen_key",
            TweakId::LanguageHotkeys => "language_hotkeys",
            TweakId::StandbyNetwork => "standby_network",
            TweakId::MaintenanceWake => "maintenance_wake",
            TweakId::TimerRequests => "timer_requests",
            TweakId::NetbiosNames => "netbios_names",
            TweakId::IpOrder => "ip_order",
            TweakId::OpenHotspots => "open_hotspots",
            TweakId::FolderTypes => "folder_types",
            TweakId::ExplorerGallery => "explorer_gallery",
            TweakId::AltTabTabs => "alt_tab_tabs",
            TweakId::WideScrollbars => "wide_scrollbars",
            TweakId::WallpaperQuality => "wallpaper_quality",
            TweakId::Widgets => "widgets",
            TweakId::WebSearch => "web_search",
            TweakId::StopHungApps => "stop_hung_apps",
            TweakId::ServiceStop => "service_stop",
            TweakId::ShortNames => "short_names",
            TweakId::BlueScreenDetails => "blue_screen_details",
            TweakId::BlueScreenStays => "blue_screen_stays",
            TweakId::SmallDumps => "small_dumps",
            TweakId::VerboseStatus => "verbose_status",
            TweakId::SignInBlur => "sign_in_blur",
            TweakId::DriverUpdates => "driver_updates",
            TweakId::StoreUpdates => "store_updates",
            TweakId::BackgroundApps => "background_apps",
            TweakId::EdgeBackground => "edge_background",
            TweakId::ServiceGroups => "service_groups",
            TweakId::SuggestedApps => "suggested_apps",
            TweakId::SetupReminders => "setup_reminders",
            TweakId::AccountNotices => "account_notices",
            TweakId::NativeSsd => "native_ssd",
            TweakId::AdvertisingId => "advertising_id",
            TweakId::TailoredExperiences => "tailored_experiences",
            TweakId::WebLanguages => "web_languages",
            TweakId::FeedbackRequests => "feedback_requests",
            TweakId::OnlineSpeech => "online_speech",
            TweakId::TypingData => "typing_data",
            TweakId::CloudSearch => "cloud_search",
            TweakId::SearchHistory => "search_history",
            TweakId::DeviceResume => "device_resume",
            TweakId::RequiredDiagnostics => "required_diagnostics",
            TweakId::ErrorReports => "error_reports",
            TweakId::Recall => "recall",
            TweakId::ClickToDo => "click_to_do",
            TweakId::CloudClipboard => "cloud_clipboard",
            TweakId::OtherDevices => "other_devices",
            TweakId::Location => "location",
            TweakId::GameBarButton => "game_bar_button",
            TweakId::SystemBeep => "system_beep",
            TweakId::ProxySearch => "proxy_search",
            TweakId::DnsEverywhere => "dns_everywhere",
            TweakId::SnapLayouts => "snap_layouts",
            TweakId::ExplorerHome => "explorer_home",
            TweakId::CloudFiles => "cloud_files",
            TweakId::ShortcutNames => "shortcut_names",
            TweakId::SeparateFolders => "separate_folders",
            TweakId::LastAccess => "last_access",
            TweakId::RestartSignIn => "restart_sign_in",
            TweakId::SettingsSync => "settings_sync",
            TweakId::AppInventory => "app_inventory",
            TweakId::EdgeSuggestions => "edge_suggestions",
        }
    }

    /// The group of the page it is in.
    pub fn category(self) -> TweakCategory {
        match self {
            TweakId::GameMode
            | TweakId::GameDvr
            | TweakId::GpuScheduling
            | TweakId::OverlayPlanes
            | TweakId::WindowAnimations
            | TweakId::Transparency
            | TweakId::FullscreenOptimizations
            | TweakId::GamePriority
            | TweakId::SystemResponsiveness
            | TweakId::GpuTimeout
            | TweakId::MemoryIntegrity
            | TweakId::VirtualizationSecurity
            | TweakId::CpuMitigations
            | TweakId::GameBarButton => TweakCategory::Graphics,
            TweakId::PointerPrecision
            | TweakId::AccessibilityHotkeys
            | TweakId::CallDucking
            | TweakId::UsbSuspend
            | TweakId::AutoPlay
            | TweakId::BluetoothVolume
            | TweakId::PrintScreenKey
            | TweakId::LanguageHotkeys
            | TweakId::SystemBeep => TweakCategory::Hardware,
            TweakId::PciePower
            | TweakId::DiskSleep
            | TweakId::PowerThrottling
            | TweakId::FastStartup
            | TweakId::Hibernation
            | TweakId::IndexOnBattery
            | TweakId::StandbyNetwork
            | TweakId::MaintenanceWake
            | TweakId::TimerRequests => TweakCategory::Power,
            TweakId::WifiPower
            | TweakId::NetworkThrottling
            | TweakId::TcpDelays
            | TweakId::UpdateSharing
            | TweakId::LocalNames
            | TweakId::RemoteAssistance
            | TweakId::NetbiosNames
            | TweakId::IpOrder
            | TweakId::OpenHotspots
            | TweakId::ProxySearch
            | TweakId::DnsEverywhere => TweakCategory::Network,
            TweakId::MenuDelay
            | TweakId::AeroShake
            | TweakId::ClassicContextMenu
            | TweakId::FileExtensions
            | TweakId::HiddenFiles
            | TweakId::ShortcutArrow
            | TweakId::FolderTypes
            | TweakId::ExplorerGallery
            | TweakId::AltTabTabs
            | TweakId::WideScrollbars
            | TweakId::WallpaperQuality
            | TweakId::Widgets
            | TweakId::WebSearch
            | TweakId::SnapLayouts
            | TweakId::ExplorerHome
            | TweakId::CloudFiles
            | TweakId::ShortcutNames
            | TweakId::SeparateFolders => TweakCategory::Explorer,
            TweakId::StartupDelay
            | TweakId::LongPaths
            | TweakId::StorageSense
            | TweakId::RemovableIndexing
            | TweakId::DeferFeatureUpdates
            | TweakId::ActiveHours
            | TweakId::StopHungApps
            | TweakId::ServiceStop
            | TweakId::ShortNames
            | TweakId::BlueScreenDetails
            | TweakId::BlueScreenStays
            | TweakId::SmallDumps
            | TweakId::VerboseStatus
            | TweakId::SignInBlur
            | TweakId::DriverUpdates
            | TweakId::StoreUpdates
            | TweakId::BackgroundApps
            | TweakId::EdgeBackground
            | TweakId::ServiceGroups
            | TweakId::SuggestedApps
            | TweakId::SetupReminders
            | TweakId::AccountNotices
            | TweakId::NativeSsd
            | TweakId::LastAccess
            | TweakId::RestartSignIn => TweakCategory::Windows,
            TweakId::AdsSuggestions
            | TweakId::SearchHighlights
            | TweakId::ActivityHistory
            | TweakId::OfficeTelemetry
            | TweakId::SearchLocation
            | TweakId::AdvertisingId
            | TweakId::TailoredExperiences
            | TweakId::WebLanguages
            | TweakId::FeedbackRequests
            | TweakId::OnlineSpeech
            | TweakId::TypingData
            | TweakId::CloudSearch
            | TweakId::SearchHistory
            | TweakId::DeviceResume
            | TweakId::RequiredDiagnostics
            | TweakId::ErrorReports
            | TweakId::Recall
            | TweakId::ClickToDo
            | TweakId::CloudClipboard
            | TweakId::OtherDevices
            | TweakId::Location
            | TweakId::SettingsSync
            | TweakId::AppInventory
            | TweakId::EdgeSuggestions => TweakCategory::Privacy,
        }
    }

    /// Whether the Tweaks page has it. The others have their switch on another
    /// page (Personalize, Power, Mouse): the user's request of 28/12/2026.
    pub fn on_page(self) -> bool {
        !matches!(
            self,
            TweakId::FileExtensions
                | TweakId::HiddenFiles
                | TweakId::Transparency
                | TweakId::WindowAnimations
                | TweakId::ShortcutArrow
                | TweakId::UsbSuspend
                | TweakId::PciePower
                | TweakId::DiskSleep
                | TweakId::WifiPower
                | TweakId::PointerPrecision
        )
    }

    /// When the change is visible.
    pub fn takes_effect(self) -> Effect {
        catalog(self).map_or(Effect::Now, |tweak| tweak.effect)
    }

    /// How careful one should be before turning it on (see [`Risk`]).
    pub fn risk(self) -> Risk {
        catalog(self).map_or(Risk::Low, |tweak| tweak.risk)
    }

    /// Shown only in Pro mode (the medium-risk ones).
    pub fn pro_only(self) -> bool {
        catalog(self).is_some_and(|tweak| tweak.pro_only)
    }
}

/// The groups of the Optimization page, in its order (the author's request
/// of 22/12/2026).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TweakCategory {
    /// Games, graphics card and window effects.
    Graphics,
    /// Mouse, keyboard, audio and USB.
    Hardware,
    Power,
    Network,
    /// Menus, File Explorer, the taskbar and its search.
    Explorer,
    /// Startup, updates, crashes and what Windows does by itself.
    Windows,
    Privacy,
}

impl TweakCategory {
    /// In the order of the enum.
    pub const ALL: [Self; 7] = [
        Self::Graphics,
        Self::Hardware,
        Self::Power,
        Self::Network,
        Self::Explorer,
        Self::Windows,
        Self::Privacy,
    ];
}

// ---------------------------------------------------------------- Catalog

/// What a registry write puts in a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegKind {
    Dword(u32),
    Str(&'static str),
}

/// Which registry hive a value lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    /// The user's own hive: HKCU in the window, `HKU\<SID>` in the resident.
    User,
    /// HKEY_LOCAL_MACHINE.
    Machine,
}

/// One registry value a catalog tweak writes.
#[derive(Clone, Copy, Debug)]
pub struct RegOp {
    pub root: Root,
    /// Key path under the root, without a leading backslash.
    pub path: &'static str,
    /// Value name; empty means the key's default value.
    pub name: &'static str,
    /// What the tweak sets.
    pub on: RegKind,
    /// What to write when switching off with no saved original (or when the
    /// original was already optimized); `None` deletes the value.
    pub off: Option<RegKind>,
    /// A missing value counts as on: Windows' own choice is the tweak's.
    pub absent_is_on: bool,
}

/// A setting a tweak changes through SystemParametersInfo, for the user the
/// window runs as (never from the resident). Saved as `SavedValue::Number`,
/// or `SavedValue::Mouse` for the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemParam {
    /// SPI_SETMENUSHOWDELAY, in milliseconds: on at `on` or less.
    MenuShowDelay { on: u32, off: u32 },
    /// SPI_SETANIMATION, the minimize and maximize animations (iMinAnimate).
    MinAnimate { on: i32, off: i32 },
    /// SPI_SETMOUSE: two thresholds and the acceleration; on while the
    /// acceleration is the one of `on`.
    Mouse { on: [i32; 3], off: [i32; 3] },
    /// A setting of the power plan in use, only for when the PC is plugged in
    /// (on battery nothing changes). Saved as `SavedValue::Power`.
    PluggedIn {
        /// As `powercfg` names it, for the technical line.
        name: &'static str,
        group: u128,
        setting: u128,
        on: u32,
        off: u32,
    },
}

/// A tweak made only of registry writes, run by one generic engine.
#[derive(Clone, Copy, Debug)]
pub struct CatalogTweak {
    pub id: TweakId,
    pub risk: Risk,
    pub effect: Effect,
    pub pro_only: bool,
    pub ops: &'static [RegOp],
    /// Settings changed through SystemParametersInfo, after the registry values.
    pub params: &'static [SystemParam],
    /// A key (under HKCU) that the tweak creates: undoing deletes it, with
    /// everything below, if it did not exist before.
    pub undo_deletes_key: Option<&'static str>,
}

const CURRENT_VERSION: &str = r"Software\Microsoft\Windows\CurrentVersion";

/// A key path below `HKCU\Software\Microsoft\Windows\CurrentVersion`.
macro_rules! cv {
    ($rest:literal) => {
        concat!(r"Software\Microsoft\Windows\CurrentVersion", $rest)
    };
}

const CONTENT_DELIVERY: &str = cv!(r"\ContentDeliveryManager");
const EXPLORER_ADVANCED: &str = cv!(r"\Explorer\Advanced");
const STORAGE_POLICY: &str = cv!(r"\StorageSense\Parameters\StoragePolicy");
const CLASSIC_MENU_KEY: &str = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";

/// A number the tweak sets; `off` is the number to write when switching off
/// without a saved original (`None` deletes the value).
const fn dword(path: &'static str, name: &'static str, on: u32, off: Option<u32>) -> RegOp {
    RegOp {
        root: Root::User,
        path,
        name,
        on: RegKind::Dword(on),
        off: match off {
            Some(value) => Some(RegKind::Dword(value)),
            None => None,
        },
        absent_is_on: false,
    }
}

const fn text(
    path: &'static str,
    name: &'static str,
    on: &'static str,
    off: &'static str,
) -> RegOp {
    RegOp {
        root: Root::User,
        path,
        name,
        on: RegKind::Str(on),
        off: Some(RegKind::Str(off)),
        absent_is_on: false,
    }
}

/// A number under HKEY_LOCAL_MACHINE (needs the administrator).
const fn machine(path: &'static str, name: &'static str, on: u32, off: Option<u32>) -> RegOp {
    let op = dword(path, name, on, off);
    RegOp {
        root: Root::Machine,
        ..op
    }
}

/// A text under HKEY_LOCAL_MACHINE.
const fn machine_text(
    path: &'static str,
    name: &'static str,
    on: &'static str,
    off: Option<&'static str>,
) -> RegOp {
    RegOp {
        root: Root::Machine,
        path,
        name,
        on: RegKind::Str(on),
        off: match off {
            Some(value) => Some(RegKind::Str(value)),
            None => None,
        },
        absent_is_on: false,
    }
}

/// A text of the user that Windows doesn't have on its own.
const fn no_default(path: &'static str, name: &'static str, on: &'static str) -> RegOp {
    RegOp {
        root: Root::User,
        ..machine_text(path, name, on, None)
    }
}

/// The icon drawn over shortcuts while their arrow is hidden: empty, written
/// by `afla_system::shortcut_arrow` in the emergency kit's folder.
pub const HIDDEN_ARROW: &str = r"%SystemDrive%\AFLA TWEAKS Ripristino\freccia-nascosta.ico,0";
/// The one used up to 0.4.1: black squares after a restart. It still counts
/// as hidden, so undo works.
pub const OLD_HIDDEN_ARROW: &str = r"%windir%\System32\shell32.dll,-50";

const SEARCH_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\Windows Search";
const UPDATE_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const SYSTEM_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
const AI_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI";
const SYNC_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\SettingSync";
const EDGE_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Edge";
const DNS_CLIENT: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient";
/// "Allow network connectivity during connected-standby".
const WIDGETS: &str = r"SOFTWARE\Policies\Microsoft\Dsh";
const STANDBY_NETWORK: &str =
    r"SOFTWARE\Policies\Microsoft\Power\PowerSettings\f15576e8-98b7-4186-b944-eafa664402d9";
const GAME_STORE: &str = r"System\GameConfigStore";
const MULTIMEDIA: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
const GAMES_TASK: &str =
    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games";
const MEMORY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
const CRASH: &str = r"SYSTEM\CurrentControlSet\Control\CrashControl";
const LANGUAGE_KEYS: &str = r"Keyboard Layout\Toggle";
const FEEDBACK: &str = r"Software\Microsoft\Siuf\Rules";
const HOME: &str = r"Software\Classes\CLSID\{f874310e-b6b7-47dc-bc84-b9e6b38f5903}";
const GALLERY: &str = r"Software\Classes\CLSID\{e88865ea-0e1c-4e20-9aa6-edcd0212c87c}";
/// Windows features turned on before Microsoft does (native NVMe).
const FEATURES: &str = r"SYSTEM\CurrentControlSet\Policies\Microsoft\FeatureManagement\Overrides";

/// Stands for a network card in a path: `afla_system::tweaks::here` puts the
/// cards of this PC in its place.
pub const CARD: &str = "{card}";
const TCP_CARD: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{card}";

/// The tweaks that need the administrator come first. Every value of those is
/// checked against Microsoft Learn (Policy CSP, ADMX or the Win32 docs); see
/// `ottimizzazioni-da-importare.md` in the private docs vault. Policies switch
/// off by deleting the value: an absent policy is Windows' own choice.
pub const CATALOG: [CatalogTweak; 110] = [
    CatalogTweak {
        id: TweakId::ActivityHistory,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[
            machine(
                r"SOFTWARE\Policies\Microsoft\Windows\System",
                "EnableActivityFeed",
                0,
                None,
            ),
            machine(
                r"SOFTWARE\Policies\Microsoft\Windows\System",
                "PublishUserActivities",
                0,
                None,
            ),
        ],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::RemoteAssistance,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // The setting of System Properties, not the policy: it stays editable.
        // Windows' own choice is 1 (allowed).
        ops: &[machine(
            r"SYSTEM\CurrentControlSet\Control\Remote Assistance",
            "fAllowToGetHelp",
            0,
            Some(1),
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::LongPaths,
        risk: Risk::High,
        effect: Effect::NextRestart,
        pro_only: true,
        ops: &[machine(
            r"SYSTEM\CurrentControlSet\Control\FileSystem",
            "LongPathsEnabled",
            1,
            Some(0),
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::OfficeTelemetry,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // 3 = neither required nor optional diagnostic data (Microsoft 365 Apps
        // privacy controls). User policy: read-only without the administrator.
        ops: &[dword(
            r"Software\Policies\Microsoft\office\common\clienttelemetry",
            "SendTelemetry",
            3,
            None,
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::DeferFeatureUpdates,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // 365 days is the maximum for the general availability channel.
        ops: &[
            machine(UPDATE_POLICY, "DeferFeatureUpdates", 1, None),
            machine(UPDATE_POLICY, "DeferFeatureUpdatesPeriodInDays", 365, None),
        ],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::ActiveHours,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // 17 hours, inside Windows' default maximum range of 18.
        ops: &[
            machine(UPDATE_POLICY, "SetActiveHours", 1, None),
            machine(UPDATE_POLICY, "ActiveHoursStart", 6, None),
            machine(UPDATE_POLICY, "ActiveHoursEnd", 23, None),
        ],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::UpdateSharing,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // 0 = HTTP only, no peering (Delivery Optimization reference).
        ops: &[machine(
            r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
            "DODownloadMode",
            0,
            None,
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::IndexOnBattery,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[machine(SEARCH_POLICY, "PreventIndexOnBattery", 1, None)],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::RemovableIndexing,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[machine(
            SEARCH_POLICY,
            "DisableRemovableDriveIndexing",
            1,
            None,
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::SearchLocation,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[machine(SEARCH_POLICY, "AllowSearchToUseLocation", 0, None)],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::GameMode,
        risk: Risk::Safe,
        effect: Effect::NextGame,
        pro_only: false,
        // Windows 11 turns Game Mode on unless the value says 0.
        ops: &[RegOp {
            absent_is_on: true,
            ..dword(
                r"Software\Microsoft\GameBar",
                "AutoGameModeEnabled",
                1,
                Some(0),
            )
        }],
        params: &[],
        undo_deletes_key: None,
    },
    // Something works differently afterwards for the Low ones: Win+Alt+R no
    // longer records, windows no longer animate, the mouse feels different.
    CatalogTweak {
        id: TweakId::GameDvr,
        risk: Risk::Low,
        effect: Effect::NextGame,
        pro_only: false,
        ops: &[
            dword(r"System\GameConfigStore", "GameDVR_Enabled", 0, Some(1)),
            dword(cv!(r"\GameDVR"), "AppCaptureEnabled", 0, Some(1)),
        ],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::StartupDelay,
        risk: Risk::Safe,
        effect: Effect::NextSignIn,
        pro_only: false,
        ops: &[dword(
            cv!(r"\Explorer\Serialize"),
            "StartupDelayInMSec",
            0,
            None,
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::MenuDelay,
        risk: Risk::Safe,
        effect: Effect::Now,
        pro_only: false,
        ops: &[],
        // 400 ms is Windows' own choice.
        params: &[SystemParam::MenuShowDelay { on: 100, off: 400 }],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::WindowAnimations,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        ops: &[],
        params: &[SystemParam::MinAnimate { on: 0, off: 1 }],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::PointerPrecision,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        ops: &[],
        // 6, 10, 1 is Windows' own choice (acceleration on).
        params: &[SystemParam::Mouse {
            on: [0, 0, 0],
            off: [6, 10, 1],
        }],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::AdsSuggestions,
        risk: Risk::Safe,
        effect: Effect::Now,
        pro_only: false,
        ops: &[
            dword(CONTENT_DELIVERY, "SubscribedContent-338388Enabled", 0, None),
            dword(CONTENT_DELIVERY, "SubscribedContent-338389Enabled", 0, None),
            dword(CONTENT_DELIVERY, "SubscribedContent-353694Enabled", 0, None),
            dword(CONTENT_DELIVERY, "SubscribedContent-353696Enabled", 0, None),
            dword(CONTENT_DELIVERY, "SystemPaneSuggestionsEnabled", 0, None),
            dword(CONTENT_DELIVERY, "SoftLandingEnabled", 0, None),
            dword(EXPLORER_ADVANCED, "ShowSyncProviderNotifications", 0, None),
            dword(EXPLORER_ADVANCED, "Start_IrisRecommendations", 0, None),
        ],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::SearchHighlights,
        risk: Risk::Safe,
        effect: Effect::Now,
        pro_only: false,
        ops: &[dword(
            cv!(r"\SearchSettings"),
            "IsDynamicSearchBoxEnabled",
            0,
            None,
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::FileExtensions,
        risk: Risk::Safe,
        effect: Effect::Now,
        pro_only: false,
        // Windows hides extensions unless the value says 0.
        ops: &[dword(EXPLORER_ADVANCED, "HideFileExt", 0, Some(1))],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::HiddenFiles,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        // 1 shows hidden files; 2 is Windows' own choice (hidden).
        ops: &[dword(EXPLORER_ADVANCED, "Hidden", 1, Some(2))],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::Transparency,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        ops: &[dword(
            cv!(r"\Themes\Personalize"),
            "EnableTransparency",
            0,
            Some(1),
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::AeroShake,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        ops: &[dword(EXPLORER_ADVANCED, "DisallowShaking", 1, None)],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::ClassicContextMenu,
        risk: Risk::Medium,
        effect: Effect::ExplorerRestart,
        pro_only: true,
        // The key's default value set to an empty text brings the old menu back.
        ops: &[RegOp {
            root: Root::User,
            path: concat!(
                r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}",
                r"\InprocServer32"
            ),
            name: "",
            on: RegKind::Str(""),
            off: None,
            absent_is_on: false,
        }],
        params: &[],
        undo_deletes_key: Some(CLASSIC_MENU_KEY),
    },
    CatalogTweak {
        id: TweakId::StorageSense,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[
            dword(STORAGE_POLICY, "01", 1, None),
            dword(STORAGE_POLICY, "04", 1, None),
            dword(STORAGE_POLICY, "08", 1, None),
            dword(STORAGE_POLICY, "256", 30, None),
            dword(STORAGE_POLICY, "2048", 30, None),
        ],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::AccessibilityHotkeys,
        risk: Risk::Low,
        effect: Effect::NextSignIn,
        pro_only: false,
        ops: &[
            text(
                r"Control Panel\Accessibility\StickyKeys",
                "Flags",
                "506",
                "510",
            ),
            text(
                r"Control Panel\Accessibility\Keyboard Response",
                "Flags",
                "122",
                "126",
            ),
            text(
                r"Control Panel\Accessibility\ToggleKeys",
                "Flags",
                "58",
                "62",
            ),
        ],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::CallDucking,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        // 3 = do nothing; Windows' own choice (1) lowers other sounds by 80%.
        ops: &[dword(
            r"Software\Microsoft\Multimedia\Audio",
            "UserDuckingPreference",
            3,
            Some(1),
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::GpuScheduling,
        risk: Risk::Medium,
        effect: Effect::NextRestart,
        pro_only: true,
        // The switch of Settings › Display › Graphics: 2 on, 1 off.
        ops: &[machine(
            r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
            "HwSchMode",
            2,
            Some(1),
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::PowerThrottling,
        risk: Risk::Medium,
        effect: Effect::NextRestart,
        pro_only: true,
        // The policy "Turn off Power Throttling" (Power.admx) writes here.
        ops: &[machine(
            r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling",
            "PowerThrottlingOff",
            1,
            None,
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::FastStartup,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // The switch of Control Panel › Power Options; Windows' choice is 1.
        ops: &[machine(
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Power",
            "HiberbootEnabled",
            0,
            Some(1),
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::LocalNames,
        risk: Risk::Medium,
        effect: Effect::NextRestart,
        pro_only: true,
        // The policy "Turn off multicast name resolution" (DnsClient.admx).
        ops: &[machine(
            r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient",
            "EnableMulticast",
            0,
            None,
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::NetworkThrottling,
        risk: Risk::Medium,
        effect: Effect::NextRestart,
        pro_only: true,
        // 10 unless changed, 0xFFFFFFFF for no limit.
        ops: &[machine(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
            "NetworkThrottlingIndex",
            u32::MAX,
            Some(10),
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::TcpDelays,
        risk: Risk::Medium,
        effect: Effect::NextRestart,
        pro_only: true,
        // TcpAckFrequency: Microsoft KB 328890. TcpNoDelay has no Microsoft
        // page for this key. Once per network card (`CARD`).
        ops: &[
            machine(TCP_CARD, "TcpAckFrequency", 1, None),
            machine(TCP_CARD, "TcpNoDelay", 1, None),
        ],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::OverlayPlanes,
        risk: Risk::High,
        effect: Effect::NextRestart,
        pro_only: true,
        // NVIDIA's own fix for flickering (answer 5157); undo deletes it.
        ops: &[machine(
            r"SOFTWARE\Microsoft\Windows\Dwm",
            "OverlayTestMode",
            5,
            None,
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::Hibernation,
        risk: Risk::High,
        effect: Effect::Now,
        pro_only: true,
        // Only the state and the original: `powercfg /hibernate` makes the
        // change, and it also deletes or creates the file.
        ops: &[machine(
            r"SYSTEM\CurrentControlSet\Control\Power",
            "HibernateEnabled",
            0,
            Some(1),
        )],
        params: &[],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::ShortcutArrow,
        risk: Risk::Medium,
        effect: Effect::ExplorerRestart,
        pro_only: true,
        // Icon 29 is the arrow over a shortcut.
        ops: &[RegOp {
            root: Root::Machine,
            path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons",
            name: "29",
            on: RegKind::Str(HIDDEN_ARROW),
            off: None,
            absent_is_on: false,
        }],
        params: &[],
        undo_deletes_key: None,
    },
    // The power plan's own settings (Microsoft Learn, power policy settings).
    plugged_in(
        TweakId::UsbSuspend,
        &[SystemParam::PluggedIn {
            name: "USB selective suspend",
            group: 0x2a737441_1930_4402_8d77_b2bebba308a3,
            setting: 0x48e6b7a6_50f5_4782_a5d4_53bb8f07e226,
            on: 0,
            off: 1,
        }],
    ),
    plugged_in(
        TweakId::PciePower,
        &[SystemParam::PluggedIn {
            name: "PCI Express link state power management",
            group: 0x501a4d13_42af_4429_9fd1_a8218c268e20,
            setting: 0xee12f906_d277_404b_b6da_e5fa1a576df5,
            on: 0,
            off: 1,
        }],
    ),
    plugged_in(
        TweakId::DiskSleep,
        &[SystemParam::PluggedIn {
            name: "Turn off hard disk after",
            group: 0x0012ee47_9041_4b5d_9b77_535fba8b1442,
            setting: 0x6738e2c4_e8a5_4a42_b16a_e040e769756e,
            on: 0,
            // Windows' own choice: 20 minutes.
            off: 1200,
        }],
    ),
    plugged_in(
        TweakId::WifiPower,
        &[SystemParam::PluggedIn {
            name: "Wireless adapter power saving mode",
            group: 0x19cbb8fa_5279_450e_9fac_8a3d5fedd0c1,
            setting: 0x12bbebe6_58d6_4636_95bb_3217ef867c1a,
            on: 0,
            // Low power saving, the closest to Windows' own choice.
            off: 1,
        }],
    ),
    // Added in 0.5, each from a public source: Microsoft Learn (Policy CSP,
    // MMCSS, TDR, KB4073119, KB929852), the switches of Settings, or, where
    // the texts say so, what users found out.
    registry(
        TweakId::FullscreenOptimizations,
        Risk::Medium,
        Effect::NextGame,
        &[
            dword(GAME_STORE, "GameDVR_FSEBehaviorMode", 2, Some(0)),
            dword(GAME_STORE, "GameDVR_HonorUserFSEBehaviorMode", 1, Some(0)),
            dword(
                GAME_STORE,
                "GameDVR_DXGIHonorFSEWindowsCompatible",
                1,
                Some(0),
            ),
        ],
    ),
    registry(
        TweakId::GamePriority,
        Risk::Medium,
        Effect::NextRestart,
        &[
            machine(GAMES_TASK, "Priority", 6, Some(2)),
            machine_text(GAMES_TASK, "Scheduling Category", "High", Some("Medium")),
            machine_text(GAMES_TASK, "SFIO Priority", "High", Some("Normal")),
        ],
    ),
    registry(
        TweakId::SystemResponsiveness,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(MULTIMEDIA, "SystemResponsiveness", 10, Some(20))],
    ),
    registry(
        TweakId::GpuTimeout,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
            "TdrDelay",
            10,
            None,
        )],
    ),
    registry(
        TweakId::MemoryIntegrity,
        Risk::High,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity",
            "Enabled",
            0,
            None,
        )],
    ),
    registry(
        TweakId::VirtualizationSecurity,
        Risk::High,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Control\DeviceGuard",
            "EnableVirtualizationBasedSecurity",
            0,
            None,
        )],
    ),
    registry(
        TweakId::CpuMitigations,
        Risk::High,
        Effect::NextRestart,
        &[
            machine(MEMORY, "FeatureSettingsOverride", 3, None),
            machine(MEMORY, "FeatureSettingsOverrideMask", 3, None),
        ],
    ),
    registry(
        TweakId::AutoPlay,
        Risk::Low,
        Effect::Now,
        &[dword(
            cv!(r"\Explorer\AutoplayHandlers"),
            "DisableAutoplay",
            1,
            Some(0),
        )],
    ),
    registry(
        TweakId::BluetoothVolume,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Control\Bluetooth\Audio\AVRCP\CT",
            "DisableAbsoluteVolume",
            1,
            Some(0),
        )],
    ),
    registry(
        TweakId::PrintScreenKey,
        Risk::Low,
        Effect::NextSignIn,
        &[dword(
            r"Control Panel\Keyboard",
            "PrintScreenKeyForSnippingEnabled",
            0,
            Some(1),
        )],
    ),
    registry(
        TweakId::LanguageHotkeys,
        Risk::Low,
        Effect::NextSignIn,
        &[
            no_default(LANGUAGE_KEYS, "Language Hotkey", "3"),
            no_default(LANGUAGE_KEYS, "Layout Hotkey", "3"),
            no_default(LANGUAGE_KEYS, "Hotkey", "3"),
        ],
    ),
    registry(
        TweakId::StandbyNetwork,
        Risk::Medium,
        Effect::NextRestart,
        &[
            machine(STANDBY_NETWORK, "ACSettingIndex", 0, None),
            machine(STANDBY_NETWORK, "DCSettingIndex", 0, None),
        ],
    ),
    registry(
        TweakId::MaintenanceWake,
        Risk::Medium,
        Effect::Now,
        &[machine(
            r"SOFTWARE\Policies\Microsoft\Windows\Task Scheduler\Maintenance",
            "WakeUp",
            0,
            None,
        )],
    ),
    registry(
        TweakId::TimerRequests,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel",
            "GlobalTimerResolutionRequests",
            1,
            None,
        )],
    ),
    registry(
        TweakId::NetbiosNames,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(DNS_CLIENT, "EnableNetbios", 2, None)],
    ),
    registry(
        TweakId::IpOrder,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters",
            "DisabledComponents",
            0x20,
            None,
        )],
    ),
    registry(
        TweakId::OpenHotspots,
        Risk::Medium,
        Effect::Now,
        &[machine(
            r"SOFTWARE\Microsoft\WcmSvc\wifinetworkmanager\config",
            "AutoConnectAllowedOEM",
            0,
            Some(1),
        )],
    ),
    registry(
        TweakId::FolderTypes,
        Risk::Low,
        Effect::ExplorerRestart,
        &[no_default(
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell",
            "FolderType",
            "NotSpecified",
        )],
    ),
    CatalogTweak {
        undo_deletes_key: Some(GALLERY),
        ..registry(
            TweakId::ExplorerGallery,
            Risk::Low,
            Effect::ExplorerRestart,
            &[dword(GALLERY, "System.IsPinnedToNameSpaceTree", 0, None)],
        )
    },
    registry(
        TweakId::AltTabTabs,
        Risk::Low,
        Effect::Now,
        &[dword(
            EXPLORER_ADVANCED,
            "MultiTaskingAltTabFilter",
            3,
            None,
        )],
    ),
    registry(
        TweakId::WideScrollbars,
        Risk::Low,
        Effect::NextSignIn,
        &[dword(
            r"Control Panel\Accessibility",
            "DynamicScrollbars",
            0,
            Some(1),
        )],
    ),
    registry(
        TweakId::WallpaperQuality,
        Risk::Safe,
        Effect::NextSignIn,
        &[dword(
            r"Control Panel\Desktop",
            "JPEGImportQuality",
            100,
            None,
        )],
    ),
    registry(
        TweakId::Widgets,
        Risk::Medium,
        Effect::NextSignIn,
        // Windows' parts read one or the other. See `CatalogTweak::is_on`.
        &[
            machine(WIDGETS, "AllowNewsAndInterests", 0, None),
            machine(WIDGETS, "DisableWidgetsBoard", 1, None),
            machine(WIDGETS, "DisableWidgetsOnLockScreen", 1, None),
        ],
    ),
    registry(
        TweakId::WebSearch,
        Risk::Medium,
        Effect::NextSignIn,
        &[dword(
            r"Software\Policies\Microsoft\Windows\Explorer",
            "DisableSearchBoxSuggestions",
            1,
            None,
        )],
    ),
    registry(
        TweakId::StopHungApps,
        Risk::High,
        Effect::NextSignIn,
        &[text(r"Control Panel\Desktop", "AutoEndTasks", "1", "0")],
    ),
    registry(
        TweakId::ServiceStop,
        Risk::Medium,
        Effect::NextRestart,
        &[machine_text(
            r"SYSTEM\CurrentControlSet\Control",
            "WaitToKillServiceTimeout",
            "2000",
            Some("5000"),
        )],
    ),
    registry(
        TweakId::ShortNames,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Control\FileSystem",
            "NtfsDisable8dot3NameCreation",
            1,
            Some(2),
        )],
    ),
    registry(
        TweakId::BlueScreenDetails,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(CRASH, "DisplayParameters", 1, Some(0))],
    ),
    registry(
        TweakId::BlueScreenStays,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(CRASH, "AutoReboot", 0, Some(1))],
    ),
    registry(
        TweakId::SmallDumps,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(CRASH, "CrashDumpEnabled", 3, Some(7))],
    ),
    registry(
        TweakId::VerboseStatus,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
            "VerboseStatus",
            1,
            None,
        )],
    ),
    registry(
        TweakId::SignInBlur,
        Risk::Medium,
        Effect::Now,
        &[machine(
            SYSTEM_POLICY,
            "DisableAcrylicBackgroundOnLogon",
            1,
            None,
        )],
    ),
    registry(
        TweakId::DriverUpdates,
        Risk::Medium,
        Effect::Now,
        &[machine(
            UPDATE_POLICY,
            "ExcludeWUDriversInQualityUpdate",
            1,
            None,
        )],
    ),
    registry(
        TweakId::StoreUpdates,
        Risk::Medium,
        Effect::Now,
        &[machine(
            r"SOFTWARE\Policies\Microsoft\WindowsStore",
            "AutoDownload",
            2,
            None,
        )],
    ),
    registry(
        TweakId::BackgroundApps,
        Risk::Medium,
        Effect::NextSignIn,
        &[machine(
            r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy",
            "LetAppsRunInBackground",
            2,
            None,
        )],
    ),
    registry(
        TweakId::EdgeBackground,
        Risk::Medium,
        Effect::Now,
        &[
            machine(EDGE_POLICY, "StartupBoostEnabled", 0, None),
            machine(EDGE_POLICY, "BackgroundModeEnabled", 0, None),
        ],
    ),
    registry(
        TweakId::ServiceGroups,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Control",
            "SvcHostSplitThresholdInKB",
            67_108_864,
            Some(3_670_016),
        )],
    ),
    registry(
        TweakId::SuggestedApps,
        Risk::Safe,
        Effect::Now,
        &[
            dword(CONTENT_DELIVERY, "SilentInstalledAppsEnabled", 0, None),
            dword(CONTENT_DELIVERY, "PreInstalledAppsEnabled", 0, None),
            dword(CONTENT_DELIVERY, "OemPreInstalledAppsEnabled", 0, None),
        ],
    ),
    registry(
        TweakId::SetupReminders,
        Risk::Safe,
        Effect::Now,
        &[
            dword(
                cv!(r"\UserProfileEngagement"),
                "ScoobeSystemSettingEnabled",
                0,
                None,
            ),
            dword(CONTENT_DELIVERY, "SubscribedContent-310093Enabled", 0, None),
        ],
    ),
    registry(
        TweakId::AccountNotices,
        Risk::Safe,
        Effect::Now,
        &[
            dword(
                cv!(r"\SystemSettings\AccountNotifications"),
                "EnableAccountNotifications",
                0,
                None,
            ),
            dword(EXPLORER_ADVANCED, "Start_AccountNotifications", 0, None),
        ],
    ),
    registry(
        TweakId::NativeSsd,
        Risk::High,
        Effect::NextRestart,
        &[
            machine(FEATURES, "735209102", 1, None),
            machine(FEATURES, "1853569164", 1, None),
            machine(FEATURES, "156965516", 1, None),
        ],
    ),
    registry(
        TweakId::AdvertisingId,
        Risk::Safe,
        Effect::Now,
        &[dword(cv!(r"\AdvertisingInfo"), "Enabled", 0, Some(1))],
    ),
    registry(
        TweakId::TailoredExperiences,
        Risk::Safe,
        Effect::Now,
        &[dword(
            cv!(r"\Privacy"),
            "TailoredExperiencesWithDiagnosticDataEnabled",
            0,
            Some(1),
        )],
    ),
    registry(
        TweakId::WebLanguages,
        Risk::Safe,
        Effect::Now,
        &[dword(
            r"Control Panel\International\User Profile",
            "HttpAcceptLanguageOptOut",
            1,
            None,
        )],
    ),
    registry(
        TweakId::FeedbackRequests,
        Risk::Safe,
        Effect::Now,
        &[
            dword(FEEDBACK, "NumberOfSIUFInPeriod", 0, None),
            dword(FEEDBACK, "PeriodInNanoSeconds", 0, None),
        ],
    ),
    registry(
        TweakId::OnlineSpeech,
        Risk::Low,
        Effect::Now,
        &[dword(
            r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy",
            "HasAccepted",
            0,
            None,
        )],
    ),
    registry(
        TweakId::TypingData,
        Risk::Low,
        Effect::NextSignIn,
        &[
            dword(
                r"Software\Microsoft\Personalization\Settings",
                "AcceptedPrivacyPolicy",
                0,
                Some(1),
            ),
            dword(
                r"Software\Microsoft\InputPersonalization",
                "RestrictImplicitInkCollection",
                1,
                Some(0),
            ),
            dword(
                r"Software\Microsoft\InputPersonalization",
                "RestrictImplicitTextCollection",
                1,
                Some(0),
            ),
            dword(
                r"Software\Microsoft\InputPersonalization\TrainedDataStore",
                "HarvestContacts",
                0,
                Some(1),
            ),
        ],
    ),
    registry(
        TweakId::CloudSearch,
        Risk::Safe,
        Effect::Now,
        &[
            dword(
                cv!(r"\SearchSettings"),
                "IsMSACloudSearchEnabled",
                0,
                Some(1),
            ),
            dword(
                cv!(r"\SearchSettings"),
                "IsAADCloudSearchEnabled",
                0,
                Some(1),
            ),
        ],
    ),
    registry(
        TweakId::SearchHistory,
        Risk::Low,
        Effect::Now,
        &[dword(
            cv!(r"\SearchSettings"),
            "IsDeviceSearchHistoryEnabled",
            0,
            Some(1),
        )],
    ),
    registry(
        TweakId::DeviceResume,
        Risk::Low,
        Effect::Now,
        &[dword(
            cv!(r"\CrossDeviceResume\Configuration"),
            "IsResumeAllowed",
            0,
            Some(1),
        )],
    ),
    registry(
        TweakId::RequiredDiagnostics,
        Risk::Medium,
        Effect::Now,
        &[machine(
            r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
            "AllowTelemetry",
            1,
            None,
        )],
    ),
    registry(
        TweakId::ErrorReports,
        Risk::Medium,
        Effect::Now,
        &[machine(
            r"SOFTWARE\Microsoft\Windows\Windows Error Reporting",
            "Disabled",
            1,
            Some(0),
        )],
    ),
    registry(
        TweakId::Recall,
        Risk::Medium,
        Effect::NextRestart,
        &[
            machine(AI_POLICY, "DisableAIDataAnalysis", 1, None),
            machine(AI_POLICY, "AllowRecallEnablement", 0, None),
        ],
    ),
    registry(
        TweakId::ClickToDo,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(AI_POLICY, "DisableClickToDo", 1, None)],
    ),
    registry(
        TweakId::CloudClipboard,
        Risk::Medium,
        Effect::Now,
        &[machine(SYSTEM_POLICY, "AllowCrossDeviceClipboard", 0, None)],
    ),
    registry(
        TweakId::OtherDevices,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(SYSTEM_POLICY, "EnableCdp", 0, None)],
    ),
    registry(
        TweakId::Location,
        Risk::Medium,
        Effect::Now,
        &[machine(
            r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors",
            "DisableLocation",
            1,
            None,
        )],
    ),
    registry(
        TweakId::GameBarButton,
        Risk::Safe,
        Effect::Now,
        &[dword(
            r"Software\Microsoft\GameBar",
            "UseNexusForGameBarEnabled",
            0,
            None,
        )],
    ),
    registry(
        TweakId::SystemBeep,
        Risk::Safe,
        Effect::NextSignIn,
        &[text(r"Control Panel\Sound", "Beep", "no", "yes")],
    ),
    registry(
        TweakId::ProxySearch,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Internet Settings\WinHttp",
            "DisableWpad",
            1,
            None,
        )],
    ),
    registry(
        TweakId::DnsEverywhere,
        Risk::Medium,
        Effect::Now,
        &[machine(DNS_CLIENT, "DisableSmartNameResolution", 1, None)],
    ),
    registry(
        TweakId::SnapLayouts,
        Risk::Low,
        Effect::ExplorerRestart,
        &[
            dword(EXPLORER_ADVANCED, "EnableSnapAssistFlyout", 0, None),
            dword(EXPLORER_ADVANCED, "EnableSnapBar", 0, None),
        ],
    ),
    registry(
        TweakId::ExplorerHome,
        Risk::Low,
        Effect::ExplorerRestart,
        &[dword(HOME, "System.IsPinnedToNameSpaceTree", 0, None)],
    ),
    registry(
        TweakId::CloudFiles,
        Risk::Low,
        Effect::ExplorerRestart,
        &[dword(
            cv!(r"\Explorer"),
            "ShowCloudFilesInQuickAccess",
            0,
            None,
        )],
    ),
    // Windows wants the quotes too.
    registry(
        TweakId::ShortcutNames,
        Risk::Safe,
        Effect::ExplorerRestart,
        &[no_default(
            cv!(r"\Explorer\NamingTemplates"),
            "ShortcutNameTemplate",
            "\"%s.lnk\"",
        )],
    ),
    registry(
        TweakId::SeparateFolders,
        Risk::Low,
        Effect::ExplorerRestart,
        &[dword(EXPLORER_ADVANCED, "SeparateProcess", 1, Some(0))],
    ),
    // 1: chosen by the user and off; 2: chosen by Windows and on.
    registry(
        TweakId::LastAccess,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SYSTEM\CurrentControlSet\Control\FileSystem",
            "NtfsDisableLastAccessUpdate",
            0x8000_0001,
            Some(0x8000_0002),
        )],
    ),
    registry(
        TweakId::RestartSignIn,
        Risk::Medium,
        Effect::Now,
        &[machine(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
            "DisableAutomaticRestartSignOn",
            1,
            None,
        )],
    ),
    registry(
        TweakId::SettingsSync,
        Risk::Medium,
        Effect::Now,
        &[
            machine(SYNC_POLICY, "DisableSettingSync", 2, None),
            machine(SYNC_POLICY, "DisableSettingSyncUserOverride", 1, None),
        ],
    ),
    registry(
        TweakId::AppInventory,
        Risk::Medium,
        Effect::NextRestart,
        &[machine(
            r"SOFTWARE\Policies\Microsoft\Windows\AppCompat",
            "DisableInventory",
            1,
            None,
        )],
    ),
    registry(
        TweakId::EdgeSuggestions,
        Risk::Medium,
        Effect::Now,
        &[
            machine(EDGE_POLICY, "HubsSidebarEnabled", 0, None),
            machine(EDGE_POLICY, "EdgeShoppingAssistantEnabled", 0, None),
            machine(EDGE_POLICY, "ShowRecommendationsEnabled", 0, None),
        ],
    ),
];

/// A tweak made only of registry values; above Low it is shown in Pro mode.
const fn registry(id: TweakId, risk: Risk, effect: Effect, ops: &'static [RegOp]) -> CatalogTweak {
    CatalogTweak {
        id,
        risk,
        effect,
        pro_only: matches!(risk, Risk::Medium | Risk::High),
        ops,
        params: &[],
        undo_deletes_key: None,
    }
}

/// A tweak that is one setting of the power plan: no administrator (Windows
/// lets every user change the plan), and only while plugged in.
const fn plugged_in(id: TweakId, params: &'static [SystemParam]) -> CatalogTweak {
    CatalogTweak {
        id,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        ops: &[],
        params,
        undo_deletes_key: None,
    }
}

/// The description of a tweak, for the engine in `afla_system::tweaks`.
pub fn catalog(id: TweakId) -> Option<&'static CatalogTweak> {
    CATALOG.iter().find(|tweak| tweak.id == id)
}

const POLICIES: &str = r"Software\Policies\";

impl RegOp {
    /// Only the administrator can write it: HKLM, or the user's policies
    /// (`HKCU\Software\Policies` is read-only for the user).
    pub fn needs_admin(&self) -> bool {
        self.root == Root::Machine || self.is_policy()
    }

    /// Whether a value read from the registry is the tweak's.
    pub fn is_on(&self, saved: &SavedValue) -> bool {
        match (self.on, saved) {
            (_, SavedValue::Dword { value: None } | SavedValue::Str { value: None }) => {
                self.absent_is_on
            }
            (RegKind::Dword(want), SavedValue::Dword { value }) => *value == Some(want),
            (RegKind::Str(want), SavedValue::Str { value: Some(value) }) => {
                value == want || (want == HIDDEN_ARROW && value == OLD_HIDDEN_ARROW)
            }
            _ => false,
        }
    }

    /// Below `Software\Policies`, in either hive.
    pub fn is_policy(&self) -> bool {
        self.path
            .get(..POLICIES.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(POLICIES))
    }
}

impl SystemParam {
    /// Whether a value read with SystemParametersInfo is the tweak's.
    pub fn is_on(&self, saved: &SavedValue) -> bool {
        match (self, saved) {
            (SystemParam::MenuShowDelay { on, .. }, SavedValue::Number { value }) => {
                *value <= i64::from(*on)
            }
            (SystemParam::MinAnimate { on, .. }, SavedValue::Number { value }) => {
                *value == i64::from(*on)
            }
            (SystemParam::Mouse { on, .. }, SavedValue::Mouse { values }) => values[2] == on[2],
            (SystemParam::PluggedIn { on, .. }, SavedValue::Power { value, .. }) => value == on,
            _ => false,
        }
    }

    /// As shown in Pro mode, like `SPI_SETMOUSE = 0, 0, 0`.
    pub fn technical(&self) -> String {
        match self {
            SystemParam::MenuShowDelay { on, .. } => format!("SPI_SETMENUSHOWDELAY = {on} ms"),
            SystemParam::MinAnimate { on, .. } => format!("SPI_SETANIMATION · iMinAnimate = {on}"),
            SystemParam::Mouse { on, .. } => {
                format!("SPI_SETMOUSE = {}, {}, {}", on[0], on[1], on[2])
            }
            SystemParam::PluggedIn { name, on, .. } => {
                format!("PowerWriteACValueIndex · {name} = {on}")
            }
        }
    }
}

/// The saved values of a catalog tweak, in their places.
#[derive(Debug, PartialEq)]
pub struct SavedParts<'a> {
    /// Whether the key that undo may delete was there (true without one).
    pub key_existed: bool,
    /// One per registry value, in the order of `ops`.
    pub values: &'a [SavedValue],
    /// One per system setting, in the order of `params`.
    pub params: &'a [SavedValue],
}

impl CatalogTweak {
    /// Splits saved values as the engine wrote them: first whether the key
    /// existed (when undo may delete one), then the registry values, then the
    /// system settings. `None` when they do not fit this tweak.
    pub fn saved_parts<'a>(&self, saved: &'a [SavedValue]) -> Option<SavedParts<'a>> {
        let (key_existed, rest) = match (self.undo_deletes_key, saved.split_first()) {
            (None, _) => (true, saved),
            (Some(_), Some((SavedValue::KeyExisted { existed }, rest))) => (*existed, rest),
            _ => return None,
        };
        if rest.len() != self.ops.len() + self.params.len() {
            return None;
        }
        let (values, params) = rest.split_at(self.ops.len());
        Some(SavedParts {
            key_existed,
            values,
            params,
        })
    }

    /// Whether the PC is as the tweak makes it, from which of its registry
    /// values are (in the order of `ops`). All of them must be, but for the
    /// widgets: the first value alone turns everything off (up to 0.5.0 the
    /// tweak wrote only that one), and so do the other two together.
    pub fn is_on(&self, ops: &[bool]) -> bool {
        match (self.id, ops) {
            (TweakId::Widgets, [all, parts @ ..]) => *all || parts.iter().all(|on| *on),
            _ => ops.iter().all(|on| *on),
        }
    }

    /// Its registry values are the whole change: they can be copied elsewhere.
    /// Not hibernation's file, the icon the hidden arrow needs, nor what Safe
    /// Mode needs with the new SSD driver.
    pub fn only_registry(&self) -> bool {
        self.params.is_empty()
            && !matches!(
                self.id,
                TweakId::Hibernation | TweakId::ShortcutArrow | TweakId::NativeSsd
            )
    }

    /// Written by the resident with the administrator (Pro mode only).
    pub fn needs_admin(&self) -> bool {
        self.ops.iter().any(RegOp::needs_admin)
    }

    /// Keys, values and types for Pro mode, like
    /// `HKCU\…\Explorer\Advanced · Hidden = 1 (DWORD)`.
    pub fn technical(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.id == TweakId::Hibernation {
            parts.push("powercfg /hibernate off".into());
        }
        let mut last_path = "";
        for op in self.ops {
            if op.path != last_path {
                last_path = op.path;
                let hive = match op.root {
                    Root::User => "HKCU",
                    Root::Machine => "HKLM",
                };
                parts.push(match op.path.strip_prefix(CURRENT_VERSION) {
                    Some(rest) => format!(r"{hive}\…{rest}"),
                    None => format!(r"{hive}\{}", op.path),
                });
            }
            let name = if op.name.is_empty() {
                "(default)"
            } else {
                op.name
            };
            parts.push(match op.on {
                RegKind::Dword(value) => format!("{name} = {value} (DWORD)"),
                RegKind::Str(value) => format!("{name} = \"{value}\" (REG_SZ)"),
            });
        }
        let power = |param: &SystemParam| matches!(param, SystemParam::PluggedIn { .. });
        if self.params.iter().any(|param| !power(param)) {
            parts.push("SystemParametersInfo".to_string());
        }
        parts.extend(self.params.iter().map(SystemParam::technical));
        if let Some(key) = self.undo_deletes_key {
            parts.push(format!(r"undo: delete HKCU\{key} if it was not there"));
        }
        parts.join(" · ")
    }
}

impl Root {
    /// Short name, as in Regedit's address bar.
    pub fn hive(self) -> &'static str {
        match self {
            Root::User => "HKCU",
            Root::Machine => "HKLM",
        }
    }

    /// Full name, as in a .reg file.
    pub fn full(self) -> &'static str {
        match self {
            Root::User => "HKEY_CURRENT_USER",
            Root::Machine => "HKEY_LOCAL_MACHINE",
        }
    }
}

impl RegKind {
    /// The value as Regedit shows it, with its type.
    pub fn shown(&self) -> String {
        match self {
            RegKind::Dword(value) => format!("{value} (DWORD)"),
            RegKind::Str(value) => format!("\"{value}\" (REG_SZ)"),
        }
    }
}

/// A .reg file that writes what these tweaks set, for Regedit.
pub fn reg_file(tweaks: &[&CatalogTweak]) -> String {
    let mut text = String::from("Windows Registry Editor Version 5.00\r\n");
    for op in tweaks.iter().flat_map(|tweak| tweak.ops) {
        let name = if op.name.is_empty() {
            "@".to_string()
        } else {
            format!("\"{}\"", reg_escape(op.name))
        };
        let value = match op.on {
            RegKind::Dword(value) => format!("dword:{value:08x}"),
            RegKind::Str(value) => format!("\"{}\"", reg_escape(value)),
        };
        text.push_str(&format!(
            "\r\n[{}\\{}]\r\n{name}={value}\r\n",
            op.root.full(),
            op.path
        ));
    }
    text
}

fn reg_escape(text: &str) -> String {
    text.replace('\\', r"\\").replace('"', r#"\""#)
}

/// PowerShell lines that write what a tweak sets.
pub fn powershell(tweak: &CatalogTweak) -> String {
    let quote = |text: &str| format!("'{}'", text.replace('\'', "''"));
    let mut lines = Vec::new();
    let mut keys = Vec::new();
    for op in tweak.ops {
        let path = quote(&format!(r"{}:\{}", op.root.hive(), op.path));
        // On a key that exists, New-Item -Force replaces it with an empty one:
        // it runs only when the key is missing, once per key. -Force also
        // creates the missing parent keys.
        if !keys.contains(&path) {
            lines.push(format!(
                "if (-not (Test-Path -LiteralPath {path})) {{ New-Item -Path {path} -Force | Out-Null }}"
            ));
            keys.push(path.clone());
        }
        let name = if op.name.is_empty() {
            "(default)"
        } else {
            op.name
        };
        let (value, kind) = match op.on {
            RegKind::Dword(value) => (value.to_string(), "DWord"),
            RegKind::Str(value) => (quote(value), "String"),
        };
        lines.push(format!(
            "Set-ItemProperty -Path {path} -Name {} -Value {value} -Type {kind}",
            quote(name)
        ));
    }
    lines.join("\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Now,
    NextGame,
    NextSignIn,
    /// After Windows restarts.
    NextRestart,
    /// After File Explorer restarts: the app restarts it by itself.
    ExplorerRestart,
}

impl Effect {
    /// Applied at `applied_unix`, it still waits for a restart or a new
    /// sign-in: Windows last started at `boot_unix`, the user signed in at
    /// `signin_unix`. Unknown times never count as waiting.
    pub fn waits(
        self,
        applied_unix: u64,
        boot_unix: Option<u64>,
        signin_unix: Option<u64>,
    ) -> bool {
        match self {
            Effect::NextRestart => boot_unix.is_some_and(|boot| applied_unix >= boot),
            Effect::NextSignIn => signin_unix
                .or(boot_unix)
                .is_some_and(|signin| applied_unix >= signin),
            Effect::Now | Effect::NextGame | Effect::ExplorerRestart => false,
        }
    }
}

/// The risk level of a tweak, shown by the color in the corner of its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Only the user's own settings, undone with one click, nothing stops working.
    Safe,
    /// Like Safe, but something works differently afterwards.
    Low,
    /// Turns off a Windows feature or changes settings of the whole PC.
    Medium,
    /// Touches security or needs a restart: make a backup first.
    High,
}

impl Risk {
    pub const ALL: [Risk; 4] = [Risk::Safe, Risk::Low, Risk::Medium, Risk::High];

    /// Position in [`Risk::ALL`], for per-level lists of names and colors.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A setting as it was before a tweak changed it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SavedValue {
    /// A registry number; `None` means the value did not exist.
    Dword { value: Option<u32> },
    /// A number read with SystemParametersInfo.
    Number { value: i64 },
    /// The three mouse acceleration values.
    Mouse { values: [i32; 3] },
    /// A setting of a power plan, and which plan it was read from: undo
    /// writes there even if another plan is in use by then.
    Power { plan: String, value: u32 },
    /// A registry text; `None` means the value did not exist.
    Str { value: Option<String> },
    /// Whether a registry key existed before the tweak created it.
    KeyExisted { existed: bool },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: TweakId,
    pub saved: Vec<SavedValue>,
    pub applied_unix: u64,
}

/// Original values of the tweaks applied by AFLA TWEAKS.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TweakJournal {
    pub entries: Vec<JournalEntry>,
    /// Optimizations the user switched off by hand: "apply in one go" skips
    /// them unless asked. Missing in older files.
    #[serde(default)]
    pub turned_off: Vec<TweakId>,
    /// Switched on by this app, then found off: another program or Windows
    /// changed them. They no longer count as this app's, even if something
    /// turns them on again, until this app switches them itself. Missing in
    /// older files.
    #[serde(default)]
    pub changed_elsewhere: Vec<TweakId>,
}

impl TweakJournal {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn contains(&self, id: TweakId) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    /// Remembers the values before a tweak. If the tweak was already recorded,
    /// the first (true original) values are kept.
    pub fn record(&mut self, id: TweakId, saved: Vec<SavedValue>, applied_unix: u64) {
        if !self.contains(id) {
            self.entries.push(JournalEntry {
                id,
                saved,
                applied_unix,
            });
        }
    }

    /// The user switched a tweak by hand: off is remembered, on forgets it.
    pub fn switched_by_hand(&mut self, id: TweakId, on: bool) {
        self.turned_off.retain(|turned| *turned != id);
        if !on {
            self.turned_off.push(id);
        }
    }

    /// Switched off by the user's own hand.
    pub fn turned_off_by_hand(&self, id: TweakId) -> bool {
        self.turned_off.contains(&id)
    }

    /// Found off after this app switched it on: changed by someone else.
    /// Returns whether it was new.
    pub fn changed_elsewhere(&mut self, id: TweakId) -> bool {
        let new = !self.changed_elsewhere.contains(&id);
        if new {
            self.changed_elsewhere.push(id);
        }
        new
    }

    /// This app switched the tweak itself: whatever happened before is past.
    pub fn switched_by_app(&mut self, id: TweakId) -> bool {
        let before = self.changed_elsewhere.len();
        self.changed_elsewhere.retain(|changed| *changed != id);
        before != self.changed_elsewhere.len()
    }

    /// On because this app turned it on, and not changed by anyone since.
    pub fn on_by_app(&self, id: TweakId) -> bool {
        self.contains(id) && !self.changed_elsewhere.contains(&id)
    }

    /// Removes and returns the original values of a tweak.
    pub fn take(&mut self, id: TweakId) -> Option<JournalEntry> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        Some(self.entries.remove(index))
    }
}

/// Which optimizations the Optimization page lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TweakFilter {
    #[default]
    All,
    /// On (Base mode).
    On,
    /// On because AFLA TWEAKS turned them on (Pro mode).
    ByAfla,
    /// On in Windows already (Pro mode).
    AlreadyOn,
    /// Off, and not undone by Windows.
    Off,
    /// Turned on by AFLA TWEAKS, then put back by Windows (Pro mode).
    Reverted,
}

impl TweakFilter {
    /// The filters each mode offers, in order.
    pub fn of_mode(mode: crate::settings::UiMode) -> &'static [TweakFilter] {
        match mode {
            crate::settings::UiMode::Base => &[TweakFilter::All, TweakFilter::On, TweakFilter::Off],
            crate::settings::UiMode::Pro => &[
                TweakFilter::All,
                TweakFilter::ByAfla,
                TweakFilter::AlreadyOn,
                TweakFilter::Off,
                TweakFilter::Reverted,
            ],
        }
    }

    /// Whether a tweak in this state is listed. `by_afla`: its original is in
    /// the journal. An unreadable state shows only under All.
    pub fn shows(self, state: &Result<bool, String>, by_afla: bool) -> bool {
        let Ok(on) = *state else {
            return self == TweakFilter::All;
        };
        match self {
            TweakFilter::All => true,
            TweakFilter::On => on,
            TweakFilter::ByAfla => on && by_afla,
            TweakFilter::AlreadyOn => on && !by_afla,
            TweakFilter::Off => !on && !by_afla,
            TweakFilter::Reverted => !on && by_afla,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reg_and_powershell_write_what_the_tweak_sets() {
        let hidden = catalog(TweakId::HiddenFiles).unwrap();
        let reg = reg_file(&[hidden]);
        assert!(reg.starts_with("Windows Registry Editor Version 5.00\r\n"));
        assert!(reg.contains(concat!(
            r"[HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced]",
            "\r\n\"Hidden\"=dword:00000001"
        )));
        let ps = powershell(hidden);
        assert!(ps.contains(concat!(
            r"if (-not (Test-Path -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'))",
            r" { New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -Force | Out-Null }"
        )));
        assert!(ps.contains("-Name 'Hidden' -Value 1 -Type DWord"));
        // The classic menu writes the key's default value, an empty text.
        let menu = catalog(TweakId::ClassicContextMenu).unwrap();
        assert!(reg_file(&[menu]).contains("\r\n@=\"\"\r\n"));
        assert!(powershell(menu).contains("-Name '(default)' -Value '' -Type String"));
    }

    #[test]
    fn powershell_creates_a_key_only_when_it_is_missing_and_once() {
        // New-Item -Force empties a key that exists: never without Test-Path.
        for tweak in &CATALOG {
            let ps = powershell(tweak);
            let mut keys = Vec::new();
            for line in ps.lines() {
                if line.contains("New-Item") || line.contains("-Force") {
                    let tested = line
                        .strip_prefix("if (-not (Test-Path -LiteralPath ")
                        .and_then(|rest| rest.split_once(")) { New-Item -Path "))
                        .and_then(|(tested, rest)| {
                            (rest == format!("{tested} -Force | Out-Null }}")).then_some(tested)
                        });
                    let tested = tested.unwrap_or_else(|| panic!("{:?}: {line}", tweak.id));
                    assert!(!keys.contains(&tested), "{:?}: {line}", tweak.id);
                    keys.push(tested);
                } else {
                    // Every value goes under a key checked on an earlier line.
                    let (path, _) = line
                        .strip_prefix("Set-ItemProperty -Path ")
                        .and_then(|rest| rest.split_once(" -Name "))
                        .unwrap_or_else(|| panic!("{:?}: {line}", tweak.id));
                    assert!(keys.contains(&path), "{:?}: {line}", tweak.id);
                }
            }
        }
        // Three values under one key: one check, three values.
        let hours = powershell(catalog(TweakId::ActiveHours).unwrap());
        assert_eq!(hours.matches("New-Item").count(), 1);
        assert_eq!(hours.matches("Set-ItemProperty").count(), 3);
        // Eight values under two keys.
        let ads = powershell(catalog(TweakId::AdsSuggestions).unwrap());
        assert_eq!(ads.matches("New-Item").count(), 2);
        assert_eq!(ads.matches("Set-ItemProperty").count(), 8);
    }

    #[test]
    fn each_filter_lists_its_own_tweaks() {
        let (on, off, unknown): (
            Result<bool, String>,
            Result<bool, String>,
            Result<bool, String>,
        ) = (Ok(true), Ok(false), Err("x".into()));
        assert!(TweakFilter::ByAfla.shows(&on, true));
        assert!(!TweakFilter::ByAfla.shows(&on, false));
        assert!(TweakFilter::AlreadyOn.shows(&on, false));
        assert!(TweakFilter::Reverted.shows(&off, true));
        assert!(!TweakFilter::Off.shows(&off, true));
        assert!(TweakFilter::Off.shows(&off, false));
        assert!(TweakFilter::On.shows(&on, true) && TweakFilter::On.shows(&on, false));
        assert!(TweakFilter::All.shows(&unknown, false));
        assert!(!TweakFilter::Off.shows(&unknown, false));
        // Every tweak falls in exactly one Pro filter besides All.
        for state in [&on, &off] {
            for by_afla in [true, false] {
                let hits = TweakFilter::of_mode(crate::settings::UiMode::Pro)[1..]
                    .iter()
                    .filter(|filter| filter.shows(state, by_afla))
                    .count();
                assert_eq!(hits, 1);
            }
        }
    }

    #[test]
    fn tweaks_switched_off_by_hand_are_remembered() {
        let mut journal = TweakJournal::from_json(r#"{ "entries": [] }"#);
        assert!(journal.turned_off.is_empty());
        journal.switched_by_hand(TweakId::GameDvr, false);
        assert!(journal.turned_off_by_hand(TweakId::GameDvr));
        let again = TweakJournal::from_json(&journal.to_json());
        assert!(again.turned_off_by_hand(TweakId::GameDvr));
        journal.switched_by_hand(TweakId::GameDvr, true);
        assert!(!journal.turned_off_by_hand(TweakId::GameDvr));
    }

    /// Another program can turn the widgets off with a part of these values: the
    /// switch says so, and turning it off takes them all away.
    #[test]
    fn widgets_are_off_whoever_turned_them_off() {
        let widgets = catalog(TweakId::Widgets).unwrap();
        assert_eq!(widgets.ops.len(), 3);
        for (ops, on) in [
            ([true, true, true], true),
            ([true, false, false], true),
            ([false, true, true], true),
            // The lock screen alone, or the board alone.
            ([false, false, true], false),
            ([false, true, false], false),
            ([false, false, false], false),
        ] {
            assert_eq!(widgets.is_on(&ops), on, "{ops:?}");
        }
        let keys = catalog(TweakId::LanguageHotkeys).unwrap();
        assert!(keys.is_on(&[true, true, true]));
        assert!(!keys.is_on(&[true, false, true]));
    }

    #[test]
    fn a_tweak_waits_only_until_the_next_restart_or_sign_in() {
        let (boot, signin) = (Some(1_000), Some(1_100));
        assert!(Effect::NextRestart.waits(1_050, boot, signin));
        assert!(!Effect::NextRestart.waits(900, boot, signin));
        assert!(Effect::NextSignIn.waits(1_200, boot, signin));
        assert!(!Effect::NextSignIn.waits(1_050, boot, signin));
        // Without the sign-in time, the start of Windows stands in for it.
        assert!(!Effect::NextSignIn.waits(900, boot, None));
        // Unknown times, and effects nobody waits for, never count.
        assert!(!Effect::NextRestart.waits(1_050, None, None));
        for effect in [Effect::Now, Effect::NextGame, Effect::ExplorerRestart] {
            assert!(!effect.waits(5_000, boot, signin));
        }
    }

    use super::*;

    fn dword(value: Option<u32>) -> Vec<SavedValue> {
        vec![SavedValue::Dword { value }]
    }

    #[test]
    fn keeps_the_first_original() {
        let mut journal = TweakJournal::default();
        journal.record(TweakId::GameDvr, dword(Some(1)), 10);
        journal.record(TweakId::GameDvr, dword(Some(0)), 20);
        let entry = journal.take(TweakId::GameDvr).unwrap();
        assert_eq!(entry.saved, dword(Some(1)));
        assert!(!journal.contains(TweakId::GameDvr));
    }

    #[test]
    fn round_trips_through_json() {
        let mut journal = TweakJournal::default();
        journal.record(TweakId::StartupDelay, dword(None), 1);
        journal.record(
            TweakId::PointerPrecision,
            vec![SavedValue::Mouse { values: [6, 10, 1] }],
            2,
        );
        assert_eq!(TweakJournal::from_json(&journal.to_json()), journal);
    }

    #[test]
    fn every_tweak_is_safe_or_low_risk_except_the_pro_ones() {
        // All of them touch only the current user's settings and undo with one click.
        for id in TweakId::ALL {
            assert_eq!(id.risk() > Risk::Low, id.pro_only(), "{id:?}");
        }
        for (index, risk) in Risk::ALL.into_iter().enumerate() {
            assert_eq!(risk.index(), index);
        }
    }

    #[test]
    fn every_catalog_tweak_has_operations_and_is_listed_once() {
        for tweak in &CATALOG {
            assert!(
                !tweak.ops.is_empty() || !tweak.params.is_empty(),
                "{:?}",
                tweak.id
            );
            assert_eq!(TweakId::ALL.iter().filter(|id| **id == tweak.id).count(), 1);
            assert!(catalog(tweak.id).is_some());
            for op in tweak.ops {
                // The off value must differ from the on value, or undo would do nothing.
                assert_ne!(op.off, Some(op.on), "{} {}", op.path, op.name);
                assert!(!op.path.starts_with('\\'), "{}", op.path);
            }
            // A tweak that deletes a key on undo only writes below it.
            if let Some(key) = tweak.undo_deletes_key {
                assert!(tweak.ops.iter().all(|op| op.path.starts_with(key)));
            }
            assert!(!tweak.technical().is_empty());
        }
        // Every tweak goes through the catalog engine.
        assert!(TweakId::ALL.iter().all(|id| catalog(*id).is_some()));
        assert_eq!(TweakId::ALL.len(), CATALOG.len());
    }

    #[test]
    fn saved_values_from_before_the_catalog_still_fit() {
        // How 0.1 saved the six tweaks that had code of their own: a journal
        // kept since then must still undo.
        let number = |value| vec![SavedValue::Number { value }];
        let kept = [
            (TweakId::GameMode, dword(Some(0))),
            (
                TweakId::GameDvr,
                vec![
                    SavedValue::Dword { value: Some(1) },
                    SavedValue::Dword { value: None },
                ],
            ),
            (TweakId::MenuDelay, number(400)),
            (TweakId::WindowAnimations, number(1)),
            (TweakId::StartupDelay, dword(None)),
            (
                TweakId::PointerPrecision,
                vec![SavedValue::Mouse { values: [6, 10, 1] }],
            ),
        ];
        for (id, saved) in kept {
            let tweak = catalog(id).unwrap();
            let parts = tweak.saved_parts(&saved).unwrap();
            assert!(parts.key_existed);
            assert_eq!(parts.values.len(), tweak.ops.len(), "{id:?}");
            assert_eq!(parts.params.len(), tweak.params.len(), "{id:?}");
            for (op, value) in tweak.ops.iter().zip(parts.values) {
                assert_eq!(
                    matches!(op.on, RegKind::Dword(_)),
                    matches!(value, SavedValue::Dword { .. }),
                    "{id:?}"
                );
            }
            assert!(tweak.saved_parts(&[]).is_none(), "{id:?}");
        }
        // The GameDvr values in the order 0.1 saved them.
        let dvr = catalog(TweakId::GameDvr).unwrap();
        assert_eq!(dvr.ops[0].name, "GameDVR_Enabled");
        assert_eq!(dvr.ops[1].name, "AppCaptureEnabled");
        // A key that undo may delete comes first.
        let menu = catalog(TweakId::ClassicContextMenu).unwrap();
        let saved = [
            SavedValue::KeyExisted { existed: false },
            SavedValue::Str { value: None },
        ];
        assert!(!menu.saved_parts(&saved).unwrap().key_existed);
        assert!(menu.saved_parts(&saved[1..]).is_none());
    }

    #[test]
    fn on_means_what_it_meant_with_the_own_code() {
        let game = &catalog(TweakId::GameMode).unwrap().ops[0];
        // Windows 11 turns Game Mode on unless the value says 0.
        assert!(game.is_on(&SavedValue::Dword { value: None }));
        assert!(game.is_on(&SavedValue::Dword { value: Some(1) }));
        assert!(!game.is_on(&SavedValue::Dword { value: Some(0) }));
        let startup = &catalog(TweakId::StartupDelay).unwrap().ops[0];
        assert!(!startup.is_on(&SavedValue::Dword { value: None }));
        assert!(startup.is_on(&SavedValue::Dword { value: Some(0) }));
        // Hidden by 0.4.1 or earlier, the arrow can still be undone.
        let arrow = &catalog(TweakId::ShortcutArrow).unwrap().ops[0];
        let drawn = |icon: &str| SavedValue::Str {
            value: Some(icon.into()),
        };
        assert!(arrow.is_on(&drawn(HIDDEN_ARROW)));
        assert!(arrow.is_on(&drawn(OLD_HIDDEN_ARROW)));
        assert!(!arrow.is_on(&drawn(r"C:\other.ico,0")));
        assert!(!arrow.is_on(&SavedValue::Str { value: None }));
        let param = |id| catalog(id).unwrap().params[0];
        let menu = param(TweakId::MenuDelay);
        assert!(menu.is_on(&SavedValue::Number { value: 100 }));
        assert!(menu.is_on(&SavedValue::Number { value: 20 }));
        assert!(!menu.is_on(&SavedValue::Number { value: 400 }));
        let animations = param(TweakId::WindowAnimations);
        assert!(animations.is_on(&SavedValue::Number { value: 0 }));
        assert!(!animations.is_on(&SavedValue::Number { value: 1 }));
        // Only the acceleration counts, not the thresholds.
        let mouse = param(TweakId::PointerPrecision);
        assert!(mouse.is_on(&SavedValue::Mouse { values: [6, 10, 0] }));
        assert!(!mouse.is_on(&SavedValue::Mouse { values: [0, 0, 1] }));
        assert!(!mouse.is_on(&SavedValue::Number { value: 0 }));
        assert_eq!(
            catalog(TweakId::PointerPrecision).unwrap().technical(),
            "SystemParametersInfo · SPI_SETMOUSE = 0, 0, 0"
        );
    }

    #[test]
    fn administrator_tweaks_are_pro_only_and_at_least_medium() {
        let admin: Vec<_> = CATALOG.iter().filter(|t| t.needs_admin()).collect();
        assert_eq!(admin.len(), 61);
        for tweak in admin {
            assert!(tweak.pro_only, "{:?}", tweak.id);
            assert!(tweak.risk >= Risk::Medium, "{:?}", tweak.id);
            // Policies switch off by deleting the value, so undo can drop the key.
            for op in tweak.ops.iter().filter(|op| op.is_policy()) {
                assert_eq!(op.off, None, "{} {}", op.path, op.name);
            }
        }
    }

    #[test]
    fn keys_are_unique_snake_case_and_match_serde() {
        let mut seen = std::collections::HashSet::new();
        for id in TweakId::ALL {
            assert!(seen.insert(id.key()), "{id:?}");
            assert!(id.key().chars().all(|c| c.is_ascii_lowercase() || c == '_'));
            assert_eq!(
                serde_json::to_string(&id).unwrap(),
                format!("\"{}\"", id.key())
            );
        }
        assert_eq!(seen.len(), TweakId::ALL.len());
    }

    #[test]
    fn only_the_medium_tweaks_are_pro_only() {
        let pro: Vec<_> = TweakId::ALL
            .into_iter()
            .filter(|id| id.pro_only())
            .filter(|id| !catalog(*id).is_some_and(CatalogTweak::needs_admin))
            .collect();
        assert_eq!(
            pro,
            [
                TweakId::ClassicContextMenu,
                TweakId::StorageSense,
                TweakId::FullscreenOptimizations,
                TweakId::StopHungApps
            ]
        );
    }

    #[test]
    fn technical_text_lists_key_value_and_type() {
        let text = catalog(TweakId::HiddenFiles).unwrap().technical();
        assert_eq!(text, r"HKCU\…\Explorer\Advanced · Hidden = 1 (DWORD)");
        let menu = catalog(TweakId::ClassicContextMenu).unwrap().technical();
        assert!(menu.contains("(default) = \"\" (REG_SZ)"));
        assert!(menu.contains("undo: delete"));
    }

    #[test]
    fn new_saved_values_round_trip_and_old_journals_still_load() {
        let mut journal = TweakJournal::default();
        journal.record(
            TweakId::ClassicContextMenu,
            vec![
                SavedValue::KeyExisted { existed: false },
                SavedValue::Str { value: None },
            ],
            1,
        );
        journal.record(
            TweakId::AccessibilityHotkeys,
            vec![SavedValue::Str {
                value: Some("510".into()),
            }],
            2,
        );
        assert_eq!(TweakJournal::from_json(&journal.to_json()), journal);
        // A journal written before the new variants existed.
        let old = r#"{"entries":[{"id":"game_dvr","saved":[{"kind":"dword","value":1},{"kind":"dword","value":null}],"applied_unix":5}]}"#;
        let loaded = TweakJournal::from_json(old);
        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(
            loaded.entries[0].saved[0],
            SavedValue::Dword { value: Some(1) }
        );
    }

    #[test]
    fn a_tweak_changed_elsewhere_stops_counting_as_the_apps() {
        let mut journal = TweakJournal::default();
        journal.record(TweakId::GameDvr, Vec::new(), 1);
        assert!(journal.on_by_app(TweakId::GameDvr));
        assert!(journal.changed_elsewhere(TweakId::GameDvr));
        assert!(!journal.changed_elsewhere(TweakId::GameDvr));
        // Turned on again by someone else: still not the app's.
        assert!(!journal.on_by_app(TweakId::GameDvr));
        // Survives a save, and an older file without the list still loads.
        let again = TweakJournal::from_json(&journal.to_json());
        assert!(!again.on_by_app(TweakId::GameDvr));
        assert!(
            TweakJournal::from_json(r#"{"entries":[]}"#)
                .changed_elsewhere
                .is_empty()
        );
        // The app switches it itself: it counts again.
        assert!(journal.switched_by_app(TweakId::GameDvr));
        assert!(journal.on_by_app(TweakId::GameDvr));
    }

    #[test]
    fn broken_file_gives_empty_journal() {
        assert_eq!(TweakJournal::from_json("{"), TweakJournal::default());
    }
}

#[cfg(test)]
mod category_tests {
    use super::*;

    #[test]
    fn every_category_has_its_place_and_some_tweaks() {
        for (place, category) in TweakCategory::ALL.into_iter().enumerate() {
            assert_eq!(category as usize, place);
            let count = TweakId::ALL
                .iter()
                .filter(|id| id.category() == category)
                .count();
            assert!(count >= 4, "{category:?}: {count}");
        }
    }

    #[test]
    fn the_page_has_a_hundred_and_none_that_personalize_has() {
        let page = TweakId::ALL.into_iter().filter(|id| id.on_page());
        assert_eq!(page.count(), 100);
        use crate::look::Place;
        let written: Vec<_> = (CATALOG.iter().filter(|tweak| tweak.id.on_page()))
            .flat_map(|tweak| tweak.ops)
            .map(|op| (op.path.to_lowercase(), op.name))
            .collect();
        for switch in crate::look::all() {
            match switch.place {
                Place::Tweak { id, .. } => assert!(!id.on_page(), "{id:?}"),
                Place::Registry { path, name, .. } | Place::Number { path, name, .. } => {
                    assert!(!written.contains(&(path.to_lowercase(), name)), "{name}");
                }
                Place::Param(_) => {}
            }
        }
    }

    #[test]
    fn a_plan_setting_is_on_only_with_its_own_value() {
        let param = catalog(TweakId::DiskSleep).unwrap().params[0];
        let saved = |value| SavedValue::Power {
            plan: "0".into(),
            value,
        };
        assert!(param.is_on(&saved(0)));
        assert!(!param.is_on(&saved(1200)));
        assert!(!param.is_on(&SavedValue::Number { value: 0 }));
    }
}

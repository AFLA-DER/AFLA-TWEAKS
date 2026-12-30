//! Draws on the keyboard inside an ASUS laptop the effects it can't do by
//! itself (`afla_core::key_show`). The icon by the clock does it, so they go on
//! with the window closed. The thread lives only while one of them is in use,
//! and the last thing it does is to give the keyboard its own effect back.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use afla_core::key_lights::AsusGlow;
use afla_core::key_show::{self, Drawn, Ear, Frame, Pace, STEP, Show, ZONES};
use windows::Win32::Graphics::DXCore::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

use crate::com::Com;
use crate::counters::Counters;
use crate::key_lights::{self, Keyboard};

/// A frame is sent again after this, for a keyboard that forgot it: the laptop
/// slept, or another program wrote its own.
const AGAIN: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Stage {
    inbox: Option<Sender<Show>>,
    thread: Option<JoinHandle<()>>,
}

static STAGE: Mutex<Stage> = Mutex::new(Stage {
    inbox: None,
    thread: None,
});

/// Follows what the user chose. It only leaves word: it never waits.
pub fn follow(show: Show) {
    let mut stage = STAGE.lock().unwrap_or_else(|held| held.into_inner());
    if let Some(inbox) = &stage.inbox {
        let sent = inbox.send(show).is_ok();
        if show.drawn().is_none() {
            stage.inbox = None;
        }
        if sent {
            return;
        }
    }
    if show.drawn().is_none() {
        return;
    }
    let (inbox, news) = channel();
    let before = stage.thread.take();
    let thread = std::thread::Builder::new().name("key show".into());
    let thread = thread.spawn(move || {
        if let Some(before) = before {
            let _ = before.join();
        }
        run(show, &news);
    });
    stage.thread = thread.ok();
    stage.inbox = stage.thread.is_some().then_some(inbox);
}

/// The process ends: waits a little for the keyboard to have its effect back.
pub fn close() {
    let mut stage = STAGE.lock().unwrap_or_else(|held| held.into_inner());
    stage.inbox = None;
    let Some(thread) = stage.thread.take() else {
        return;
    };
    let since = Instant::now();
    while !thread.is_finished() && since.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn run(mut show: Show, news: &Receiver<Show>) {
    let _com = Com::start();
    let start = Instant::now();
    let mut pace = Pace::default();
    let mut keyboard: Option<Keyboard> = None;
    let mut source = None;
    let mut shown: Option<(Frame, Instant)> = None;
    while let Some((glow, drawn)) = show.glow.and_then(|glow| Some((glow, glow.drawn?))) {
        let mut wait = STEP;
        if pace.ready(start.elapsed()) {
            wait = drawn.every();
            if keyboard.is_none() {
                keyboard = Keyboard::open().ok();
                shown = None;
            }
            match &keyboard {
                Some(open) => {
                    let source = source.get_or_insert_with(|| Source::of(drawn, show.cores));
                    let before = shown.map_or([[0; 3]; ZONES], |(frame, _)| frame);
                    let frame = source.frame(glow, open.zones, start.elapsed(), before);
                    let new = shown.is_none_or(|(old, at)| old != frame || at.elapsed() > AGAIN);
                    if new {
                        match open.show(&frame) {
                            Ok(()) => shown = Some((frame, Instant::now())),
                            Err(_) => keyboard = None,
                        }
                    }
                }
                None => wait = AGAIN,
            }
        }
        match news.recv_timeout(wait) {
            Ok(next) => {
                if (next.drawn(), next.cores) != (show.drawn(), show.cores) {
                    source = None;
                }
                show = next;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    if let Some(glow) = show.glow {
        let _ = key_lights::asus_effect(glow);
    }
}

/// Where the colors of an effect come from.
enum Source {
    /// Whether the cores can be read, and the thermal zone for when they can't.
    Heat(bool, Option<Counters>),
    Cards,
    Screen(Screen),
    Battery,
    Sound(Drawn, Ear, Option<Sound>, Instant),
    Gradient,
    Zones,
}

impl Source {
    fn of(drawn: Drawn, cores: bool) -> Self {
        match drawn {
            Drawn::Heat => {
                let cores = cores && crate::processes::is_elevated();
                let zone = Counters::open(&[crate::sensors::THERMAL_ZONE]);
                Self::Heat(cores, zone)
            }
            Drawn::Cards => Self::Cards,
            Drawn::Ambient => Self::Screen(Screen::new()),
            Drawn::Battery => Self::Battery,
            Drawn::Spectrum | Drawn::Beat => {
                Self::Sound(drawn, Ear::default(), Sound::open().ok(), Instant::now())
            }
            Drawn::Gradient => Self::Gradient,
            Drawn::Zones => Self::Zones,
        }
    }

    fn frame(&mut self, glow: AsusGlow, zones: bool, now: Duration, before: Frame) -> Frame {
        match self {
            Self::Heat(cores, zone) => {
                let hottest = cores.then(|| crate::core_temps::read().ok()?.hottest());
                let degrees = hottest.flatten().or_else(|| {
                    let zone = zone.as_mut()?;
                    zone.collect()
                        .then(|| crate::sensors::hottest_zone(&zone.values(0)))?
                });
                [key_show::heat(degrees); ZONES]
            }
            Self::Cards => {
                let (integrated, dedicated) = cards().unwrap_or_default();
                [key_show::cards(integrated, dedicated); ZONES]
            }
            Self::Screen(screen) => match screen.pixels() {
                Some(pixels) => key_show::screen(&pixels, Screen::WIDTH as usize, &before),
                None => before,
            },
            Self::Battery => [key_show::charge(crate::power::charge()); ZONES],
            Self::Sound(drawn, ear, sound, looked) => {
                // The output may have changed: headphones, another screen.
                if looked.elapsed() > AGAIN {
                    *looked = Instant::now();
                    if sound.as_ref().is_none_or(|sound| !sound.is_default()) {
                        *sound = Sound::open().ok();
                    }
                }
                let heard = sound.as_ref().map(|sound| (sound.samples(), sound.rate));
                let (samples, rate) = match heard {
                    Some((Ok(samples), rate)) => (samples, rate),
                    Some((Err(_), _)) => {
                        *sound = None;
                        (Vec::new(), 1)
                    }
                    None => (Vec::new(), 1),
                };
                let levels = ear.hear(&samples, rate);
                match drawn {
                    Drawn::Beat => key_show::beat(levels, glow.color),
                    _ => key_show::spectrum(levels, zones),
                }
            }
            Self::Gradient => key_show::gradient(glow, zones, now),
            Self::Zones => key_show::one_zone(now),
        }
    }
}

/// Whether Windows sees an integrated graphics card, and a dedicated one. A
/// laptop that turns one off takes it away from Windows too.
fn cards() -> windows::core::Result<(bool, bool)> {
    // SAFETY: each answer is one byte, as Windows documents these two.
    unsafe {
        let factory: IDXCoreAdapterFactory = DXCoreCreateAdapterFactory()?;
        let list: IDXCoreAdapterList =
            factory.CreateAdapterList(&[DXCORE_ADAPTER_ATTRIBUTE_D3D11_GRAPHICS])?;
        let (mut integrated, mut dedicated) = (false, false);
        for at in 0..list.GetAdapterCount() {
            let card: IDXCoreAdapter = list.GetAdapter(at)?;
            let says = |what| {
                let mut yes = 0u8;
                let read = card.GetProperty(what, 1, (&raw mut yes).cast());
                read.is_ok() && yes != 0
            };
            if says(IsHardware) {
                if says(IsIntegrated) {
                    integrated = true;
                } else {
                    dedicated = true;
                }
            }
        }
        Ok((integrated, dedicated))
    }
}

/// The main screen, copied very small on the same bitmap each time.
struct Screen {
    canvas: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}

impl Screen {
    const WIDTH: i32 = 32;
    const HEIGHT: i32 = 18;

    fn new() -> Self {
        // SAFETY: given back on drop.
        unsafe {
            let screen = GetDC(None);
            let canvas = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, Self::WIDTH, Self::HEIGHT);
            let old = SelectObject(canvas, bitmap.into());
            SetStretchBltMode(canvas, COLORONCOLOR);
            ReleaseDC(None, screen);
            Self {
                canvas,
                bitmap,
                old,
            }
        }
    }

    /// `None` when Windows doesn't let it be seen, as with the PC locked.
    fn pixels(&self) -> Option<Vec<u8>> {
        // SAFETY: copies as many pixels as the bitmap has.
        unsafe {
            let screen = GetDC(None);
            let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let done = StretchBlt(
                self.canvas,
                0,
                0,
                Self::WIDTH,
                Self::HEIGHT,
                Some(screen),
                0,
                0,
                width,
                height,
                SRCCOPY,
            );
            ReleaseDC(None, screen);
            done.as_bool().then_some(())?;
        }
        Some(crate::exe_info::read_bitmap(self.bitmap)?.2)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: made in `new`, and nobody else has them.
        unsafe {
            SelectObject(self.canvas, self.old);
            let _ = DeleteDC(self.canvas);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

/// What the PC is playing, heard from its own output: no microphone.
struct Sound {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    id: String,
    rate: u32,
    channels: usize,
}

fn output() -> windows::core::Result<(IMMDevice, String)> {
    // SAFETY: COM is on in this thread; the name is copied, then freed.
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = all.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let name = device.GetId()?;
        let id = name.to_string().unwrap_or_default();
        CoTaskMemFree(Some(name.0.cast()));
        Ok((device, id))
    }
}

impl Sound {
    fn open() -> windows::core::Result<Self> {
        /// How much waits to be read, in units of 100 ns: a second.
        const KEPT: i64 = 10_000_000;
        let (device, id) = output()?;
        // SAFETY: Windows gives the format it mixes with, always of 32-bit
        // numbers, and it is freed after its last use.
        unsafe {
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let (rate, channels, bits) = {
                let format = format.read_unaligned();
                (
                    format.nSamplesPerSec,
                    format.nChannels,
                    format.wBitsPerSample,
                )
            };
            let begun = client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                KEPT,
                0,
                format,
                None,
            );
            CoTaskMemFree(Some(format.cast()));
            begun?;
            if bits != 32 || channels == 0 {
                return Err(AUDCLNT_E_UNSUPPORTED_FORMAT.into());
            }
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Self {
                client,
                capture,
                id,
                rate,
                channels: channels.into(),
            })
        }
    }

    fn is_default(&self) -> bool {
        output().is_ok_and(|(_, id)| id == self.id)
    }

    /// What was played since the last time, all the channels together. Nothing
    /// comes while the PC is silent.
    fn samples(&self) -> windows::core::Result<Vec<f32>> {
        let mut all = Vec::new();
        // SAFETY: the samples are read before their packet is given back.
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                (self.capture).GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 && !data.is_null() {
                    let count = frames as usize * self.channels;
                    let samples = std::slice::from_raw_parts(data.cast::<f32>(), count);
                    let channels = self.channels as f32;
                    let mixed = samples.chunks_exact(self.channels);
                    all.extend(mixed.map(|one| one.iter().sum::<f32>() / channels));
                }
                self.capture.ReleaseBuffer(frames)?;
            }
        }
        Ok(all)
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        // SAFETY: a client of ours, started in `open`.
        let _ = unsafe { self.client.Stop() };
    }
}

#[cfg(test)]
mod tests {
    use afla_core::key_lights::{AsusEffect, AsusSpeed};
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    use super::*;

    /// The processor time of this process, in seconds.
    fn worked() -> f64 {
        let mut times = [FILETIME::default(); 4];
        let [made, ended, kernel, user] = &mut times;
        // SAFETY: four times of ours.
        unsafe { GetProcessTimes(GetCurrentProcess(), made, ended, kernel, user) }.unwrap();
        let units = |time: FILETIME| {
            f64::from(time.dwHighDateTime) * 2f64.powi(32) + f64::from(time.dwLowDateTime)
        };
        (units(times[2]) + units(times[3])) / 1e7
    }

    #[test]
    #[ignore = "listens to what this PC plays and looks at its screen"]
    fn what_this_pc_shows_and_plays() {
        let _com = Com::start();
        for drawn in [Drawn::Heat, Drawn::Beat, Drawn::Spectrum, Drawn::Ambient] {
            let mut source = Source::of(drawn, false);
            let mut frame = [[0; 3]; ZONES];
            let (from, since) = (worked(), Instant::now());
            while since.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(STEP);
                frame = source.frame(AsusGlow::default(), true, since.elapsed(), frame);
            }
            let work = (worked() - from) / since.elapsed().as_secs_f64() * 100.;
            println!("{drawn:?}: {frame:?}, {work:.1}% of a core");
        }
    }

    /// `cargo test -p afla-system key_show:: -- --ignored --nocapture`, with
    /// AFLA_TEST_BEFORE=wave (or still) for the effect to put back.
    #[test]
    #[ignore = "lights this PC's keyboard"]
    fn every_effect_on_this_keyboard() {
        let before = AsusGlow {
            effect: match std::env::var("AFLA_TEST_BEFORE").as_deref() {
                Ok("wave") => AsusEffect::Wave,
                _ => AsusEffect::Still,
            },
            speed: AsusSpeed::Fast,
            ..Default::default()
        };
        let tell = |glow| {
            follow(Show {
                glow: Some(glow),
                cores: true,
            })
        };
        println!("zones: {:?}", Keyboard::open().map(|open| open.zones));
        println!("cards: {:?}, charge: {:?}", cards(), crate::power::charge());
        let _com = Com::start();
        for drawn in Drawn::ALL {
            let mut source = Source::of(drawn, true);
            let since = Instant::now();
            let (from, mut frame) = (worked(), [[0; 3]; ZONES]);
            while since.elapsed() < Duration::from_secs(3) {
                std::thread::sleep(drawn.every().min(Duration::from_secs(1)));
                frame = source.frame(before, true, since.elapsed(), frame);
                assert!(Keyboard::open().and_then(|open| open.show(&frame)).is_ok());
            }
            let work = (worked() - from) / since.elapsed().as_secs_f64() * 100.;
            println!("{drawn:?}: {frame:?}, {work:.1}% of a core");
        }
        for drawn in Drawn::ALL {
            let from = (worked(), Instant::now());
            tell(AsusGlow {
                drawn: Some(drawn),
                ..before
            });
            std::thread::sleep(Duration::from_secs(4));
            let work = (worked() - from.0) / from.1.elapsed().as_secs_f64() * 100.;
            println!("{drawn:?} on its thread: {work:.1}% of a core");
        }
        tell(before);
        close();
        assert!(STAGE.lock().unwrap().thread.is_none());
        println!("back to {:?}", key_lights::asus_effect(before));
    }
}

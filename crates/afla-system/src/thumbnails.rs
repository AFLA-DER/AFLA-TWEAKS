//! The pictures of files as Windows makes them for File Explorer (images,
//! videos, documents, the icon of the rest), for the Disk space page.
//!
//! One thread asks for all of them and never closes COM: the libraries that
//! make the pictures are other programs', and closing COM unloads them while
//! they may still be at work.

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Pixels from the top, four bytes each: blue, green, red and opacity.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Asked this close to each other: files on screen together.
const TOGETHER: Duration = Duration::from_millis(100);

type Done = Box<dyn FnOnce(Option<Picture>) + Send>;

struct Queue {
    waiting: Mutex<Vec<(Instant, PathBuf, u32, Done)>>,
    more: Condvar,
}

/// Asks for the picture of `path`, at most `size` pixels wide and tall. The
/// last ones asked come first, in their order: they are on screen now. `done` runs on the
/// thread that makes them.
pub fn request(path: PathBuf, size: u32, done: impl FnOnce(Option<Picture>) + Send + 'static) {
    static QUEUE: OnceLock<&'static Queue> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let queue: &'static Queue = Box::leak(Box::new(Queue {
            waiting: Mutex::default(),
            more: Condvar::new(),
        }));
        std::thread::spawn(move || work(queue));
        queue
    });
    let mut waiting = queue.waiting.lock().unwrap_or_else(PoisonError::into_inner);
    waiting.push((Instant::now(), path, size, Box::new(done)));
    queue.more.notify_one();
}

fn work(queue: &Queue) {
    imp::start();
    loop {
        let mut waiting = queue.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let (_, path, size, done) = loop {
            if let Some(last) = waiting.last().map(|(asked, ..)| *asked) {
                let old = |asked: Instant| last.duration_since(asked) > TOGETHER;
                let first = waiting.partition_point(|(asked, ..)| old(*asked));
                break waiting.remove(first);
            }
            waiting = queue
                .more
                .wait(waiting)
                .unwrap_or_else(PoisonError::into_inner);
        };
        drop(waiting);
        done(picture(&path, size));
    }
}

fn picture(path: &Path, size: u32) -> Option<Picture> {
    let mut picture = imp::picture(path, size)?;
    // Windows gives the colors already dimmed by the opacity.
    for pixel in picture.bgra.as_chunks_mut::<4>().0 {
        let opacity = u32::from(pixel[3]);
        if (1..255).contains(&opacity) {
            for part in &mut pixel[..3] {
                *part = (u32::from(*part) * 255 / opacity).min(255) as u8;
            }
        }
    }
    Some(picture)
}

#[cfg(not(windows))]
mod imp {
    pub fn start() {}
    pub fn picture(_: &std::path::Path, _: u32) -> Option<super::Picture> {
        None
    }
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::DeleteObject;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT,
    };
    use windows::core::HSTRING;

    pub fn start() {
        // SAFETY: this thread's own COM, never closed (see the module).
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    }

    pub fn picture(path: &Path, size: u32) -> Option<super::Picture> {
        let size = SIZE {
            cx: size as i32,
            cy: size as i32,
        };
        // SAFETY: COM is on in this thread; the bitmap is ours to delete.
        let bitmap = unsafe {
            let item: IShellItemImageFactory =
                SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
            item.GetImage(size, SIIGBF_RESIZETOFIT).ok()?
        };
        let read = crate::exe_info::read_bitmap(bitmap);
        // SAFETY: made by GetImage for us.
        unsafe {
            let _ = DeleteObject(bitmap.into());
        }
        let (width, height, mut bgra) = read?;
        // A picture with no opacity at all is a solid one.
        let (pixels, _) = bgra.as_chunks_mut::<4>();
        if pixels.iter().all(|pixel| pixel[3] == 0) {
            pixels.iter_mut().for_each(|pixel| pixel[3] = 255);
        }
        Some(super::Picture {
            width,
            height,
            bgra,
        })
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn windows_makes_the_picture_of_a_program_and_none_of_nothing() {
        let (send, answer) = std::sync::mpsc::channel();
        for path in [r"C:\Windows\explorer.exe", r"C:\does-not-exist\nothing.png"] {
            let send = send.clone();
            request(path.into(), 96, move |picture| {
                let _ = send.send((path, picture));
            });
        }
        for _ in 0..2 {
            let wait = std::time::Duration::from_secs(20);
            let (path, picture) = answer.recv_timeout(wait).unwrap();
            if path.ends_with("explorer.exe") {
                let picture = picture.unwrap();
                assert!(picture.width <= 96 && picture.height <= 96);
                let bytes = (picture.width * picture.height * 4) as usize;
                assert_eq!(picture.bgra.len(), bytes);
                assert!(picture.bgra.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
            } else {
                assert!(picture.is_none());
            }
        }
    }
}

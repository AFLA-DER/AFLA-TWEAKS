//! COM on the current thread, for as long as the work lasts.
//!
//! Left open on one of the app's shared threads, it keeps every "Open file"
//! window of the app hidden: whoever starts it must also close it.

use std::marker::PhantomData;

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

/// COM is on while this lives. Declare it before any COM object, so that it
/// goes after them; it stays on the thread that made it.
pub(crate) struct Com {
    started: bool,
    _thread: PhantomData<*const ()>,
}

impl Com {
    pub(crate) fn start() -> Self {
        // SAFETY: closed in `drop`, on this same thread. A thread where COM
        // already runs the other way is fine: nothing to close then.
        let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        Self {
            started,
            _thread: PhantomData,
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.started {
            // SAFETY: this thread's own successful CoInitializeEx.
            unsafe { CoUninitialize() };
        }
    }
}

//! Windows' performance counters, the numbers Task Manager and Performance
//! Monitor read. Names in English on any language of Windows. Reads only.

#[cfg(windows)]
pub use imp::Counters;

#[cfg(windows)]
mod imp {
    use windows::Win32::System::Performance::{
        PDH_FMT, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
        PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
        PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    };
    use windows::core::{HSTRING, PCWSTR};

    /// PDH_FMT_NOCAP100: with several processors a value may pass 100.
    const NO_CAP: u32 = 0x8000;

    /// Counters read together. Many measure what happened between two
    /// collections: keep one alive and collect at a steady interval.
    pub struct Counters {
        query: PDH_HQUERY,
        /// `None`: this PC doesn't have that counter.
        counters: Vec<Option<PDH_HCOUNTER>>,
    }

    impl Counters {
        pub fn open(paths: &[&str]) -> Option<Self> {
            let mut query = PDH_HQUERY::default();
            // SAFETY: plain calls; the query is closed when dropped.
            unsafe {
                if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                    return None;
                }
                let counters = paths
                    .iter()
                    .map(|path| {
                        let mut counter = PDH_HCOUNTER::default();
                        (PdhAddEnglishCounterW(query, &HSTRING::from(*path), 0, &mut counter) == 0)
                            .then_some(counter)
                    })
                    .collect();
                // The first collection is the baseline for the next one.
                PdhCollectQueryData(query);
                Some(Self { query, counters })
            }
        }

        /// Takes a new reading of every counter; false when Windows can't.
        pub fn collect(&mut self) -> bool {
            unsafe { PdhCollectQueryData(self.query) == 0 }
        }

        /// The instances of the counter at `index` and their values.
        pub fn values(&self, index: usize) -> Vec<(String, f64)> {
            let Some(Some(counter)) = self.counters.get(index).copied() else {
                return Vec::new();
            };
            let format = PDH_FMT(PDH_FMT_DOUBLE.0 | NO_CAP);
            let (mut size, mut count) = (0u32, 0u32);
            // SAFETY: Windows fills at most `size` bytes of the buffer, and the
            // names it points to live inside it.
            unsafe {
                if PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, None)
                    != PDH_MORE_DATA
                    || size == 0
                {
                    return Vec::new();
                }
                // u64s keep the items (pointers and doubles) aligned.
                let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
                let items = buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
                if PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, Some(items))
                    != 0
                {
                    return Vec::new();
                }
                (0..count as usize)
                    .filter_map(|index| {
                        let item = &*items.add(index);
                        // 0 = valid data, 1 = new data.
                        if item.FmtValue.CStatus > 1 {
                            return None;
                        }
                        let name = item.szName.to_string().ok()?;
                        Some((name, item.FmtValue.Anonymous.doubleValue))
                    })
                    .collect()
            }
        }
    }

    impl Drop for Counters {
        fn drop(&mut self) {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}

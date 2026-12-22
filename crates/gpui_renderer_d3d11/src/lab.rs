//! Experiments and timers, switched by the environment.
#![allow(missing_docs)]

use std::{
    fmt::Write as _,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Instant,
};

use windows::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetThreadTimes},
};

pub fn has(name: &str) -> bool {
    static WORDS: OnceLock<Vec<String>> = OnceLock::new();
    WORDS
        .get_or_init(|| {
            std::env::var("LAB")
                .unwrap_or_default()
                .split(',')
                .map(str::to_owned)
                .collect()
        })
        .iter()
        .any(|word| word == name)
}

pub struct Timer {
    name: &'static str,
    nanos: AtomicU64,
    count: AtomicU64,
}

impl Timer {
    const fn new(name: &'static str) -> Self {
        Self {
            name,
            nanos: AtomicU64::new(0),
            count: AtomicU64::new(0),
        }
    }

    pub fn time<R>(&self, work: impl FnOnce() -> R) -> R {
        let start = Instant::now();
        let result = work();
        self.nanos
            .fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
        self.count.fetch_add(1, Relaxed);
        result
    }

    pub fn add(&self, amount: u64) {
        self.count.fetch_add(amount, Relaxed);
    }
}

pub static SHAPE: Timer = Timer::new("shape");
pub static SHAPED: Timer = Timer::new("shaped-bytes");
pub static RASTER: Timer = Timer::new("raster");
pub static DRAW: Timer = Timer::new("draw");
pub static HASH: Timer = Timer::new("hash");
pub static UPLOAD: Timer = Timer::new("upload");
pub static ENCODE: Timer = Timer::new("encode");
pub static PRESENT: Timer = Timer::new("present");
pub static PRIMITIVES: Timer = Timer::new("primitives");
pub static TOUCHED: Timer = Timer::new("touched");
pub static BATCHES: Timer = Timer::new("batches");
pub static AREA: Timer = Timer::new("area-permille");
pub static REGIONS: Timer = Timer::new("regions-permille");

static ALL: [&Timer; 13] = [
    &SHAPE,
    &SHAPED,
    &RASTER,
    &DRAW,
    &HASH,
    &UPLOAD,
    &ENCODE,
    &PRESENT,
    &PRIMITIVES,
    &TOUCHED,
    &BATCHES,
    &AREA,
    &REGIONS,
];

fn milliseconds(time: FILETIME) -> f64 {
    (u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)) as f64 / 1e4
}

/// Prints the sums so far, every ten frames.
pub fn frame() {
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    let frame = FRAMES.fetch_add(1, Relaxed) + 1;
    if frame % 10 != 0 {
        return;
    }
    let mut process = [FILETIME::default(); 4];
    let mut thread = [FILETIME::default(); 4];
    // SAFETY: the handles are pseudo handles and the four outputs live through each call.
    unsafe {
        let [created, exited, kernel, user] = &mut process;
        let _ = GetProcessTimes(GetCurrentProcess(), created, exited, kernel, user);
        let [created, exited, kernel, user] = &mut thread;
        let _ = GetThreadTimes(GetCurrentThread(), created, exited, kernel, user);
    }
    let mut line = format!(
        "LAB frame={frame} process={:.1} thread={:.1}",
        milliseconds(process[2]) + milliseconds(process[3]),
        milliseconds(thread[2]) + milliseconds(thread[3]),
    );
    for timer in ALL {
        let _ = write!(
            line,
            " {}={:.3}/{}",
            timer.name,
            timer.nanos.load(Relaxed) as f64 / 1e6,
            timer.count.load(Relaxed)
        );
    }
    eprintln!("{line}");
}

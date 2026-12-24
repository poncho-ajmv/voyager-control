//! Detecta la reanudación: durante la suspensión solo avanza `CLOCK_BOOTTIME`.
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub(crate) static HID_RECONNECT_REQUESTED: AtomicBool = AtomicBool::new(false);

pub(crate) struct ResumeNotification(Arc<AtomicBool>);

fn suspended_time() -> Duration {
    let clock = |id| {
        let mut time = unsafe { std::mem::zeroed::<libc::timespec>() };
        unsafe { libc::clock_gettime(id, &mut time) };
        Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
    };
    let awake = clock(libc::CLOCK_MONOTONIC);
    clock(libc::CLOCK_BOOTTIME).saturating_sub(awake)
}

impl ResumeNotification {
    pub(crate) fn register() -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        std::thread::spawn(move || {
            let mut last = suspended_time();
            while !stopped.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(1));
                let now = suspended_time();
                if now > last + Duration::from_millis(500) {
                    HID_RECONNECT_REQUESTED.store(true, Ordering::Relaxed);
                }
                last = now;
            }
        });
        Some(Self(stop))
    }
}

impl Drop for ResumeNotification {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

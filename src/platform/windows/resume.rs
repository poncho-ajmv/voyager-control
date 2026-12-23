use std::sync::atomic::{AtomicBool, Ordering};
pub(crate) static HID_RECONNECT_REQUESTED: AtomicBool = AtomicBool::new(false);

pub(crate) struct ResumeNotification(isize);

impl ResumeNotification {
    pub(crate) fn register() -> Option<Self> {
        use windows_sys::Win32::{
            System::Power::{
                DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification,
            },
            UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC},
        };

        unsafe extern "system" fn on_power_event(
            _: *const std::ffi::c_void,
            event: u32,
            _: *const std::ffi::c_void,
        ) -> u32 {
            if event == PBT_APMRESUMEAUTOMATIC {
                HID_RECONNECT_REQUESTED.store(true, Ordering::Relaxed);
            }
            0
        }

        let mut callback = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(on_power_event),
            Context: std::ptr::null_mut(),
        };
        let mut handle = std::ptr::null_mut();
        // Windows copies the routine and context for this registration.
        let status = unsafe {
            PowerRegisterSuspendResumeNotification(
                DEVICE_NOTIFY_CALLBACK,
                (&raw mut callback).cast(),
                &raw mut handle,
            )
        };
        (status == 0).then(|| Self(handle as isize))
    }
}

impl Drop for ResumeNotification {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::System::Power::PowerUnregisterSuspendResumeNotification(self.0)
        };
    }
}

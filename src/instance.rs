use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
};

use windows_sys::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0},
        System::Threading::{CreateEventW, SetEvent, WaitForSingleObject},
    },
    w,
};

pub struct GuiInstance(OwnedHandle);

impl GuiInstance {
    pub fn acquire(start_minimized: bool) -> io::Result<Option<Self>> {
        Self::acquire_named(
            w!("Local\\VoyagerControl.WindowActivation"),
            !start_minimized,
        )
    }

    fn acquire_named(name: *const u16, activate_existing: bool) -> io::Result<Option<Self>> {
        let handle = unsafe { CreateEventW(ptr::null(), 0, 0, name) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let instance = Self(unsafe { OwnedHandle::from_raw_handle(handle) });
        if already_running {
            if activate_existing && unsafe { SetEvent(instance.0.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            return Ok(None);
        }
        Ok(Some(instance))
    }

    pub fn take_activation(&self) -> bool {
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), 0) == WAIT_OBJECT_0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manual_launch_signals_the_existing_instance_only_once() {
        let name = format!("Local\\VoyagerControl.test.{}\0", std::process::id())
            .encode_utf16()
            .collect::<Vec<_>>();
        let name = name.as_ptr();
        let first = GuiInstance::acquire_named(name, false).unwrap().unwrap();
        assert!(GuiInstance::acquire_named(name, false).unwrap().is_none());
        assert!(!first.take_activation());
        assert!(GuiInstance::acquire_named(name, true).unwrap().is_none());
        assert!(first.take_activation());
        assert!(!first.take_activation());
        drop(first);
        assert!(GuiInstance::acquire_named(name, false).unwrap().is_some());
    }
}

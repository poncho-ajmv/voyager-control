//! Una sola ventana por usuario mediante un socket abstracto, que desaparece con el proceso.
use std::{
    io,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixListener, UnixStream},
    },
};

pub struct GuiInstance(UnixListener);

impl GuiInstance {
    pub fn acquire(start_minimized: bool) -> io::Result<Option<Self>> {
        let name = format!("voyager-control-{}", unsafe { libc::getuid() });
        Self::acquire_named(&name, !start_minimized)
    }

    fn acquire_named(name: &str, activate_existing: bool) -> io::Result<Option<Self>> {
        let address = SocketAddr::from_abstract_name(name)?;
        match UnixListener::bind_addr(&address) {
            Ok(listener) => {
                listener.set_nonblocking(true)?;
                Ok(Some(Self(listener)))
            }
            Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                if activate_existing {
                    UnixStream::connect_addr(&address)?;
                }
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    pub fn take_activation(&self) -> bool {
        self.0.accept().is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manual_launch_signals_the_existing_instance_only_once() {
        let name = format!("voyager-test-{}", std::process::id());
        let first = GuiInstance::acquire_named(&name, false).unwrap().unwrap();
        assert!(GuiInstance::acquire_named(&name, false).unwrap().is_none());
        assert!(!first.take_activation());
        assert!(GuiInstance::acquire_named(&name, true).unwrap().is_none());
        assert!(first.take_activation());
        assert!(!first.take_activation());
        drop(first);
        assert!(GuiInstance::acquire_named(&name, false).unwrap().is_some());
    }
}

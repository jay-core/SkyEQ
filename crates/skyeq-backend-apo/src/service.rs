//! Stopping and starting Windows' audio service (card R-17). It reads an
//! output's effects when it starts, and holds the effect's file open.
#![allow(unsafe_code, reason = "calls Windows' service manager")]

use core::ptr::null;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_NOT_ACTIVE, ERROR_TIMEOUT, GetLastError,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, ControlService, ENUM_SERVICE_STATUSW, EnumDependentServicesW,
    OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_HANDLE, SC_MANAGER_CONNECT,
    SERVICE_ACTIVE, SERVICE_CONTROL_STOP, SERVICE_ENUMERATE_DEPENDENTS, SERVICE_QUERY_STATUS,
    SERVICE_RUNNING, SERVICE_START, SERVICE_STATUS, SERVICE_STOP, SERVICE_STOPPED, StartServiceW,
};

use crate::registry::wide;

/// The service the audio service depends on: stopping it stops both.
const BUILDER: &str = "AudioEndpointBuilder";
/// The audio service.
const AUDIO: &str = "Audiosrv";
/// How long a service may take to stop or start.
const PATIENCE: Duration = Duration::from_secs(30);
/// Dependent services read at most.
const ROOM: usize = 64;

struct Handle(SC_HANDLE);

impl Handle {
    fn new(raw: SC_HANDLE) -> Result<Self, u32> {
        if raw.is_null() {
            Err(unsafe { GetLastError() })
        } else {
            Ok(Self(raw))
        }
    }

    fn manager() -> Result<Self, u32> {
        Self::new(unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) })
    }

    fn service(&self, name: &[u16]) -> Result<Self, u32> {
        let rights =
            SERVICE_STOP | SERVICE_START | SERVICE_QUERY_STATUS | SERVICE_ENUMERATE_DEPENDENTS;
        Self::new(unsafe { OpenServiceW(self.0, name.as_ptr(), rights) })
    }

    fn state(&self) -> Result<u32, u32> {
        let mut status = SERVICE_STATUS::default();
        if unsafe { QueryServiceStatus(self.0, &raw mut status) } == 0 {
            return Err(unsafe { GetLastError() });
        }
        Ok(status.dwCurrentState)
    }

    fn wait(&self, state: u32) -> Result<(), u32> {
        let since = Instant::now();
        while self.state()? != state {
            if since.elapsed() > PATIENCE {
                return Err(ERROR_TIMEOUT);
            }
            sleep(Duration::from_millis(50));
        }
        Ok(())
    }

    fn stop(&self) -> Result<(), u32> {
        let mut status = SERVICE_STATUS::default();
        if unsafe { ControlService(self.0, SERVICE_CONTROL_STOP, &raw mut status) } == 0 {
            let code = unsafe { GetLastError() };
            if code != ERROR_SERVICE_NOT_ACTIVE {
                return Err(code);
            }
        }
        self.wait(SERVICE_STOPPED)
    }

    fn start(&self) -> Result<(), u32> {
        if unsafe { StartServiceW(self.0, 0, null()) } == 0 {
            let code = unsafe { GetLastError() };
            if code != ERROR_SERVICE_ALREADY_RUNNING {
                return Err(code);
            }
        }
        self.wait(SERVICE_RUNNING)
    }

    /// The running services that need this one, in the order to stop them.
    fn dependents(&self) -> Result<Vec<Vec<u16>>, u32> {
        let mut found = vec![ENUM_SERVICE_STATUSW::default(); ROOM];
        let size = u32::try_from(size_of_val(found.as_slice())).unwrap_or(0);
        let (mut needed, mut count) = (0, 0);
        let listed = unsafe {
            EnumDependentServicesW(
                self.0,
                SERVICE_ACTIVE,
                found.as_mut_ptr(),
                size,
                &raw mut needed,
                &raw mut count,
            )
        };
        if listed == 0 {
            return Err(unsafe { GetLastError() });
        }
        let count = usize::try_from(count).unwrap_or(0);
        Ok(found
            .iter()
            .take(count)
            .map(|s| {
                let mut name = Vec::new();
                let mut at = s.lpServiceName.cast_const();
                loop {
                    let unit = unsafe { at.read() };
                    name.push(unit);
                    if unit == 0 {
                        return name;
                    }
                    at = unsafe { at.add(1) };
                }
            })
            .collect())
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseServiceHandle(self.0) };
    }
}

/// The audio services, stopped; [`Stopped::start`] starts them again.
pub(crate) struct Stopped {
    names: Vec<Vec<u16>>,
}

impl Stopped {
    /// Starts the services again, the first stopped last.
    ///
    /// # Errors
    /// Windows' first error number; the other services are started anyway.
    pub(crate) fn start(self) -> Result<(), u32> {
        let manager = Handle::manager()?;
        let mut outcome = Ok(());
        for name in self.names.iter().rev() {
            outcome = outcome.and(manager.service(name).and_then(|s| s.start()));
        }
        outcome
    }
}

/// Stops the audio services.
///
/// # Errors
/// Windows' error number; whatever was stopped is started again first.
pub(crate) fn stop() -> Result<Stopped, u32> {
    let manager = Handle::manager()?;
    let builder = manager.service(&wide(BUILDER))?;
    let mut stopped = Stopped { names: Vec::new() };
    let mut names = builder.dependents()?;
    if !names.iter().any(|n| *n == wide(AUDIO)) {
        names.push(wide(AUDIO));
    }
    names.push(wide(BUILDER));
    for name in names {
        let outcome = manager.service(&name).and_then(|s| s.stop());
        stopped.names.push(name);
        if let Err(code) = outcome {
            let _ = stopped.start();
            return Err(code);
        }
    }
    Ok(stopped)
}

/// The audio service runs.
pub(crate) fn runs() -> bool {
    let state = || -> Result<u32, u32> {
        let manager = Handle::manager()?;
        let name = wide(AUDIO);
        let rights = SERVICE_QUERY_STATUS;
        Handle::new(unsafe { OpenServiceW(manager.0, name.as_ptr(), rights) })?.state()
    };
    state() == Ok(SERVICE_RUNNING)
}

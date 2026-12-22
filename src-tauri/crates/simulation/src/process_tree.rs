use std::process::Child;

use crate::SimulationError;

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::AsRawHandle;
    use std::ptr::null;
    use std::sync::atomic::{AtomicBool, Ordering};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    use super::{Child, SimulationError};

    pub(crate) struct ProcessTree {
        handle: HANDLE,
        terminated: AtomicBool,
    }

    
    unsafe impl Send for ProcessTree {}
    unsafe impl Sync for ProcessTree {}

    impl ProcessTree {
        pub(crate) fn new() -> Result<Self, SimulationError> {
            let handle = unsafe { CreateJobObjectW(null(), null()) };
            if handle.is_null() {
                return Err(SimulationError::io(
                    "无法创建 Windows 推演进程作业对象",
                    std::io::Error::last_os_error(),
                ));
            }

            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let configured = unsafe {
                SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast::<c_void>(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if configured == 0 {
                let error = std::io::Error::last_os_error();
                unsafe { CloseHandle(handle) };
                return Err(SimulationError::io(
                    "无法配置 Windows 推演进程作业对象",
                    error,
                ));
            }

            Ok(Self {
                handle,
                terminated: AtomicBool::new(false),
            })
        }

        pub(crate) fn attach(&self, child: &Child) -> Result<(), SimulationError> {
            let process = child.as_raw_handle() as HANDLE;
            if unsafe { AssignProcessToJobObject(self.handle, process) } == 0 {
                return Err(SimulationError::io(
                    "无法将推演引擎纳入 Windows 作业对象",
                    std::io::Error::last_os_error(),
                ));
            }
            Ok(())
        }

        pub(crate) fn terminate(&self) {
            if !self.terminated.swap(true, Ordering::AcqRel) {
                unsafe {
                    TerminateJobObject(self.handle, 1);
                }
            }
        }
    }

    impl Drop for ProcessTree {
        fn drop(&mut self) {
            self.terminate();
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Child, SimulationError};

    pub(crate) struct ProcessTree;

    impl ProcessTree {
        pub(crate) fn new() -> Result<Self, SimulationError> {
            Ok(Self)
        }

        pub(crate) fn attach(&self, _child: &Child) -> Result<(), SimulationError> {
            Ok(())
        }

        pub(crate) fn terminate(&self) {}
    }
}

pub(crate) use platform::ProcessTree;

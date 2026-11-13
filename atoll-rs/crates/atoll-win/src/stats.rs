//! How busy the machine is.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

use crate::error::Result;

/// The memory of the machine.
pub struct Memory {
    pub total: u64,
    pub available: u64,
}

impl Memory {
    /// How much is used, in bytes.
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }

    /// How much is used, in percent.
    pub fn used_percent(&self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        (self.used() as f64 / self.total as f64 * 100.0) as f32
    }
}

/// How much memory the machine has.
pub fn memory() -> Result<Memory> {
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut status)?;
        Ok(Memory {
            total: status.ullTotalPhys,
            available: status.ullAvailPhys,
        })
    }
}

/// How long the processor has been busy and how long it has been idle.
#[derive(Debug, Clone, Copy, Default)]
pub struct Times {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

/// Read the ticks of the processor.
pub fn system_times() -> Result<Times> {
    unsafe {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        GetSystemTimes(
            Some(&mut idle),
            Some(&mut kernel),
            Some(&mut user),
        )?;
        Ok(Times {
            idle: ticks(&idle),
            kernel: ticks(&kernel),
            user: ticks(&user),
        })
    }
}

/// The number of 100-nanosecond ticks in a file time.
fn ticks(time: &FILETIME) -> u64 {
    ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
}

/// How busy the processor is since the last call, in percent.
///
/// The first call has nothing to compare with and returns zero.
pub fn cpu_usage(previous: &mut Option<Times>) -> f32 {
    let Ok(now) = system_times() else {
        return 0.0;
    };
    let Some(before) = *previous else {
        *previous = Some(now);
        return 0.0;
    };
    *previous = Some(now);

    let idle = now.idle.saturating_sub(before.idle);
    let total = now.kernel.saturating_sub(before.kernel) + now.user.saturating_sub(before.user);
    if total == 0 {
        return 0.0;
    }
    // The idle time is part of the kernel time.
    let busy = total.saturating_sub(idle);
    (busy as f64 / total as f64 * 100.0) as f32
}

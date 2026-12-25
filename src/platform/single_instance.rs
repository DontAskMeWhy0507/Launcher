use crate::platform::PlatformEvent;
use std::thread;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, FILE_SHARE_NONE, OPEN_EXISTING,
    PIPE_ACCESS_INBOUND, ReadFile, WriteFile,
};
#[cfg(windows)]
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex};
#[cfg(windows)]
use windows::core::PCWSTR;

pub const APP_GUID: &str = "Launcher-Unique-Mutex-Guid-12345";
const PIPE_NAME: &str = r"\\.\pipe\Launcher-Unique-Mutex-Guid-12345";

pub struct InstanceGuard {
    #[cfg(windows)]
    mutex_handle: Option<HANDLE>,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some(handle) = self.mutex_handle.take()
            && !handle.is_invalid()
        {
            unsafe {
                let _ = ReleaseMutex(handle);
                let _ = CloseHandle(handle);
            }
        }
    }
}

pub enum InstanceAcquireResult {
    Primary(InstanceGuard),
    Secondary,
}

#[cfg(windows)]
pub fn acquire_single_instance(start_in_background: bool) -> InstanceAcquireResult {
    let wide_name: Vec<u16> = APP_GUID.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe { CreateMutexW(None, true, PCWSTR(wide_name.as_ptr())) };
    match handle {
        Ok(h) => {
            let already_exists = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
            if already_exists {
                unsafe {
                    let _ = CloseHandle(h);
                }
                if !start_in_background {
                    signal_first_instance();
                }
                InstanceAcquireResult::Secondary
            } else {
                InstanceAcquireResult::Primary(InstanceGuard {
                    mutex_handle: Some(h),
                })
            }
        }
        Err(_) => InstanceAcquireResult::Primary(InstanceGuard { mutex_handle: None }),
    }
}

#[cfg(not(windows))]
pub fn acquire_single_instance(_start_in_background: bool) -> InstanceAcquireResult {
    InstanceAcquireResult::Primary(InstanceGuard {})
}

#[cfg(windows)]
pub fn signal_first_instance() {
    let wide_pipe: Vec<u16> = PIPE_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    for _ in 0..5 {
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide_pipe.as_ptr()),
                FILE_GENERIC_WRITE.0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        if let Ok(h) = handle
            && h != INVALID_HANDLE_VALUE
        {
            let payload = b"show\n";
            let mut written = 0u32;
            unsafe {
                let _ = WriteFile(h, Some(payload), Some(&mut written), None);
                let _ = CloseHandle(h);
            }
            return;
        }
        thread::sleep(Duration::from_millis(80));
    }
}

#[cfg(windows)]
pub fn start_named_pipe_server(tx: UnboundedSender<PlatformEvent>) {
    thread::spawn(move || {
        let wide_pipe: Vec<u16> = PIPE_NAME.encode_utf16().chain(std::iter::once(0)).collect();
        loop {
            let pipe = unsafe {
                CreateNamedPipeW(
                    PCWSTR(wide_pipe.as_ptr()),
                    PIPE_ACCESS_INBOUND,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    PIPE_UNLIMITED_INSTANCES,
                    256,
                    256,
                    0,
                    None,
                )
            };
            if pipe == INVALID_HANDLE_VALUE {
                thread::sleep(Duration::from_millis(250));
                continue;
            }

            let connected = unsafe { ConnectNamedPipe(pipe, None) };
            if connected.is_ok() {
                let mut buf = [0u8; 64];
                let mut read = 0u32;
                let ok = unsafe { ReadFile(pipe, Some(&mut buf), Some(&mut read), None) };
                if ok.is_ok() && read > 0 {
                    let msg = String::from_utf8_lossy(&buf[..read as usize]);
                    if msg.lines().any(|line| line.trim() == "show") {
                        let _ = tx.send(PlatformEvent::ShowWindow);
                    }
                }
                unsafe {
                    let _ = DisconnectNamedPipe(pipe);
                }
            }
            unsafe {
                let _ = CloseHandle(pipe);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn start_named_pipe_server(_tx: UnboundedSender<PlatformEvent>) {}

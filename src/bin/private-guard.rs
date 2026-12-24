use std::io::{self, Write};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE},
};

fn main() -> io::Result<()> {
    let id = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or(io::ErrorKind::InvalidInput)?;
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, id) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let dir = tempfile::Builder::new()
        .prefix("Bedrock-private-")
        .tempdir()?;
    let path = dir.path().to_str().ok_or(io::ErrorKind::InvalidData)?;
    writeln!(io::stdout(), "{path}")?;
    io::stdout().flush()?;
    unsafe {
        WaitForSingleObject(handle, INFINITE);
        CloseHandle(handle);
    }
    dir.close()
}

mod engine;
mod ui;
use cef::*;

#[doc = "# Safety\nOnly the matching x64 CEF bootstrap may call this entry point. Its sandbox pointer must remain valid for the duration of the call."]
#[no_mangle]
pub unsafe extern "C" fn RunWinMain(
    instance: sys::HINSTANCE,
    _cmd: *mut u16,
    _show: i32,
    sandbox: *mut u8,
    _version: *mut std::ffi::c_void,
) -> i32 {
    if sandbox.is_null() {
        return 1;
    }
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = MainArgs { instance };
    let status = execute_process(Some(&args), None, sandbox);
    if status != -1 {
        return status;
    }
    if std::env::args_os()
        .skip(1)
        .any(|s| s.to_string_lossy().starts_with('-'))
    {
        return 1;
    }
    let private = std::env::args_os().nth(1).is_some_and(|s| s == "private");
    ui::run(
        instance.0 as usize,
        private,
        engine::CefRuntime {
            args: &args,
            sandbox,
            private,
        },
    )
}

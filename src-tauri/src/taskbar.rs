use tauri::WebviewWindow;

/// Updates the native Windows taskbar progress bar (`ITaskbarList3`) on the main window.
#[cfg(windows)]
pub fn set_taskbar_progress(window: &WebviewWindow, completed: u64, total: u64, active: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList, TBPF_NOPROGRESS, TBPF_NORMAL};

    let Ok(hwnd_raw) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(hwnd_raw.0);

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(taskbar): Result<ITaskbarList3, _> =
            CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)
        else {
            return;
        };
        if taskbar.HrInit().is_err() {
            return;
        }
        if !active || total == 0 {
            let _ = taskbar.SetProgressState(hwnd, TBPF_NOPROGRESS);
        } else {
            let _ = taskbar.SetProgressState(hwnd, TBPF_NORMAL);
            let _ = taskbar.SetProgressValue(hwnd, completed, total);
        }
    }
}

#[cfg(not(windows))]
pub fn set_taskbar_progress(_window: &WebviewWindow, _completed: u64, _total: u64, _active: bool) {}

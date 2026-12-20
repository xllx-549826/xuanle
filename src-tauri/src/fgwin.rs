//! 前台窗口探测：进程名、光标位置、焦点还原、活动窗口跟踪

use windows::core::PWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
};

/// 前台窗口所属进程的 exe 文件名（小写），如 "chrome.exe"
pub fn foreground_exe() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size)
            .ok()?;
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit('\\').next().map(|s| s.to_lowercase())
    }
}

/// 是否是需要跳过的"外壳窗口"（任务栏、桌面、开始菜单等）
fn is_shell(hwnd: isize) -> bool {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(HWND(hwnd as *mut core::ffi::c_void), &mut buf) };
    if n == 0 {
        return false;
    }
    let cls = String::from_utf16_lossy(&buf[..n as usize]);
    matches!(
        cls.as_str(),
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "Progman"
            | "WorkerW"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow"
    )
}

/// 跟踪最近一个"正常"前台窗口（供粘贴时还原焦点）。
/// 当前台是任务栏/桌面/我们的窗口时保持上一次的记录。
pub fn update_last_active(last: &mut isize) {
    let cur = unsafe { GetForegroundWindow().0 as isize };
    if cur == 0 || is_shell(cur) {
        return;
    }
    if let Some(exe) = foreground_exe() {
        if exe == "xuanle.exe" {
            return;
        }
    }
    *last = cur;
}

pub fn set_foreground(hwnd: isize) -> bool {
    unsafe {
        hwnd != 0 && SetForegroundWindow(HWND(hwnd as *mut core::ffi::c_void)).as_bool()
    }
}

pub fn cursor_pos() -> Option<(i32, i32)> {
    unsafe {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt).ok().map(|_| (pt.x, pt.y))
    }
}

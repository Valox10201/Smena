//! Disposable Win32 fields for manually checking Smena without opening a real document.
#![windows_subsystem = "windows"]
use std::{mem::zeroed, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::EM_SETSEL, Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe extern "system" fn proc(w: HWND, m: u32, a: usize, b: isize) -> isize {
    if m == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(w, m, a, b)
}
fn main() {
    unsafe {
        let instance = GetModuleHandleW(null_mut());
        let class = wide("Smena.Field");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: 6 as _,
            ..zeroed()
        };
        RegisterClassW(&wc);
        let w = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Смена · тест ввода").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            100,
            150,
            540,
            310,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        for (i, (txt, style)) in [
            ("ghbdtn", 0),
            ("руддщ", 0),
            ("Ghbdtn vbh", ES_MULTILINE),
            ("ghbdtn", ES_PASSWORD),
            ("ghbdtn", ES_READONLY),
        ]
        .into_iter()
        .enumerate()
        {
            let h = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide(txt).as_ptr(),
                WS_CHILD | WS_BORDER | WS_VISIBLE | style as u32,
                16,
                15 + 46 * i as i32,
                480,
                32,
                w,
                (i + 1) as _,
                instance,
                null_mut(),
            );
            SendMessageW(h, EM_SETSEL, txt.encode_utf16().count(), -1);
        }
        ShowWindow(w, SW_SHOW);
        SetFocus(GetDlgItem(w, 1));
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

use crate::{engine::Lang, wide};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Registry::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub unsafe fn startup() -> bool {
    RegGetValueW(
        HKEY_CURRENT_USER,
        wide(RUN).as_ptr(),
        wide("Smena").as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        null_mut(),
        null_mut(),
    ) == ERROR_SUCCESS
}
pub unsafe fn set_startup(on: bool) -> Result<(), String> {
    if startup() == on {
        return Ok(());
    }
    let name = wide("Smena");
    let key = wide(RUN);
    let result = if on {
        let cmd = wide(&format!(
            "\"{}\"",
            std::env::current_exe()
                .map_err(|e| e.to_string())?
                .display()
        ));
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            cmd.as_ptr().cast(),
            (cmd.len() * 2) as u32,
        )
    } else {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
    };
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(result as i32).to_string())
    }
}

pub const TRAY: u32 = WM_APP + 1;
pub const SHOW: u32 = WM_APP + 2;
pub const BLUE: u32 = 0xce562a;
pub const GREEN: u32 = 0x746409;
pub const MUTED: u32 = 0x82705f;
pub const WHITE: u32 = 0xffffff;

pub unsafe fn font(px: i32, weight: i32) -> HFONT {
    CreateFontW(
        -px,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        wide("Segoe UI").as_ptr(),
    )
}
unsafe fn icon(label: &str, bg: u32) -> HICON {
    let size = 32;
    let screen = GetDC(null_mut());
    let dc = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, size, size);
    let old = SelectObject(dc, bitmap);
    let brush = CreateSolidBrush(bg);
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: size,
        bottom: size,
    };
    FillRect(dc, &rect, brush);
    let f = font(20, 750);
    let prev = SelectObject(dc, f);
    SetTextColor(dc, WHITE);
    SetBkMode(dc, TRANSPARENT as i32);
    DrawTextW(
        dc,
        wide(label).as_ptr(),
        -1,
        &mut rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    SelectObject(dc, prev);
    SelectObject(dc, old);
    let mask = CreateBitmap(size, size, 1, 1, [0u8; 128].as_ptr().cast());
    let h = CreateIconIndirect(&ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: bitmap,
    });
    for obj in [mask, f, brush, bitmap] {
        DeleteObject(obj);
    }
    DeleteDC(dc);
    ReleaseDC(null_mut(), screen);
    h
}
pub struct Icons(pub [HICON; 5]);
impl Icons {
    pub unsafe fn create() -> Self {
        Self([
            icon("RU", BLUE),
            icon("EN", GREEN),
            icon("··", MUTED),
            icon("RU", MUTED),
            icon("EN", MUTED),
        ])
    }
    pub fn get(&self, lang: Option<Lang>, auto: bool) -> HICON {
        self.0[match (lang, auto) {
            (Some(Lang::Ru), true) => 0,
            (Some(Lang::En), true) => 1,
            (None, _) => 2,
            (Some(Lang::Ru), false) => 3,
            _ => 4,
        }]
    }
}
impl Drop for Icons {
    fn drop(&mut self) {
        for i in self.0 {
            unsafe {
                DestroyIcon(i);
            }
        }
    }
}
fn copy_text(dst: &mut [u16], text: &str) {
    let n = dst.len() - 1;
    for (a, b) in dst[..n].iter_mut().zip(text.encode_utf16()) {
        *a = b;
    }
}
unsafe fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: hwnd,
        uID: 1,
        ..zeroed()
    }
}
pub unsafe fn notify(hwnd: HWND, icon: HICON, label: &str, add: bool) -> bool {
    let mut d = data(hwnd);
    d.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    d.uCallbackMessage = TRAY;
    d.hIcon = icon;
    copy_text(&mut d.szTip, label);
    Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &d) != 0
}
pub unsafe fn balloon(hwnd: HWND, msg: &str) {
    let mut d = data(hwnd);
    d.uFlags = NIF_INFO;
    copy_text(&mut d.szInfoTitle, "Смена");
    copy_text(&mut d.szInfo, msg);
    Shell_NotifyIconW(NIM_MODIFY, &d);
}
pub unsafe fn remove(hwnd: HWND) {
    Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
}

pub unsafe fn menu(hwnd: HWND, auto: bool, expand: bool, paused: bool) {
    let menu = CreatePopupMenu();
    for (id, name, check) in [
        (1, "Настройки…", false),
        (
            5,
            if paused {
                "Возобновить работу"
            } else {
                "Приостановить работу"
            },
            false,
        ),
        (0, "", false),
        (2, "Автопереключение", auto),
        (3, "Автозамена", expand),
        (0, "", false),
        (4, "Выход", false),
    ] {
        let flags = if id == 0 {
            MF_SEPARATOR
        } else if check {
            MF_CHECKED
        } else {
            MF_STRING
        };
        AppendMenuW(menu, flags, id, wide(name).as_ptr());
    }
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
        p.x,
        p.y,
        0,
        hwnd,
        null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
}

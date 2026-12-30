#![cfg_attr(not(test), windows_subsystem = "windows")]
mod config;
mod dictionary;
mod engine;
mod input;
mod shell;
mod ui;
use config::Config;
use engine::Lang;
use shell::*;
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    ptr::null_mut,
    sync::{Arc, RwLock},
};
use ui::Ui;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, HiDpi::*, WindowsAndMessaging::*},
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const CLASS: &str = "Smena.Desktop.1";
struct App {
    cfg: input::Settings,
    ui: Ui,
    icons: Icons,
    taskbar: u32,
    floating: HWND,

    added: Cell<bool>,
    hooks: RefCell<Option<input::Hooks>>,
}
unsafe fn alert(w: HWND, msg: &str) {
    MessageBoxW(
        w,
        wide(msg).as_ptr(),
        wide("Смена").as_ptr(),
        MB_ICONWARNING | MB_OK,
    );
}
impl App {
    unsafe fn show(&self, w: HWND) {
        if IsWindowVisible(w) == 0 {
            self.ui.load(w, &self.cfg.read().unwrap().clone());
        }
        ShowWindow(w, SW_RESTORE);
        SetForegroundWindow(w);
    }
    unsafe fn indicator(&self, lang: Lang) {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let mut mon = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..zeroed()
        };
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mon);
        let (x, y) = (
            mon.rcWork.right - self.ui.px(99),
            mon.rcWork.bottom - self.ui.px(73),
        );
        SetWindowTextW(self.floating, wide(lang.label()).as_ptr());
        SetWindowPos(
            self.floating,
            HWND_TOPMOST,
            x,
            y,
            self.ui.px(76),
            self.ui.px(50),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    unsafe fn refresh(&self, w: HWND, force: bool) {
        let lang = input::current();
        let changed = self.ui.lang.replace(lang) != lang;
        if !changed && !force && self.added.get() {
            return;
        }
        let cfg = self.cfg.read().unwrap().clone();
        let paused = self.hooks.borrow().is_none();
        if !cfg.floating || paused {
            ShowWindow(self.floating, SW_HIDE);
        }
        if changed {
            InvalidateRect(w, null_mut(), 0);
            if cfg.floating && !force && !paused {
                if let Some(l) = lang {
                    self.indicator(l);
                    SetTimer(w, 2, 1100, None);
                }
            }
        }
        let label = format!(
            "Смена · {} · Автопереключение {}",
            lang.map_or("—", Lang::label),
            if cfg.auto {
                "включено"
            } else {
                "выключено"
            }
        );
        let (icon, label) = if paused {
            (self.icons.0[2], "Смена · Работа приостановлена")
        } else {
            (self.icons.get(lang, cfg.auto), label.as_str())
        };
        self.added.set(notify(w, icon, label, !self.added.get()));
    }
    unsafe fn apply(&self, w: HWND, c: Config, start: Option<bool>) -> Result<(), String> {
        c.validate()?;
        let old = self.cfg.read().unwrap().clone();
        let old_start = startup();
        let result = (|| {
            if self.hooks.borrow().is_some() && old.keys != c.keys {
                input::register(w, &c)?;
            }
            if let Some(on) = start {
                set_startup(on)?;
            }
            c.save()
        })();
        if let Err(e) = result {
            if self.hooks.borrow().is_some() && old.keys != c.keys {
                let _ = input::register(w, &old);
            }
            if start.is_some() {
                let _ = set_startup(old_start);
            }
            return Err(e);
        }
        input::update(&c);
        *self.cfg.write().unwrap() = c;
        self.refresh(w, true);
        Ok(())
    }
    unsafe fn command(&self, w: HWND, id: usize) {
        match id {
            1 => self.show(w),
            2 | 3 => {
                let mut cfg = self.cfg.read().unwrap().clone();
                let idx = if id == 2 {
                    cfg.auto = !cfg.auto;
                    0
                } else {
                    cfg.expand = !cfg.expand;
                    2
                };
                let mut options = self.ui.options.get();
                options[idx] = if id == 2 { cfg.auto } else { cfg.expand };
                if let Err(e) = self.apply(w, cfg, None) {
                    alert(w, &e);
                } else {
                    self.ui.options.set(options);
                    InvalidateRect(GetDlgItem(w, 20 + idx as i32), null_mut(), 0);
                }
            }
            4 => {
                DestroyWindow(w);
            }
            5 => {
                let cfg = self.cfg.read().unwrap().clone();
                let paused = self.hooks.borrow().is_none();
                if paused {
                    match input::hooks() {
                        Ok(h) => {
                            *self.hooks.borrow_mut() = Some(h);
                            if let Err(e) = input::register(w, &cfg) {
                                alert(w, &e);
                            }
                        }
                        Err(e) => alert(w, &e),
                    }
                } else {
                    self.hooks.borrow_mut().take();
                    for i in 0..6 {
                        windows_sys::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey(w, i);
                    }
                }
                input::update(&cfg);
                self.refresh(w, true);
            }
            10..=14 => self.ui.open_page(w, id - 10),
            20..=26 => {
                let mut flags = self.ui.options.get();
                flags[id - 20] = !flags[id - 20];
                self.ui.options.set(flags);
                InvalidateRect(GetDlgItem(w, id as i32), null_mut(), 0);
            }
            60 => match self.apply(w, self.ui.collect(w), Some(self.ui.options.get()[6])) {
                Ok(()) => {
                    ShowWindow(w, SW_HIDE);
                }
                Err(e) => alert(w, &e),
            },
            61 => {
                ShowWindow(w, SW_HIDE);
            }
            62 => self.ui.set_keys(w, &Config::default()),
            63..=66 => {
                ui::set(w, 54, &self.ui.preview(w, id));
                InvalidateRect(w, null_mut(), 0);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn proc(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(w, GWLP_USERDATA) as *const App;
    if ptr.is_null() {
        return DefWindowProcW(w, msg, wp, lp);
    }
    let app = &*ptr;
    match msg{
        x if x==app.taskbar=>{app.added.set(false);app.refresh(w,true);}
        WM_PAINT=>app.ui.paint(w),
        WM_ERASEBKGND=>return 1,
        WM_DRAWITEM=>{if wp!=0{app.ui.button(&*(lp as *const DRAWITEMSTRUCT));return 1;}}
        WM_COMMAND if wp>>16==0=>app.command(w,wp & 0xffff),
        WM_COMMAND if wp & 0xffff == 53 && wp>>16==EN_CHANGE as usize=>ui::set(w,54,""),
        WM_HOTKEY if wp==input::TOGGLE=>app.command(w,2),
        WM_HOTKEY=>input::hotkey(wp),
        WM_TIMER if wp==1=>app.refresh(w,false),
        WM_TIMER if wp==2=>{KillTimer(w,2);ShowWindow(app.floating,SW_HIDE);}

        WM_CLOSE=>{ShowWindow(w,SW_HIDE);}
        WM_DESTROY=>{remove(w);PostQuitMessage(0);}
        SHOW=>app.show(w),
        TRAY=>match lp as u32 {
            WM_LBUTTONUP=>app.show(w),
            WM_RBUTTONUP|WM_CONTEXTMENU=>{
                let cfg=app.cfg.read().unwrap().clone();
                let paused=app.hooks.borrow().is_none(); menu(w,cfg.auto,cfg.expand,paused);
            }
            _=>{}
        }
        input::FAILED=>balloon(w,"Нет доступного текста. Проверьте выделение, раскладку и исключения. Поле должно поддерживать Windows UI Automation."),
        _=>return DefWindowProcW(w,msg,wp,lp),
    }
    0
}

unsafe fn run() -> Result<(), String> {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
    let class = wide(CLASS);
    let existing = FindWindowW(class.as_ptr(), null_mut());
    if !existing.is_null() {
        PostMessageW(existing, SHOW, 0, 0);
        return Ok(());
    }
    let cfg =
        Config::load().map_err(|e| format!("Проверьте %APPDATA%\\Smena\\settings.json\n{e}"))?;
    let icons = Icons::create();
    let instance = GetModuleHandleW(null_mut());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: icons.0[0],
        ..zeroed()
    };
    if RegisterClassW(&wc) == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let mut area: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
    let dpi = (GetDpiForSystem() as i32)
        .min((area.bottom - area.top - 55) * 96 / ui::HEIGHT)
        .min((area.right - area.left - 25) * 96 / ui::WIDTH)
        .max(72);
    let ui = Ui::new(dpi);
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let mut rect = ui.rect(0, 0, ui::WIDTH, ui::HEIGHT);
    AdjustWindowRectExForDpi(&mut rect, style, 0, 0, GetDpiForSystem());
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let w = CreateWindowExW(
        0,
        class.as_ptr(),
        wide("Смена — Настройки").as_ptr(),
        style,
        (area.left + area.right - width) / 2,
        (area.top + area.bottom - height) / 2,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        null_mut(),
    );
    if w.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let floating = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
        wide("STATIC").as_ptr(),
        null_mut(),
        WS_POPUP | WS_BORDER | 0x201,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        null_mut(),
    );
    let big = font(ui.px(25), 700);
    SendMessageW(floating, WM_SETFONT, big as usize, 0);
    let app = Box::new(App {
        cfg: Arc::new(RwLock::new(cfg.clone())),
        ui,
        icons,
        taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        floating,
        added: Cell::new(false),
        hooks: RefCell::new(None),
    });
    SetWindowLongPtrW(w, GWLP_USERDATA, &*app as *const App as isize);
    app.ui.init(w);
    *app.hooks.borrow_mut() = Some(input::start(w, app.cfg.clone())?);
    input::update(&cfg);
    app.refresh(w, true);
    SetTimer(w, 1, 300, None);
    if let Err(e) = input::register(w, &cfg) {
        app.show(w);
        alert(w, &e);
    }
    if std::env::args().any(|s| s == "--settings") || !app.added.get() {
        app.show(w);
    }
    let mut m: MSG = zeroed();
    while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
        if m.message == WM_KEYDOWN && m.wParam == 27 && IsChild(w, m.hwnd) != 0 {
            ShowWindow(w, SW_HIDE);
            continue;
        }
        if m.message == WM_KEYDOWN && m.wParam == 9 && IsDialogMessageW(w, &m) != 0 {
            continue;
        }
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    DestroyWindow(floating);
    DeleteObject(big);
    Ok(())
}
fn main() {
    unsafe {
        if let Err(e) = run() {
            alert(null_mut(), &e);
        }
    }
}

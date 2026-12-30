use crate::{
    config::{parse_key, Config},
    engine::{self, Action, Change, Lang},
};
use std::{
    mem::size_of,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        mpsc::{sync_channel, SyncSender},
        Arc, OnceLock, RwLock,
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{System::Com::*, UI::Accessibility::*};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::Debug::MessageBeep, LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

static SERIAL: AtomicU64 = AtomicU64::new(0);
static AUTO: AtomicBool = AtomicBool::new(false);
static CHANNEL: OnceLock<SyncSender<Job>> = OnceLock::new();
pub type Settings = Arc<RwLock<Config>>;
pub const FAILED: u32 = WM_APP + 8;
pub const TOGGLE: usize = 4;

#[derive(Clone, Copy)]
struct Job {
    window: usize,
    serial: u64,
    action: Action,
    at: Instant,
}
impl Job {
    unsafe fn valid(&self) -> bool {
        self.at.elapsed()
            < Duration::from_millis(if self.action == Action::Auto {
                350
            } else {
                1600
            })
            && self.window != 0
            && self.window == GetForegroundWindow() as usize
            && SERIAL.load(SeqCst) == self.serial
    }
}
pub fn update(cfg: &Config) {
    SERIAL.fetch_add(1, SeqCst);
    AUTO.store(cfg.auto || cfg.expand, SeqCst);
}
pub unsafe fn submit(action: Action) {
    if let Some(tx) = CHANNEL.get() {
        let _ = tx.try_send(Job {
            window: GetForegroundWindow() as usize,
            serial: SERIAL.load(SeqCst),
            action,
            at: Instant::now(),
        });
    }
}
pub unsafe fn hotkey(id: usize) {
    if let Some(action) = [
        Action::Word,
        Action::Selection,
        Action::Case,
        Action::Translit,
        Action::Auto,
        Action::Switch,
    ]
    .get(id)
    {
        submit(*action);
    }
}

// Never translate letter keys. An intervening key or click invalidates pending work.
unsafe extern "system" fn keyboard(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n == HC_ACTION as i32 && matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
        let data = &*(l as *const KBDLLHOOKSTRUCT);
        if data.dwExtraInfo != MARKER {
            SERIAL.fetch_add(1, SeqCst);
            if data.vkCode == VK_SPACE as u32
                && data.flags & LLKHF_INJECTED == 0
                && AUTO.load(SeqCst)
                && !modifiers()
            {
                submit(Action::Auto);
            }
        }
    }
    CallNextHookEx(null_mut(), n, w, l)
}
unsafe extern "system" fn mouse(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n == HC_ACTION as i32
        && matches!(
            w as u32,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL
        )
    {
        SERIAL.fetch_add(1, SeqCst);
    }
    CallNextHookEx(null_mut(), n, w, l)
}
unsafe fn modifiers() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON]
        .iter()
        .any(|k| GetAsyncKeyState(*k as i32) < 0)
}

pub unsafe fn register(hwnd: HWND, cfg: &Config) -> Result<(), String> {
    for i in 0..6 {
        UnregisterHotKey(hwnd, i);
    }
    let mut failed = vec![];
    for (i, key) in cfg.keys.iter().enumerate() {
        if let Some((mods, vk)) = parse_key(key)? {
            if RegisterHotKey(hwnd, i as i32, mods, vk) == 0 {
                failed.push(key.as_str());
            }
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Сочетания заняты или недоступны в Windows — {}. Измените их в настройках.",
            failed.join(", ")
        ))
    }
}

pub struct Hooks(HHOOK, HHOOK);
impl Drop for Hooks {
    fn drop(&mut self) {
        unsafe {
            UnhookWindowsHookEx(self.0);
            UnhookWindowsHookEx(self.1);
        }
    }
}
pub unsafe fn start(hwnd: HWND, cfg: Settings) -> Result<Hooks, String> {
    let (tx, rx) = sync_channel::<Job>(4);
    let (ready, check) = sync_channel(1);
    let owner = hwnd as usize;
    thread::spawn(move || {
        let Some(uia) = automation() else {
            return;
        };
        let _ = ready.send(());
        let mut undo = None;
        loop {
            match rx.recv_timeout(Duration::from_secs(12)) {
                Ok(job) => {
                    let cfg = cfg.read().unwrap().clone();
                    if execute(&uia, &cfg, job, &mut undo).is_none()
                        && job.action != Action::Auto
                        && job.valid()
                    {
                        PostMessageW(owner as HWND, FAILED, 0, 0);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => undo = None,
                Err(_) => break,
            }
        }
    });
    check
        .recv_timeout(Duration::from_secs(5))
        .map_err(|_| "Не удалось запустить Windows UI Automation")?;
    CHANNEL.set(tx).map_err(|_| "Сервис уже запущен")?;
    hooks()
}
pub unsafe fn hooks() -> Result<Hooks, String> {
    let module = GetModuleHandleW(null_mut());
    let hooks = Hooks(
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0),
        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0),
    );
    if hooks.0.is_null() || hooks.1.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(hooks)
}

unsafe fn automation() -> Option<IUIAutomation> {
    CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
    CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()
}
fn lang(h: HKL) -> Option<Lang> {
    match h as usize & 0xffff {
        0x419 => Some(Lang::Ru),
        0x409 => Some(Lang::En),
        _ => None,
    }
}
pub unsafe fn current() -> Option<Lang> {
    let w = GetForegroundWindow();
    if w.is_null() {
        return None;
    }
    lang(GetKeyboardLayout(GetWindowThreadProcessId(w, null_mut())))
}
unsafe fn request(w: HWND, target: Lang) -> bool {
    let mut list = [null_mut(); 32];
    let count = GetKeyboardLayoutList(list.len() as i32, list.as_mut_ptr());
    if let Some(layout) = list[..count as usize]
        .iter()
        .find(|&&l| lang(l) == Some(target))
    {
        return PostMessageW(w, WM_INPUTLANGCHANGEREQUEST, 0, *layout as isize) != 0;
    }
    false
}
unsafe fn allowed(w: HWND, cfg: &Config) -> Option<HWND> {
    let mut pid = 0;
    let tid = GetWindowThreadProcessId(w, &mut pid);
    if pid == std::process::id() || tid == 0 {
        return None;
    }
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as _,
        ..std::mem::zeroed()
    };
    if GetGUIThreadInfo(tid, &mut info) == 0
        || info.hwndFocus.is_null()
        || info.flags & (GUI_INMENUMODE | GUI_INMOVESIZE) != 0
    {
        return None;
    }
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if p.is_null() {
        return None;
    }
    let mut buf = [0; 2048];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(p);
    if ok == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    let n = GetWindowTextW(w, buf.as_mut_ptr(), buf.len() as i32);
    let title = String::from_utf16_lossy(&buf[..n as usize]);
    if cfg.excluded(path.rsplit('\\').next()?, &title) {
        return None;
    }
    Some(info.hwndFocus)
}

unsafe fn readable(el: &IUIAutomationElement) -> Option<IUIAutomationTextPattern> {
    if el.CurrentIsPassword().ok()?.as_bool()
        || !el.CurrentIsEnabled().ok()?.as_bool()
        || !el.CurrentHasKeyboardFocus().ok()?.as_bool()
    {
        return None;
    }
    let ty = el.CurrentControlType().ok()?;
    if ty != UIA_EditControlTypeId
        && ty != UIA_DocumentControlTypeId
        && ty != UIA_ComboBoxControlTypeId
    {
        return None;
    }
    if let Ok(value) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
        if value.CurrentIsReadOnly().ok()?.as_bool() {
            return None;
        }
    }
    el.GetCurrentPatternAs(UIA_TextPatternId).ok()
}

unsafe fn fragment(
    p: &IUIAutomationTextPattern,
    action: Action,
    limit: i32,
) -> Option<(String, bool)> {
    let list = p.GetSelection().ok()?;
    if list.Length().ok()? != 1 {
        return None;
    }
    let range = list.GetElement(0).ok()?;
    let start = TextPatternRangeEndpoint_Start;
    let selected = range
        .CompareEndpoints(start, &range, TextPatternRangeEndpoint_End)
        .ok()?
        != 0;
    if selected && action == Action::Auto || !selected && action == Action::Selection {
        return None;
    }
    if let Ok(v) = range.GetAttributeValue(UIA_IsReadOnlyAttributeId) {
        if bool::try_from(&v) == Ok(true) {
            return None;
        }
    }
    let max = if selected { 2048 } else { limit };
    if !selected {
        range
            .MoveEndpointByUnit(start, TextUnit_Character, -max)
            .ok()?;
    }
    let text = range.GetText(max + 1).ok()?;
    if text.is_empty() || text.len() > max as usize {
        return None;
    }
    let s = String::from_utf16(text.as_wide()).ok()?;
    if selected && s.contains(char::is_control) {
        return None;
    }
    Some((s, selected))
}

const MARKER: usize = 0x534D4E41;
fn events(n: usize, text: &str) -> Vec<INPUT> {
    let mut inputs = Vec::with_capacity((n + text.len()) * 2);
    let mut push = |vk, scan, flags| {
        for up in [0, KEYEVENTF_KEYUP] {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: scan,
                        dwFlags: flags | up,
                        time: 0,
                        dwExtraInfo: MARKER,
                    },
                },
            });
        }
    };
    for _ in 0..n {
        push(VK_BACK, 0, 0);
    }
    for unit in text.encode_utf16() {
        push(0, unit, KEYEVENTF_UNICODE);
    }
    inputs
}
#[test]
fn unicode_input_pairs() {
    let keys = events(2, "Я🦀");
    assert_eq!(keys.len(), 10);
    unsafe {
        assert_eq!(keys[0].Anonymous.ki.wVk, VK_BACK);
        assert_eq!(keys[4].Anonymous.ki.wScan, 'Я' as u16);
        for pair in keys.chunks_exact(2) {
            assert_eq!(pair[0].Anonymous.ki.dwExtraInfo, MARKER);
            assert_eq!(
                pair[0].Anonymous.ki.dwFlags | KEYEVENTF_KEYUP,
                pair[1].Anonymous.ki.dwFlags
            );
        }
    }
}
struct Undo {
    window: usize,
    element: IUIAutomationElement,
    at: Instant,
    change: Change,
}

unsafe fn execute(
    uia: &IUIAutomation,
    cfg: &Config,
    job: Job,
    undo: &mut Option<Undo>,
) -> Option<()> {
    if !job.valid() {
        return None;
    }
    let w = job.window as HWND;
    let focus = allowed(w, cfg)?;
    let from = current()?;
    if job.action == Action::Switch {
        return (job.valid() && request(focus, from.other())).then_some(());
    }
    if job.action == Action::Auto {
        thread::sleep(Duration::from_millis(12));
    }
    while modifiers() {
        if !job.valid() || job.action == Action::Auto {
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    }
    if !job.valid() {
        return None;
    }
    let el = uia.GetFocusedElement().ok()?;
    let pattern = readable(&el)?;
    let previous = undo.take().filter(|u| {
        job.action == Action::Word
            && job.window == u.window
            && u.at.elapsed() < Duration::from_secs(12)
            && uia
                .CompareElements(&el, &u.element)
                .is_ok_and(|v| v.as_bool())
    });
    let limit = previous.as_ref().map_or(56, |u| {
        56.max(u.change.old.encode_utf16().count() as i32 + 1)
    });
    let (text, selected) = fragment(&pattern, job.action, limit)?;
    let change = previous
        .filter(|u| {
            !selected
                && text
                    .strip_suffix(&u.change.old)
                    .is_some_and(|p| p.is_empty() || p.ends_with(char::is_whitespace))
        })
        .map(|u| u.change)
        .or_else(|| engine::change(&text, selected, job.action, cfg))?;
    let n = if selected {
        0
    } else {
        change.old.chars().count()
    };
    let inputs = events(n, &change.new);
    if !job.valid()
        || !uia
            .CompareElements(&el, &uia.GetFocusedElement().ok()?)
            .ok()?
            .as_bool()
        || el.CurrentIsPassword().ok()?.as_bool()
        || fragment(&pattern, job.action, limit)? != (text, selected)
        || modifiers()
        || !job.valid()
        || current() != Some(from)
    {
        return None;
    }
    if SendInput(
        inputs.len() as u32,
        inputs.as_ptr(),
        size_of::<INPUT>() as i32,
    ) != inputs.len() as u32
    {
        return None;
    }
    if let Some(target) = change.target {
        if cfg.switch && target != from && GetForegroundWindow() == w {
            request(focus, target);
        }
    }
    if job.action == Action::Auto
        && change.new.chars().all(|c| {
            c.is_ascii_graphic() || matches!(c,'а'..='я'|'А'..='Я'|'ё'|'Ё'|' '|'№'|'…'|'»'|'\u{a0}')
        })
    {
        *undo = Some(Undo {
            window: job.window,
            element: el,
            at: Instant::now(),
            change: Change {
                old: change.new,
                new: change.old,
                target: change.target.map(|_| from),
            },
        });
    }
    if cfg.sound {
        MessageBeep(MB_OK);
    }
    Some(())
}

use crate::{
    config::Config,
    engine::{self, Action, Lang},
    shell::*,
    wide,
};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::*, WindowsAndMessaging::*},
};
pub const WIDTH: i32 = 788;
pub const HEIGHT: i32 = 548;
const INK: u32 = 0x38261b;
const LIGHT: u32 = 0xfbf7f5;
const BORDER: u32 = 0xf1e9e0;
const ACTIVE: u32 = 0xffebdf;
const SOFT: u32 = 0xf6f1ec;
const TABS: [&str; 5] = [
    "Основные",
    "Горячие клавиши",
    "Автозамена",
    "Исключения",
    "Проверка",
];
const ROWS: [(&str, &str); 7] = [
    ("Автопереключение", "Проверять слово после пробела"),
    (
        "Менять язык ввода",
        "Переключать раскладку вместе с исправлением",
    ),
    ("Автозамена", "Раскрывать сокращения из вашего списка"),
    (
        "Исправлять случайный Caps Lock",
        "Менять «пРИВЕТ» на «Привет» в знакомых словах",
    ),
    (
        "Звуковой сигнал",
        "Воспроизводить системный звук при исправлении",
    ),
    (
        "Индикатор языка",
        "Показывать RU или EN при смене раскладки",
    ),
    (
        "Запуск вместе с Windows",
        "Запускать в трее при входе в систему",
    ),
];
const ACTIONS: [&str; 6] = [
    "Исправить слово или отменить замену",
    "Сменить раскладку выделения",
    "Инвертировать регистр",
    "Транслитерировать текст",
    "Включить или отключить автопереключение",
    "Сменить язык ввода RU / EN",
];
pub struct Ui {
    dpi: i32,
    fonts: [HFONT; 5],
    pub page: Cell<usize>,
    pub options: Cell<[bool; 7]>,
    pub lang: Cell<Option<Lang>>,
}
impl Drop for Ui {
    fn drop(&mut self) {
        for f in self.fonts {
            unsafe {
                DeleteObject(f);
            }
        }
    }
}
pub unsafe fn get(w: HWND, id: i32) -> String {
    let h = GetDlgItem(w, id);
    let mut buf = vec![0; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..n as usize])
}
pub unsafe fn set(w: HWND, id: i32, s: &str) {
    let value = s.replace("\r\n", "\n").replace('\n', "\r\n");
    SetDlgItemTextW(w, id, wide(&value).as_ptr());
}
unsafe fn fill(dc: HDC, r: RECT, color: u32) {
    let b = CreateSolidBrush(color);
    FillRect(dc, &r, b);
    DeleteObject(b);
}
unsafe fn rounded(dc: HDC, r: RECT, radius: i32, color: u32) {
    let b = CreateSolidBrush(color);
    let prev = SelectObject(dc, b);
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    RoundRect(
        dc,
        r.left,
        r.top,
        r.right + 1,
        r.bottom + 1,
        radius * 2,
        radius * 2,
    );
    SelectObject(dc, prev);
    SelectObject(dc, pen);
    DeleteObject(b);
}

impl Ui {
    pub unsafe fn new(dpi: i32) -> Self {
        Self {
            dpi,
            fonts: [(14, 400), (16, 400), (16, 600), (25, 650), (19, 650)]
                .map(|(px, w)| font((px * dpi + 48) / 96, w)),
            page: Cell::new(0),
            options: Cell::new([false; 7]),
            lang: Cell::new(None),
        }
    }
    pub fn px(&self, x: i32) -> i32 {
        (x * self.dpi + 48) / 96
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + w),
            bottom: self.px(y + h),
        }
    }
    unsafe fn text(&self, dc: HDC, mut r: RECT, s: &str, f: usize, color: u32, align: u32) {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        let old = SelectObject(dc, self.fonts[f]);
        DrawTextW(
            dc,
            wide(s).as_ptr(),
            -1,
            &mut r,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | align,
        );
        SelectObject(dc, old);
    }
    pub unsafe fn init(&self, w: HWND) {
        let add = |id: i32, title: &str, x, y, width, height, multi: bool| {
            let edit = (40..=55).contains(&id);
            let class = if edit { "EDIT" } else { "BUTTON" };
            let extra = if edit {
                WS_BORDER
                    | if multi {
                        WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32
                    } else {
                        ES_AUTOHSCROLL as u32
                    }
            } else {
                BS_OWNERDRAW as u32
            };
            let child = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(title).as_ptr(),
                WS_TABSTOP | WS_CHILD | extra,
                self.px(x),
                self.px(y),
                self.px(width),
                self.px(height),
                w,
                id as usize as HMENU,
                null_mut(),
                null_mut(),
            );
            SendMessageW(child, WM_SETFONT, self.fonts[1] as usize, 0);
            if edit {
                SendMessageW(child, EM_SETMARGINS, 3, (self.px(7) * 65537) as isize);
                SendMessageW(child, EM_SETLIMITTEXT, if multi { 65536 } else { 256 }, 0);
            }
        };
        for (i, name) in TABS.iter().enumerate() {
            add(10 + i as i32, name, 14, 97 + i as i32 * 46, 176, 40, false);
        }
        for (i, row) in ROWS.iter().enumerate() {
            add(
                20 + i as i32,
                row.0,
                236,
                90 + i as i32 * 53,
                518,
                53,
                false,
            );
        }
        for i in 0..6 {
            add(40 + i, "", 594, 105 + i * 51, 157, 27, false);
        }
        add(50, "", 236, 140, 518, 294, true);
        add(51, "", 236, 141, 518, 86, true);
        add(52, "", 236, 301, 518, 136, true);
        add(53, "", 236, 141, 518, 30, false);
        add(54, "", 236, 296, 518, 32, false);
        for id in [53, 54] {
            SendMessageW(
                GetDlgItem(w, id),
                EM_SETLIMITTEXT,
                if id == 53 { 2048 } else { 8192 },
                0,
            );
        }
        SendMessageW(GetDlgItem(w, 54), EM_SETREADONLY, 1, 0);
        add(66, "Инвертировать регистр", 236, 349, 218, 35, false);
        add(60, "Сохранить", 612, 487, 142, 40, false);
        add(61, "Отмена", 492, 487, 108, 40, false);
        add(62, "По умолчанию", 236, 416, 143, 34, false);
        add(63, "Проверить слово", 236, 192, 168, 38, false);
        add(64, "Сменить раскладку", 416, 192, 184, 38, false);
        add(65, "Транслит", 612, 192, 142, 38, false);
        self.open_page(w, 0);
    }
    pub unsafe fn open_page(&self, w: HWND, page: usize) {
        self.page.set(page);
        for id in (10..15)
            .chain(20..27)
            .chain(40..46)
            .chain(50..55)
            .chain(60..67)
        {
            let active = match id {
                20..=26 => page == 0,
                40..=45 | 62 => page == 1,
                50 => page == 2,
                51 | 52 => page == 3,
                53 | 54 | 63..=66 => page == 4,
                _ => true,
            };
            let h = GetDlgItem(w, id);
            ShowWindow(h, if active { SW_SHOWNA } else { SW_HIDE });
            if active {
                InvalidateRect(h, null_mut(), 0);
            }
        }
        InvalidateRect(w, null_mut(), 0);
    }
    pub unsafe fn load(&self, w: HWND, cfg: &Config) {
        self.options.set([
            cfg.auto,
            cfg.switch,
            cfg.expand,
            cfg.caps,
            cfg.sound,
            cfg.floating,
            startup(),
        ]);
        self.set_keys(w, cfg);
        set(w, 50, &cfg.snippets);
        set(w, 51, &cfg.exceptions);
        set(w, 52, &cfg.apps);
        set(w, 53, "ghbdtn");
        set(w, 54, "");
        self.open_page(w, self.page.get());
    }
    pub unsafe fn set_keys(&self, w: HWND, cfg: &Config) {
        for (i, key) in cfg.keys.iter().enumerate() {
            set(w, 40 + i as i32, key);
        }
    }
    pub unsafe fn collect(&self, w: HWND) -> Config {
        let [auto, switch, expand, caps, sound, floating, _] = self.options.get();
        Config {
            auto,
            switch,
            expand,
            caps,
            sound,
            floating,
            keys: std::array::from_fn(|i| get(w, 40 + i as i32)),
            snippets: get(w, 50),
            exceptions: get(w, 51),
            apps: get(w, 52),
        }
    }
    pub unsafe fn button(&self, b: &DRAWITEMSTRUCT) {
        let (dc, r, id) = (b.hDC, b.rcItem, b.CtlID as usize);
        let pressed = b.itemState & ODS_SELECTED != 0;
        let side = id < 20;
        fill(dc, r, if side { LIGHT } else { WHITE });
        if (20..27).contains(&id) {
            let i = id - 20;
            let on = self.options.get()[i];
            self.text(dc, self.rect(0, 3, 453, 23), ROWS[i].0, 2, INK, 0);
            self.text(dc, self.rect(0, 25, 458, 22), ROWS[i].1, 0, MUTED, 0);
            rounded(
                dc,
                self.rect(474, 14, 44, 24),
                self.px(12),
                if on { BLUE } else { 0xc4b6aa },
            );
            rounded(
                dc,
                self.rect(if on { 497 } else { 477 }, 17, 18, 18),
                self.px(9),
                WHITE,
            );
            if i < 6 {
                fill(dc, self.rect(0, 52, 518, 1), BORDER);
            }
        } else {
            let primary = id == 60 || id == 63;
            let active = id == 10 + self.page.get();
            let bg = if pressed {
                0xe4d0bb
            } else if active {
                ACTIVE
            } else if side {
                LIGHT
            } else if primary {
                BLUE
            } else {
                SOFT
            };
            rounded(dc, r, self.px(8), bg);
            let mut label = r;
            if side {
                label.left += self.px(14);
            }
            let color = if pressed {
                INK
            } else if active {
                BLUE
            } else if primary {
                WHITE
            } else {
                INK
            };
            self.text(
                dc,
                label,
                &get(GetParent(b.hwndItem), id as i32),
                if active || primary { 2 } else { 1 },
                color,
                if side { DT_LEFT } else { DT_CENTER },
            );
        }
        if b.itemState & ODS_FOCUS != 0 && b.itemState & ODS_NOFOCUSRECT == 0 {
            let mut inner = r;
            InflateRect(&mut inner, -3, -3);
            DrawFocusRect(dc, &inner);
        }
    }
    pub unsafe fn paint(&self, w: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let target = BeginPaint(w, &mut ps);
        let dc = CreateCompatibleDC(target);
        let (width, height) = (self.px(WIDTH), self.px(HEIGHT));
        let bitmap = CreateCompatibleBitmap(target, width, height);
        let old = SelectObject(dc, bitmap);
        fill(dc, self.rect(0, 0, WIDTH, HEIGHT), WHITE);
        fill(dc, self.rect(0, 0, 204, HEIGHT), LIGHT);
        fill(dc, self.rect(204, 0, 1, HEIGHT), BORDER);
        let t = |x, y, width, h, s: &str, idx, color| {
            self.text(dc, self.rect(x, y, width, h), s, idx, color, 0)
        };
        let sub = |y, s: &str| t(236, y, 522, 23, s, 0, MUTED);
        let heading = |y, s: &str| t(236, y, 520, 26, s, 2, INK);
        rounded(dc, self.rect(25, 29, 40, 40), self.px(11), BLUE);
        for (y, dir) in [(44, 1), (54, -1)] {
            fill(dc, self.rect(34, y, 22, 2), WHITE);
            for i in 0..6 {
                fill(
                    dc,
                    self.rect(if dir == 1 { 54 - i } else { 34 + i }, y - dir * i, 2, 2),
                    WHITE,
                );
            }
        }
        t(76, 28, 120, 40, "Смена", 3, INK);
        let lang = self.lang.get();
        let badge = self.rect(25, 455, 42, 28);
        rounded(
            dc,
            badge,
            self.px(7),
            if lang == Some(Lang::En) { GREEN } else { BLUE },
        );
        self.text(
            dc,
            badge,
            lang.map_or("—", Lang::label),
            2,
            WHITE,
            DT_CENTER,
        );
        t(76, 456, 126, 26, "Раскладка", 0, INK);
        t(25, 499, 170, 22, "Локально  ·  v0.1.0", 0, MUTED);
        let page = self.page.get();
        t(236, 20, 518, 39, TABS[page], 3, INK);
        sub(
            57,
            [
                "Русская и английская раскладки · ЙЦУКЕН и QWERTY",
                "Введите сочетания через +. Оставьте поле пустым для отключения.",
                "Одно правило на строку. Сокращения срабатывают после пробела.",
                "Эти слова и приложения останутся без автоматических исправлений.",
                "Попробуйте новые правила до сохранения настроек.",
            ][page],
        );
        match page {
            1 => {
                for (i, name) in ACTIONS.iter().enumerate() {
                    t(236, 103 + i as i32 * 51, 354, 29, name, 1, INK);
                }
                t(
                    394,
                    414,
                    361,
                    38,
                    "Например, Ctrl+Alt+J, F8 или Shift+Insert",
                    0,
                    MUTED,
                );
            }
            2 => heading(105, "Сокращение=текст для вставки"),
            3 => {
                heading(105, "Слова через пробел или с новой строки");
                heading(243, "Программы и окна");
                sub(
                    268,
                    "Укажите имя файла или часть заголовка со звёздочкой, например *Банк.",
                );
            }
            4 => {
                heading(105, "Слово или фраза");
                heading(259, "Результат");
                t(
                    470,
                    349,
                    289,
                    35,
                    "Выделите результат и нажмите Ctrl+C",
                    0,
                    MUTED,
                );
                sub(
                    391,
                    "«Проверить слово» имитирует пробел. Другие кнопки работают с фразой.",
                );
                sub(
                    419,
                    &format!(
                        "Слов в базовом словаре — {}. Интернет не требуется.",
                        env!("WORD_COUNT")
                    ),
                );
            }
            _ => {}
        }
        fill(dc, self.rect(205, 467, 583, 1), BORDER);
        t(236, 485, 247, 44, "Закрытие окна свернёт в трей", 0, MUTED);
        BitBlt(target, 0, 0, width, height, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        EndPaint(w, &ps);
    }
    pub unsafe fn preview(&self, w: HWND, id: usize) -> String {
        let cfg = self.collect(w);
        let value = get(w, 53);
        let text = value.trim();
        if text.is_empty() {
            return "Введите текст".into();
        }
        let auto = id == 63;
        let action = match id {
            63 => Action::Auto,
            64 => Action::Selection,
            66 => Action::Case,
            _ => Action::Translit,
        };
        let input = if auto {
            format!("{text} ")
        } else {
            text.to_owned()
        };
        engine::change(&input, !auto, action, &cfg)
            .map(|c| {
                if auto {
                    format!(
                        "{}{}",
                        input.strip_suffix(&c.old).unwrap_or(""),
                        c.new.trim_end()
                    )
                } else {
                    c.new
                }
            })
            .unwrap_or_else(|| text.to_owned())
    }
}

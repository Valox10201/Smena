use crate::wide;
use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf};
use windows_sys::Win32::{Storage::FileSystem::*, UI::Input::KeyboardAndMouse::*};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub auto: bool,
    pub expand: bool,
    pub caps: bool,
    pub sound: bool,
    pub floating: bool,
    pub switch: bool,
    pub exceptions: String,
    pub apps: String,
    pub snippets: String,
    pub keys: [String; 6],
}
impl Default for Config {
    fn default() -> Self {
        Self {auto:true, expand:true, caps:false, sound:false, floating:false, switch:true,
            exceptions: String::new(),
            apps:"KeePass.exe\nKeePassXC.exe\n1Password.exe\nBitwarden.exe\nmstsc.exe\nWindowsTerminal.exe\ncmd.exe\npowershell.exe\npwsh.exe".into(),
            snippets:"спсб=Спасибо большое!\nдбд=Добрый день!\nbrg=Best regards,".into(),
            keys:["Pause","Shift+Pause","Alt+Pause","Ctrl+Alt+T","Ctrl+Alt+Space","Ctrl+Alt+L"].map(String::from)}
    }
}

pub fn parse_key(key: &str) -> Result<Option<(u32, u32)>, String> {
    if key.trim().is_empty() {
        return Ok(None);
    }
    let err = || format!("Не удалось распознать сочетание «{key}».");
    let key = key.to_ascii_uppercase();
    let mut parts = key.split('+').map(str::trim);
    let last = parts.next_back().ok_or_else(err)?;
    let mut mods = 0;
    for m in parts {
        let flag = match m {
            "CTRL" => MOD_CONTROL,
            "SHIFT" => MOD_SHIFT,
            "ALT" => MOD_ALT,
            _ => return Err(err()),
        };
        if mods & flag != 0 {
            return Err(err());
        }
        mods |= flag;
    }
    let vk = match last {
        "PAUSE" => VK_PAUSE,
        "SPACE" if mods & (MOD_CONTROL | MOD_ALT) != 0 => VK_SPACE,
        "INSERT" => VK_INSERT,
        "SCROLLLOCK" => VK_SCROLL,
        x if x.len() == 1
            && x.as_bytes()[0].is_ascii_alphanumeric()
            && mods & (MOD_CONTROL | MOD_ALT) != 0 =>
        {
            x.as_bytes()[0] as u16
        }
        x if x.starts_with('F') => match x[1..].parse::<u16>() {
            Ok(n @ 1..=11) => VK_F1 + n - 1,
            _ => return Err(err()),
        },
        _ => return Err(err()),
    };
    Ok(Some((mods | MOD_NOREPEAT, vk as u32)))
}

fn path() -> Result<PathBuf, String> {
    Ok(
        PathBuf::from(env::var_os("APPDATA").ok_or("Нет папки APPDATA")?)
            .join("Smena")
            .join("settings.json"),
    )
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        let mut seen = Vec::new();
        for k in &self.keys {
            if let Some(pair) = parse_key(k)? {
                if seen.contains(&pair) {
                    return Err(format!("Сочетание «{k}» повторяется."));
                }
                seen.push(pair);
            }
        }
        let mut names = std::collections::HashSet::new();
        for (i, line) in self.snippets.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            if let Some((name, value)) = line.split_once('=') {
                if !name.trim().is_empty()
                    && name.trim().chars().count() <= 48
                    && !name.trim().contains(char::is_whitespace)
                    && !value.trim().is_empty()
                    && !value.contains(char::is_control)
                    && value.chars().count() <= 400
                    && names.insert(name.trim().to_lowercase())
                {
                    continue;
                }
            }
            return Err(format!("Проверьте автозамену в строке {}. Используйте уникальное сокращение без пробелов и текст до 400 знаков.",i+1));
        }
        Ok(())
    }
    pub fn load() -> Result<Self, String> {
        let s = match fs::read_to_string(path()?) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let c: Self = serde_json::from_str(&s).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }
    pub fn save(&self) -> Result<(), String> {
        self.validate()?;
        let dest = path()?;
        let tmp = dest.with_extension("tmp");
        fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if unsafe {
            MoveFileExW(
                wide(&tmp.to_string_lossy()).as_ptr(),
                wide(&dest.to_string_lossy()).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }
    pub fn excluded(&self, app: &str, title: &str) -> bool {
        let title = title.to_lowercase();
        let app = app.to_lowercase();
        self.apps
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .any(|s| {
                let x = s.to_lowercase();
                if let Some(part) = x.strip_prefix('*') {
                    !part.is_empty() && title.contains(part)
                } else {
                    app == x
                }
            })
    }
}

#[test]
fn json_round_trip() {
    let cfg = Config::default();
    let s = serde_json::to_string(&cfg).unwrap();
    assert_eq!(serde_json::from_str::<Config>(&s).unwrap(), cfg);
    let partial: Config = serde_json::from_str(r#"{"auto":false}"#).unwrap();
    assert!(!partial.auto);
    assert_eq!(partial.apps, cfg.apps);
}

#[test]
fn settings_rules() {
    let mut c = Config::default();
    c.validate().unwrap();
    assert!(c.excluded("KEEPASS.exe", ""));
    c.apps = "*секрет".into();
    assert!(c.excluded("abc", "Секретно"));
    assert!(!c.excluded("abc", "Текст"));
    assert_eq!(parse_key("Ctrl+Alt+J"), parse_key("alt + ctrl + j"));
    assert!(parse_key("A").is_err());
    c.keys[0] = "Shift+Pause".into();
    assert!(c.validate().is_err());
    c.keys[0] = "".into();
    c.snippets = "ab=abc\nAB=def".into();
    assert!(c.validate().is_err());
}

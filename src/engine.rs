use crate::{config::Config, dictionary};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}
impl Lang {
    pub fn other(self) -> Self {
        if self == Self::Ru {
            Self::En
        } else {
            Self::Ru
        }
    }
    pub fn label(self) -> &'static str {
        if self == Self::Ru {
            "RU"
        } else {
            "EN"
        }
    }
}
const EN: &str = "`qwertyuiop[]asdfghjkl;'zxcvbnm,./~QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>?@#$^&|";
const RU: &str = "ёйцукенгшщзхъфывапролджэячсмитьбю.ЁЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮ,\"№;:?/";
fn ru(ch: char) -> bool {
    matches!(ch,'а'..='я'|'А'..='Я'|'ё'|'Ё')
}
fn lang(s: &str) -> Option<Lang> {
    let r = s.chars().filter(|&c| ru(c)).count();
    let e = s.chars().filter(char::is_ascii_alphabetic).count();
    if r + e == 0 {
        None
    } else if r > e {
        Some(Lang::Ru)
    } else {
        Some(Lang::En)
    }
}

pub fn convert(s: &str, from: Lang) -> String {
    let (a, b) = if from == Lang::En { (EN, RU) } else { (RU, EN) };
    s.chars()
        .map(|c| {
            a.chars()
                .zip(b.chars())
                .find(|(x, _)| *x == c)
                .map_or(c, |(_, y)| y)
        })
        .collect()
}
fn invert(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_uppercase() {
                c.to_lowercase().next().unwrap()
            } else {
                c.to_uppercase().next().unwrap()
            }
        })
        .collect()
}
fn translit(s: &str) -> String {
    const TABLE: [(&str, &str); 33] = [
        ("щ", "shch"),
        ("ё", "yo"),
        ("ж", "zh"),
        ("х", "kh"),
        ("ц", "ts"),
        ("ч", "ch"),
        ("ш", "sh"),
        ("ю", "yu"),
        ("я", "ya"),
        ("а", "a"),
        ("б", "b"),
        ("в", "v"),
        ("г", "g"),
        ("д", "d"),
        ("е", "e"),
        ("з", "z"),
        ("и", "i"),
        ("й", "y"),
        ("к", "k"),
        ("л", "l"),
        ("м", "m"),
        ("н", "n"),
        ("о", "o"),
        ("п", "p"),
        ("р", "r"),
        ("с", "s"),
        ("т", "t"),
        ("у", "u"),
        ("ф", "f"),
        ("ъ", "''"),
        ("ы", "y"),
        ("ь", "'"),
        ("э", "e"),
    ];
    let to_en = lang(s) == Some(Lang::Ru);
    let mut rest = s;
    let mut out = String::new();
    while let Some(c) = rest.chars().next() {
        let found = TABLE.iter().find_map(|&(a, b)| {
            if to_en {
                (a.starts_with(c.to_lowercase().next().unwrap())).then_some((c.len_utf8(), b))
            } else {
                rest.get(..b.len())
                    .filter(|x| x.eq_ignore_ascii_case(b))
                    .map(|_| (b.len(), a))
            }
        });
        if let Some((n, part)) = found {
            let mut chars = part.chars();
            if c.is_uppercase() {
                out.extend(chars.next().unwrap().to_uppercase());
            }
            out.extend(chars);
            rest = &rest[n..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Auto,
    Word,
    Selection,
    Case,
    Translit,
    Switch,
}
#[derive(Debug, PartialEq)]
pub struct Change {
    pub old: String,
    pub new: String,
    pub target: Option<Lang>,
}

fn known(s: &str) -> bool {
    dictionary::contains(s)
        || matches!(
            s,
            "чат"
                | "сайт"
                | "онлайн"
                | "ноутбук"
                | "сервер"
                | "дедлайн"
                | "созвон"
                | "почта"
                | "ссылка"
                | "логин"
                | "скриншот"
                | "мессенджер"
                | "браузер"
                | "интернет"
                | "кодекс"
                | "github"
                | "email"
                | "windows"
                | "linux"
                | "python"
                | "zoom"
                | "slack"
                | "google"
                | "teams"
                | "outlook"
                | "excel"
                | "docker"
                | "javascript"
                | "meeting"
        )
}

fn auto(word: &str, cfg: &Config) -> Option<(String, Option<Lang>)> {
    let key = word.to_lowercase();
    if cfg
        .exceptions
        .split_whitespace()
        .any(|x| x.to_lowercase() == key)
    {
        return None;
    }
    if cfg.expand {
        for (name, val) in cfg.snippets.lines().filter_map(|l| l.split_once('=')) {
            if name.trim().to_lowercase() == key {
                return Some((val.trim().into(), None));
            }
        }
    }
    if !cfg.auto || word.chars().count() < 3 {
        return None;
    }
    if known(&key) {
        let fixed = fix_caps(word);
        return (cfg.caps && fixed != word).then_some((fixed, None));
    }
    let src = lang(word)?;
    if word.chars().any(|c| {
        c.is_ascii_digit()
            || (ru(c) && src != Lang::Ru)
            || (c.is_ascii_alphabetic() && src != Lang::En)
    }) {
        return None;
    }
    let alt = convert(word, src);
    let lower = alt.to_lowercase();
    if !known(&lower)
        || cfg
            .exceptions
            .split_whitespace()
            .any(|x| x.to_lowercase() == lower)
    {
        return None;
    }
    if word.chars().count() == 3
        && !matches!(
            lower.as_str(),
            "как"
                | "что"
                | "это"
                | "все"
                | "где"
                | "вам"
                | "мир"
                | "для"
                | "нет"
                | "она"
                | "уже"
                | "или"
                | "мне"
                | "the"
                | "you"
                | "and"
                | "are"
                | "how"
                | "can"
                | "for"
                | "not"
                | "yes"
                | "one"
                | "was"
                | "all"
                | "new"
                | "get"
                | "our"
        )
    {
        return None;
    }
    Some((
        if cfg.caps { fix_caps(&alt) } else { alt },
        Some(src.other()),
    ))
}
fn fix_caps(s: &str) -> String {
    let mut chars = s.chars();
    if chars.next().is_some_and(char::is_lowercase)
        && chars.clone().count() >= 2
        && chars.all(char::is_uppercase)
    {
        invert(s)
    } else {
        s.into()
    }
}

/// Input is either a selection or a bounded fragment immediately left of the caret.
pub fn change(text: &str, selected: bool, action: Action, cfg: &Config) -> Option<Change> {
    if selected {
        let (new, target) = match action {
            Action::Word | Action::Selection => {
                let from = lang(text)?;
                (convert(text, from), Some(from.other()))
            }
            Action::Case => (invert(text), None),
            Action::Translit => (translit(text), None),
            _ => return None,
        };
        return (new != text).then(|| Change {
            old: text.into(),
            new,
            target,
        });
    }
    if matches!(action, Action::Selection | Action::Switch) {
        return None;
    }
    let trimmed = text.trim_end_matches([' ', '\u{a0}']);
    let tail = &text[trimmed.len()..];
    if action == Action::Auto && tail.chars().count() != 1 || tail.chars().count() > 4 {
        return None;
    }
    let token = trimmed.split_whitespace().next_back()?;
    if token.chars().count() > 48 {
        return None;
    }
    let (v, target) = match action {
        Action::Auto => {
            let stem = token.trim_end_matches(['!', '?', ',', '.', ';', ':', '…', ')', '»']);
            if let Some(res) = auto(token, cfg) {
                res
            } else if stem != token && !stem.is_empty() {
                let (value, l) = auto(stem, cfg)?;
                (value + &token[stem.len()..], l)
            } else {
                return None;
            }
        }
        Action::Word => {
            let from = lang(token)?;
            (convert(token, from), Some(from.other()))
        }
        Action::Case => (invert(token), None),
        Action::Translit => (translit(token), None),
        _ => return None,
    };
    if v == token
        || token
            .chars()
            .any(|c| !(c.is_ascii_graphic() || ru(c) || matches!(c, '№' | '»' | '…')))
    {
        return None;
    }
    Some(Change {
        old: format!("{token}{tail}"),
        new: v + tail,
        target,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn apply(s: &str) -> Option<String> {
        change(s, false, Action::Auto, &Config::default()).map(|c| c.new)
    }
    #[test]
    fn table() {
        assert_eq!(convert(EN, Lang::En), RU);
        assert_eq!(convert(RU, Lang::Ru), EN);
        assert_eq!(convert("Ghbdtn? vbh!", Lang::En), "Привет, мир!");
        assert_eq!(convert("руддщ цщкдв", Lang::Ru), "hello world");
    }
    #[test]
    fn automatic() {
        for (s, want) in [
            ("ghbdtn ", "привет "),
            ("тест Ghbdtn! ", "Привет! "),
            ("руддщ ", "hello "),
            ("пщщв ", "good "),
            ("ьщктштп ", "morning "),
            ("Rfr ", "Как "),
            ("vbh ", "мир "),
            ("спсб ", "Спасибо большое! "),
            ("plhfdcndeqnt ", "здравствуйте "),
        ] {
            assert_eq!(apply(s).as_deref(), Some(want), "{s}");
        }
    }
    #[test]
    fn conservative() {
        for s in [
            "hello ",
            "привет ",
            "good ",
            "test ",
            "ghbdtn",
            "ghbdtn  ",
            "https://ghbdtn ",
            "abc@ghbdtn ",
            "abc123 ",
            "abcтест ",
            " ",
            "я ",
            "😊 ",
            "github ",
        ] {
            assert_eq!(apply(s), None, "{s}");
        }
        let cfg = Config {
            exceptions: "привет".into(),
            ..Config::default()
        };
        assert_eq!(change("ghbdtn ", false, Action::Auto, &cfg), None);
        assert_eq!(
            change("ghbdtn ", false, Action::Word, &cfg).unwrap().new,
            "привет "
        );
    }
    #[test]
    fn transformations() {
        assert_eq!(translit("Привет, мир!"), "Privet, mir!");
        assert_eq!(translit("Privet, mir!"), "Привет, мир!");
        assert_eq!(invert("sМЕНА"), "Sмена");
        assert_eq!(fix_caps("пРИВЕТ"), "Привет");
        assert_eq!(
            change("ghbdtn vbh", true, Action::Selection, &Config::default())
                .unwrap()
                .new,
            "привет мир"
        );
    }
    #[test]
    fn independent_options() {
        let cfg = Config {
            auto: false,
            ..Config::default()
        };
        assert!(change("ghbdtn ", false, Action::Auto, &cfg).is_none());
        assert_eq!(
            change("дбд ", false, Action::Auto, &cfg).unwrap().new,
            "Добрый день! "
        );
        let cfg = Config {
            expand: false,
            caps: true,
            ..Config::default()
        };
        assert_eq!(
            change("пРИВЕТ! ", false, Action::Auto, &cfg).unwrap().new,
            "Привет! "
        );
        assert!(change("дбд ", false, Action::Auto, &cfg).is_none());
        assert!(change("привет ", true, Action::Auto, &cfg).is_none());
    }
    #[test]
    fn cursor_and_word_boundaries() {
        let cfg = Config::default();
        let ch = change("первое слово\r\nghbdtn ", false, Action::Auto, &cfg).unwrap();
        assert_eq!(ch.old, "ghbdtn ");
        assert_eq!(ch.target, Some(Lang::Ru));
        assert!(change("руддщ", false, Action::Selection, &cfg).is_none());
        assert!(change(&"a".repeat(49), false, Action::Word, &cfg).is_none());
        assert_eq!(
            change("руддщ", false, Action::Word, &cfg).unwrap().target,
            Some(Lang::En)
        );
    }
}

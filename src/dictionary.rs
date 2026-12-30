const WORDS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/words"));
const INDEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/index"));

fn block(i: usize) -> &'static [u8] {
    let start = u32::from_le_bytes(INDEX[4 * i..4 * i + 4].try_into().unwrap());
    &WORDS[start as usize..]
}

pub fn contains(s: &str) -> bool {
    let mut buf = [0; 48];
    let mut len = 0;
    for ch in s.chars() {
        if len == buf.len() {
            return false;
        }
        buf[len] = match ch {
            'a'..='z' => ch as u8,
            'а'..='я' => (ch as u32 - 'а' as u32) as u8 + 224,
            'ё' => 184,
            _ => return false,
        };
        len += 1;
    }
    let key = &buf[..len];
    let (mut lo, mut hi) = (0, INDEX.len() / 4);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let b = block(mid);
        if &b[2..2 + b[1] as usize] <= key {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo == 0 {
        return false;
    }
    let mut bytes = block(lo - 1);
    let mut word = [0; 48];
    for _ in 0..32 {
        if bytes.is_empty() {
            break;
        }
        let (p, n) = (bytes[0] as usize, bytes[1] as usize);
        word[p..p + n].copy_from_slice(&bytes[2..2 + n]);
        match word[..p + n].cmp(key) {
            std::cmp::Ordering::Equal => return true,
            std::cmp::Ordering::Greater => break,
            _ => bytes = &bytes[n + 2..],
        }
    }
    false
}

#[test]
fn lookup() {
    for w in [
        "привет",
        "согласование",
        "здравствуйте",
        "hello",
        "world",
        "good",
        "morning",
        "the",
        "ящик",
        "aaron",
    ] {
        assert!(contains(w), "{w}");
    }
    for w in ["", "a", "ghbdtn", "руддщ", "🦀", "zzzzzzzzzz"] {
        assert!(!contains(w), "{w}");
    }
}

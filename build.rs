use std::{env, fs, path::PathBuf};

// CP1251 and ASCII share one byte per letter. Each block starts with a
// complete key, then (common prefix length, suffix length, suffix) tuples.
fn main() {
    let mut words = Vec::new();
    for file in ["data/russian.txt", "data/english.txt"] {
        println!("cargo:rerun-if-changed={file}");
        let data = fs::read(file).expect("dictionary");
        for line in data.split(|&x| x == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if (3..=48).contains(&line.len())
                && line
                    .iter()
                    .all(|b| b.is_ascii_alphabetic() || *b >= 192 || matches!(b, 168 | 184))
            {
                words.push(
                    line.iter()
                        .map(|&b| match b {
                            192..=223 => b + 32,
                            168 => 184,
                            _ => b.to_ascii_lowercase(),
                        })
                        .collect::<Vec<u8>>(),
                );
            }
        }
    }
    words.sort_unstable();
    words.dedup();
    let mut bytes = Vec::new();
    let mut index = Vec::new();
    for block in words.chunks(32) {
        index.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        let mut prev: &[u8] = &[];
        for word in block {
            let n = word.iter().zip(prev).take_while(|(a, b)| a == b).count();
            bytes.extend([n as u8, (word.len() - n) as u8]);
            bytes.extend(&word[n..]);
            prev = word;
        }
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("words"), bytes).unwrap();
    fs::write(dir.join("index"), index).unwrap();
    println!("cargo:rustc-env=WORD_COUNT={}", words.len());
}

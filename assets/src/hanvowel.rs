pub const SEQS: [&str; 20] = ["", "a", "o", "e", "i", "u", "ai", "ei", "ao", "ou", "ia", "ie", "iao", "io", "ua", "uo", "uai", "uei", "ue", "ui"];

fn table() -> &'static [u8] {
    static T: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    T.get_or_init(|| miniz_oxide::inflate::decompress_to_vec(include_bytes!("data/han_vowels.bin")).unwrap_or_default())
}

pub fn vowels(c: char) -> Option<&'static str> {
    let i = (c as u32).checked_sub(0x4E00)? as usize;
    let k = *table().get(i)? as usize;
    SEQS.get(k).copied().filter(|s| !s.is_empty())
}

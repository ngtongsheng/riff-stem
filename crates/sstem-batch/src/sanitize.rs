//! Output base names from source titles (D10): one rule on every OS.

const MAX_CHARS: usize = 150;
/// Linux and macOS cap a file name at 255 bytes; the rest is left for ` (2).<stem>.<ext>.part`.
const MAX_BYTES: usize = 200;

/// A file-name-safe base name for `title`.
pub fn base_name(title: &str) -> String {
    let replaced: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut name = String::new();
    for c in trim(&replaced).chars().take(MAX_CHARS) {
        if name.len() + c.len_utf8() > MAX_BYTES {
            break;
        }
        name.push(c);
    }
    let name = trim(&name);
    if name.is_empty() {
        return "source".to_owned();
    }
    // Windows reserves a device name with any extension too (`CON.txt`), and stems add extensions.
    let device = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    if is_reserved(device) {
        let (device, rest) = name.split_at(device.len());
        return format!("{device}_{rest}");
    }
    name.to_owned()
}

fn trim(name: &str) -> &str {
    name.trim_matches([' ', '.'])
}

fn is_reserved(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str()) {
        return true;
    }
    let Some(port) = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"))
    else {
        return false;
    };
    let mut digits = port.chars();
    matches!(digits.next(), Some('1'..='9' | '¹' | '²' | '³')) && digits.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::base_name;

    #[test]
    fn illegal_and_control_characters_become_underscores() {
        assert_eq!(base_name("a/b: c?"), "a_b_ c_");
        assert_eq!(base_name("<a>\"b\\c|d*e\tf"), "_a__b_c_d_e_f");
        assert_eq!(base_name("夜曲 (Live)"), "夜曲 (Live)");
    }

    #[test]
    fn spaces_and_dots_are_trimmed_from_both_ends() {
        assert_eq!(base_name(" ..song. . "), "song");
    }

    #[test]
    fn reserved_names_get_a_suffix() {
        assert_eq!(base_name("CON"), "CON_");
        assert_eq!(base_name("nul"), "nul_");
        assert_eq!(base_name("com1"), "com1_");
        assert_eq!(base_name("LPT9.live"), "LPT9_.live");
        assert_eq!(base_name("Aux .mix"), "Aux_ .mix");
        assert_eq!(base_name("console"), "console");
        assert_eq!(base_name("COM10"), "COM10");
    }

    #[test]
    fn length_is_capped_in_characters_and_bytes() {
        assert_eq!(base_name(&"a".repeat(400)), "a".repeat(150));
        assert_eq!(base_name(&"曲".repeat(150)), "曲".repeat(66));
        let cut_at_a_space = format!("{} b", "a".repeat(149));
        assert_eq!(base_name(&cut_at_a_space), "a".repeat(149));
    }

    #[test]
    fn nothing_left_is_source() {
        assert_eq!(base_name(""), "source");
        assert_eq!(base_name(" ... "), "source");
    }
}

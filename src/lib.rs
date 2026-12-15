//! Hex dump, byte search and byte-level diff. Nothing here writes to a file.

/// Render `bytes` as hex dump lines. `base` is the offset of the first byte, so a
/// slice taken from the middle of a file still shows its real address.
pub fn dump(bytes: &[u8], base: u64, width: usize) -> Vec<String> {
    let width = width.clamp(1, 64);
    let hex_width = width * 3 - 1 + usize::from(width == 16);

    bytes
        .chunks(width)
        .enumerate()
        .map(|(line, chunk)| {
            let mut hex = String::with_capacity(hex_width);
            for (index, byte) in chunk.iter().enumerate() {
                if index > 0 {
                    hex.push(' ');
                }
                if width == 16 && index == 8 {
                    hex.push(' ');
                }
                hex.push_str(&format!("{byte:02x}"));
            }

            let text: String = chunk
                .iter()
                .map(|&byte| match byte {
                    0x20..=0x7e => byte as char,
                    _ => '.',
                })
                .collect();

            format!(
                "{:08x}  {hex:<hex_width$}  |{text:<width$}|",
                base + (line * width) as u64
            )
        })
        .collect()
}

/// Parse a byte pattern written as `de ad be ef`, `deadbeef` or `0xde,0xad`.
pub fn parse_hex(text: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = text
        .replace("0x", "")
        .replace("0X", "")
        .chars()
        .filter(|character| !matches!(character, ' ' | ',' | '-' | '_' | '\t'))
        .collect();

    if cleaned.is_empty() {
        return Err("empty pattern".to_string());
    }
    if !cleaned.len().is_multiple_of(2) {
        return Err(format!("odd number of hex digits: {}", cleaned.len()));
    }

    let mut out = Vec::with_capacity(cleaned.len() / 2);
    for pair in cleaned.as_bytes().chunks(2) {
        let pair = std::str::from_utf8(pair).map_err(|_| "not hex".to_string())?;
        let byte = u8::from_str_radix(pair, 16).map_err(|_| format!("not hex: {pair}"))?;
        out.push(byte);
    }
    Ok(out)
}

/// Every offset where `needle` starts, including overlapping matches.
pub fn find_all(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut index = 0;
    while index + needle.len() <= haystack.len() {
        if &haystack[index..index + needle.len()] == needle {
            hits.push(index);
        }
        index += 1;
    }
    hits
}

/// Half-open ranges `[start, end)` where the two inputs differ. A byte that exists
/// in only one of the inputs counts as a difference.
pub fn diff_ranges(left: &[u8], right: &[u8]) -> Vec<(usize, usize)> {
    let length = left.len().max(right.len());
    let mut ranges = Vec::new();
    let mut open: Option<usize> = None;

    for index in 0..length {
        let differs = left.get(index) != right.get(index);
        match (differs, open) {
            (true, None) => open = Some(index),
            (false, Some(start)) => {
                ranges.push((start, index));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(start) = open {
        ranges.push((start, length));
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dumps_sixteen_bytes_per_line() {
        let bytes: Vec<u8> = (0..16).collect();
        let lines = dump(&bytes, 0, 16);
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0],
            "00000000  00 01 02 03 04 05 06 07  08 09 0a 0b 0c 0d 0e 0f  |................|"
        );
    }

    #[test]
    fn pads_the_last_line() {
        let lines = dump(b"AB", 0, 16);
        assert_eq!(lines[0].len(), dump(&[0u8; 16], 0, 16)[0].len());
        assert!(lines[0].ends_with("|AB              |"));
    }

    #[test]
    fn shows_printable_bytes_and_dots() {
        let lines = dump(b"hi\x00\xff", 0, 4);
        assert!(lines[0].contains("68 69 00 ff"));
        assert!(lines[0].ends_with("|hi..|"));
    }

    #[test]
    fn offsets_continue_from_the_base() {
        let lines = dump(&[0u8; 32], 0x1000, 16);
        assert!(lines[0].starts_with("00001000"));
        assert!(lines[1].starts_with("00001010"));
    }

    #[test]
    fn accepts_several_hex_styles() {
        assert_eq!(
            parse_hex("de ad be ef").unwrap(),
            vec![0xde, 0xad, 0xbe, 0xef]
        );
        assert_eq!(parse_hex("deadbeef").unwrap(), vec![0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(parse_hex("0xde,0xad").unwrap(), vec![0xde, 0xad]);
        assert_eq!(parse_hex("DE-AD").unwrap(), vec![0xde, 0xad]);
    }

    #[test]
    fn rejects_bad_hex() {
        assert!(parse_hex("").is_err());
        assert!(parse_hex("abc").is_err());
        assert!(parse_hex("zz").is_err());
    }

    #[test]
    fn finds_overlapping_matches() {
        assert_eq!(find_all(b"aaaa", b"aa"), vec![0, 1, 2]);
        assert_eq!(find_all(b"abcabc", b"abc"), vec![0, 3]);
        assert!(find_all(b"abc", b"abcd").is_empty());
        assert!(find_all(b"abc", b"").is_empty());
    }

    #[test]
    fn identical_input_has_no_ranges() {
        assert!(diff_ranges(b"same", b"same").is_empty());
    }

    #[test]
    fn finds_one_changed_byte() {
        assert_eq!(diff_ranges(b"abcdef", b"abXdef"), vec![(2, 3)]);
    }

    #[test]
    fn merges_adjacent_changes() {
        assert_eq!(diff_ranges(b"abcdef", b"aXYdQf"), vec![(1, 3), (4, 5)]);
    }

    #[test]
    fn a_longer_right_side_is_a_difference() {
        assert_eq!(diff_ranges(b"abc", b"abcdef"), vec![(3, 6)]);
        assert_eq!(diff_ranges(b"abcdef", b"abc"), vec![(3, 6)]);
    }

    #[test]
    fn everything_different_is_one_range() {
        assert_eq!(diff_ranges(b"aaaa", b"bbbb"), vec![(0, 4)]);
    }
}

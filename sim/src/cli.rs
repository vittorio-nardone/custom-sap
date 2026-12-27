//! Command-line helpers shared by the simulator session.

/// Decode the `--input` string the same way `simulate.py` does: Python
/// `unicode_escape`, then one byte per character.
pub fn decode_input(raw: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            push_char(&mut out, ch)?;
            continue;
        }
        let esc = chars.next().ok_or("trailing backslash in --input")?;
        match esc {
            '\\' => out.push(b'\\'),
            'n' => out.push(b'\n'),
            'r' => out.push(b'\r'),
            't' => out.push(b'\t'),
            '0' => out.push(0),
            'x' => out.push(read_hex(&mut chars, 2)?),
            'u' => {
                let value = read_hex_u32(&mut chars, 4)?;
                if value > 0xFF {
                    return Err(format!("--input escape \\u{value:04X} is outside one byte"));
                }
                out.push(value as u8);
            }
            other => return Err(format!("unknown --input escape \\{other}")),
        }
    }
    Ok(out)
}

/// Kernel `r` command used by `--autorun`. Address 0x8400 is the default `r`.
pub fn autorun_command(load_address: u32) -> Vec<u8> {
    if load_address == 0x8400 {
        return b"r\r".to_vec();
    }
    if load_address > 0xFFFF {
        format!("r{load_address:06x}\r").into_bytes()
    } else {
        format!("r{load_address:04x}\r").into_bytes()
    }
}

fn push_char(out: &mut Vec<u8>, ch: char) -> Result<(), String> {
    let value = ch as u32;
    if value > 0xFF {
        return Err(format!("--input character U+{value:04X} is outside one byte"));
    }
    out.push(value as u8);
    Ok(())
}

fn read_hex(chars: &mut std::str::Chars<'_>, digits: usize) -> Result<u8, String> {
    Ok(read_hex_u32(chars, digits)? as u8)
}

fn read_hex_u32(chars: &mut std::str::Chars<'_>, digits: usize) -> Result<u32, String> {
    let mut value = 0u32;
    for _ in 0..digits {
        let ch = chars.next().ok_or("--input hex escape is truncated")?;
        let digit = ch
            .to_digit(16)
            .ok_or_else(|| format!("bad --input hex digit {ch}"))?;
        value = (value << 4) | digit;
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_autorun_match_the_python_cli() {
        assert_eq!(decode_input("mount\\rdir\\r").unwrap(), b"mount\rdir\r");
        assert_eq!(decode_input("a\\x0d").unwrap(), b"a\r");
        assert_eq!(autorun_command(0x8400), b"r\r");
        assert_eq!(autorun_command(0x020000), b"r020000\r");
    }
}

//! Offline recovery codes: 160-bit random keys shown once, typed back with
//! Crockford base32 so they survive spacing, case, and 0/O or 1/I/L mix-ups.

use rand::rngs::OsRng;
use rand::RngCore;

use crate::error::CoreError;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const RANDOM_BYTES: usize = 18;
const CHECKSUM_BYTES: usize = 2;
const TOTAL_BYTES: usize = RANDOM_BYTES + CHECKSUM_BYTES;
const CODE_CHARS: usize = TOTAL_BYTES * 8 / 5;
const GROUP_SIZE: usize = 4;

/// A new random recovery code, grouped for reading and copying.
pub fn generate() -> String {
    let mut bytes = [0u8; TOTAL_BYTES];
    OsRng.fill_bytes(&mut bytes[..RANDOM_BYTES]);
    let checksum = crc16(&bytes[..RANDOM_BYTES]);
    bytes[RANDOM_BYTES..].copy_from_slice(&checksum.to_be_bytes());
    format_code(&encode(bytes))
}

/// Validates a typed code and returns its canonical 32-character form.
pub fn canonical(input: &str) -> Result<zeroize::Zeroizing<String>, CoreError> {
    decode_checked(input).map(|bytes| zeroize::Zeroizing::new(encode(bytes)))
}

/// True when the code has the right length and checksum.
pub fn is_valid(input: &str) -> bool {
    decode_checked(input).is_ok()
}

fn decode_checked(input: &str) -> Result<[u8; TOTAL_BYTES], CoreError> {
    let invalid = || CoreError::InvalidInput("The recovery code is not right".into());
    let mut symbols = Vec::with_capacity(CODE_CHARS);
    for character in input.chars() {
        if character == '-' || character.is_whitespace() {
            continue;
        }
        symbols.push(symbol(character).ok_or_else(invalid)?);
    }
    if symbols.len() != CODE_CHARS {
        return Err(invalid());
    }

    let mut bytes = [0u8; TOTAL_BYTES];
    let mut accumulator: u32 = 0;
    let mut bits = 0u32;
    let mut index = 0usize;
    for value in symbols {
        accumulator = (accumulator << 5) | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes[index] = ((accumulator >> bits) & 0xFF) as u8;
            index += 1;
        }
    }
    let expected = crc16(&bytes[..RANDOM_BYTES]);
    let actual = u16::from_be_bytes([bytes[RANDOM_BYTES], bytes[RANDOM_BYTES + 1]]);
    if expected != actual {
        return Err(invalid());
    }
    Ok(bytes)
}

fn symbol(character: char) -> Option<u8> {
    let upper = character.to_ascii_uppercase();
    let mapped = match upper {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    };
    ALPHABET
        .iter()
        .position(|candidate| char::from(*candidate) == mapped)
        .map(|position| position as u8)
}

fn encode(bytes: [u8; TOTAL_BYTES]) -> String {
    let mut output = String::with_capacity(CODE_CHARS);
    let mut accumulator: u32 = 0;
    let mut bits = 0u32;
    for byte in bytes {
        accumulator = (accumulator << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let position = ((accumulator >> bits) & 0x1F) as usize;
            output.push(char::from(ALPHABET[position]));
        }
    }
    output
}

fn format_code(code: &str) -> String {
    let mut formatted = String::with_capacity(code.len() + CODE_CHARS / GROUP_SIZE);
    for (index, character) in code.chars().enumerate() {
        if index > 0 && index % GROUP_SIZE == 0 {
            formatted.push('-');
        }
        formatted.push(character);
    }
    formatted
}

fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for byte in data {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_codes_round_trip() {
        for _ in 0..20 {
            let code = generate();
            assert_eq!(code.len(), CODE_CHARS + CODE_CHARS / GROUP_SIZE - 1);
            assert_eq!(code.matches('-').count(), CODE_CHARS / GROUP_SIZE - 1);
            let canonical_form = canonical(&code).unwrap();
            assert_eq!(canonical_form.len(), CODE_CHARS);
            assert!(is_valid(&code));
            assert!(is_valid(&canonical_form));
        }
    }

    #[test]
    fn typing_tolerates_case_spacing_and_lookalike_letters() {
        let code = generate();
        let lower = format!(" {} ", code.to_lowercase().replace('-', " "));
        assert_eq!(canonical(&lower).unwrap(), canonical(&code).unwrap());

        let canonical_form = canonical(&code).unwrap();
        let swapped: String = canonical_form
            .chars()
            .map(|character| match character {
                '0' => 'O',
                '1' => 'L',
                other => other,
            })
            .collect();
        assert_eq!(*canonical(&swapped).unwrap(), *canonical_form);
    }

    #[test]
    fn wrong_codes_are_rejected() {
        assert!(canonical("").is_err());
        assert!(canonical("not-a-real-code").is_err());

        let code = generate();
        let canonical_form = canonical(&code).unwrap();
        let mut characters: Vec<char> = canonical_form.chars().collect();
        // Flip the last symbol to make the checksum fail.
        characters[CODE_CHARS - 1] = if characters[CODE_CHARS - 1] == '0' {
            '1'
        } else {
            '0'
        };
        let tampered: String = characters.into_iter().collect();
        assert!(!is_valid(&tampered));
        assert!(canonical(&tampered).is_err());

        // An 'U' is not in the Crockford alphabet.
        assert!(canonical(&format!("U{}", &canonical_form[1..])).is_err());
    }
}

//! The converters of "Paste as" (#426): Base64, URL escapes and SHA-256 of a text's UTF-8 bytes.
//!
//! All computed here, on this computer. A decode either gives back the text it encodes or an
//! error: bytes that are not valid UTF-8 are never turned into a string with replacement
//! characters, because that would paste something nobody copied.

use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig, general_purpose};
use sha2::{Digest as _, Sha256};

use super::TransformError;

/// Standard alphabet, padding written, and read with or without it.
const LENIENT: GeneralPurposeConfig =
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
const STANDARD_LENIENT: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, LENIENT);
const URL_SAFE_LENIENT: GeneralPurpose = GeneralPurpose::new(&alphabet::URL_SAFE, LENIENT);

pub(super) fn base64_encode(text: &str) -> String {
    general_purpose::STANDARD.encode(text.as_bytes())
}

/// Base64 back to text. White space anywhere (a wrapped line) is ignored, the padding may be
/// missing, and the URL-safe alphabet (`-` and `_`) is read too.
pub(super) fn base64_decode(text: &str) -> Result<String, TransformError> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = STANDARD_LENIENT
        .decode(&compact)
        .or_else(|_| URL_SAFE_LENIENT.decode(&compact))
        .map_err(|_| TransformError::InvalidBase64)?;
    String::from_utf8(bytes).map_err(|_| TransformError::NotText)
}

/// Is `b` one of the characters a URL component keeps as it is (RFC 3986 "unreserved")?
fn unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

const UPPER: &[u8; 16] = b"0123456789ABCDEF";
const LOWER: &[u8; 16] = b"0123456789abcdef";

/// Everything but the unreserved characters as `%XX` (capital digits), one escape per UTF-8
/// byte: a space is `%20` (never `+`), a line break `%0A`, `é` is `%C3%A9`.
pub(super) fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3 / 2);
    for &b in text.as_bytes() {
        if unreserved(b) {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(UPPER[usize::from(b >> 4)]));
            out.push(char::from(UPPER[usize::from(b & 0x0F)]));
        }
    }
    out
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// `%XX` back to bytes, then to text. Anything else, `+` included, stays as it is. A `%` without
/// two hexadecimal digits after it is an error, and so are bytes that are not UTF-8.
pub(super) fn url_decode(text: &str) -> Result<String, TransformError> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'%' {
            let hi = bytes.get(i + 1).copied().and_then(hex_value);
            let lo = bytes.get(i + 2).copied().and_then(hex_value);
            let (Some(hi), Some(lo)) = (hi, lo) else {
                return Err(TransformError::InvalidPercent);
            };
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| TransformError::NotText)
}

/// The SHA-256 of the text's UTF-8 bytes: 64 lowercase hexadecimal digits.
pub(super) fn sha256_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut out = String::with_capacity(64);
    for b in &digest {
        out.push(char::from(LOWER[usize::from(b >> 4)]));
        out.push(char::from(LOWER[usize::from(b & 0x0F)]));
    }
    out
}

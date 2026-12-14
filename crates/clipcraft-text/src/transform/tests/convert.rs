use super::*;

fn run(t: Transform, text: &str) -> Result<String, TransformError> {
    t.try_apply(text, &Replace::default())
}

const SAMPLES: &[&str] = &[
    "",
    "a",
    "Hello, World!",
    "  spaces  and\ttabs ",
    "line one\nline two\r\nline three\r",
    "Olá, mundo! Ação é ß ẞ",
    "日本語のテキスト",
    "emoji 👍🏽 and 🇧🇷 and 👨‍👩‍👧",
    "100% sure? a=b&c=d+e/f?g#h",
    "%41 is not decoded when encoded: it is %25",
    "nul \u{0} and \u{7f} and \u{feff}",
];

#[test]
fn base64_round_trips() {
    for s in SAMPLES {
        let enc = run(Base64Encode, s).unwrap();
        assert!(
            enc.is_ascii() && !enc.contains(char::is_whitespace),
            "{enc:?}"
        );
        assert_eq!(run(Base64Decode, &enc).unwrap(), *s, "{s:?}");
    }
}

#[test]
fn base64_known_values() {
    assert_eq!(run(Base64Encode, "").unwrap(), "");
    assert_eq!(run(Base64Encode, "f").unwrap(), "Zg==");
    assert_eq!(run(Base64Encode, "fo").unwrap(), "Zm8=");
    assert_eq!(run(Base64Encode, "foo").unwrap(), "Zm9v");
    assert_eq!(run(Base64Encode, "Olá").unwrap(), "T2zDoQ==");
    assert_eq!(run(Base64Decode, "Zm9vYmFy").unwrap(), "foobar");
}

#[test]
fn base64_decode_is_forgiving_about_form_but_not_about_content() {
    // Missing padding, wrapped lines and the URL-safe alphabet are all read.
    assert_eq!(run(Base64Decode, "Zg").unwrap(), "f");
    assert_eq!(run(Base64Decode, "Zm9v\nYmFy\r\n").unwrap(), "foobar");
    assert_eq!(run(Base64Decode, "  Zm9vYg==  ").unwrap(), "foob");
    // "-" and "_" are the URL-safe forms of "+" and "/".
    assert_eq!(run(Base64Decode, "w6k_").unwrap(), "é?");
    assert_eq!(run(Base64Decode, "w6k/").unwrap(), "é?");
}

#[test]
fn base64_decode_refuses_what_is_not_base64() {
    for bad in ["not base64!", "Zm9v$", "Z", "Zm9vY", "Zg===", "=Zg", "é"] {
        assert_eq!(
            run(Base64Decode, bad),
            Err(TransformError::InvalidBase64),
            "{bad:?}"
        );
    }
}

#[test]
fn base64_decode_refuses_bytes_that_are_not_text() {
    // 0xFF 0xFE is not UTF-8: no replacement characters are pasted.
    assert_eq!(run(Base64Decode, "//4="), Err(TransformError::NotText));
    // A lone continuation byte, and a cut-off multi-byte character.
    assert_eq!(run(Base64Decode, "gA=="), Err(TransformError::NotText));
    assert_eq!(run(Base64Decode, "4pw="), Err(TransformError::NotText));
}

#[test]
fn url_encode_known_values() {
    assert_eq!(run(UrlEncode, "").unwrap(), "");
    assert_eq!(run(UrlEncode, "AZaz09-._~").unwrap(), "AZaz09-._~");
    assert_eq!(run(UrlEncode, "a b").unwrap(), "a%20b");
    assert_eq!(
        run(UrlEncode, "a+b&c=d/e?f#g").unwrap(),
        "a%2Bb%26c%3Dd%2Fe%3Ff%23g"
    );
    assert_eq!(run(UrlEncode, "100%").unwrap(), "100%25");
    assert_eq!(run(UrlEncode, "é").unwrap(), "%C3%A9");
    assert_eq!(run(UrlEncode, "x\r\ny").unwrap(), "x%0D%0Ay");
}

#[test]
fn url_encoding_round_trips() {
    for s in SAMPLES {
        let enc = run(UrlEncode, s).unwrap();
        assert!(
            enc.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~%".contains(&b)),
            "{enc:?}"
        );
        assert_eq!(run(UrlDecode, &enc).unwrap(), *s, "{s:?}");
    }
}

#[test]
fn url_decode_known_values() {
    assert_eq!(run(UrlDecode, "a%20b").unwrap(), "a b");
    assert_eq!(run(UrlDecode, "%c3%a9%C3%A9").unwrap(), "éé");
    // A plus is a plus: only a form turns it into a space.
    assert_eq!(run(UrlDecode, "a+b").unwrap(), "a+b");
    assert_eq!(run(UrlDecode, "100%25").unwrap(), "100%");
    assert_eq!(
        run(UrlDecode, "plain, no escapes").unwrap(),
        "plain, no escapes"
    );
    assert_eq!(run(UrlDecode, "").unwrap(), "");
    assert_eq!(run(UrlDecode, "ação%21").unwrap(), "ação!");
}

#[test]
fn url_decode_refuses_a_broken_escape() {
    for bad in ["%", "50%", "%4", "%zz", "%4g", "a%2", "100% sure", "%%41"] {
        assert_eq!(
            run(UrlDecode, bad),
            Err(TransformError::InvalidPercent),
            "{bad:?}"
        );
    }
}

#[test]
fn url_decode_refuses_bytes_that_are_not_text() {
    for bad in ["%FF", "%C3", "%80abc", "%E2%9C"] {
        assert_eq!(run(UrlDecode, bad), Err(TransformError::NotText), "{bad:?}");
    }
}

#[test]
fn sha256_known_values() {
    assert_eq!(
        run(Sha256, "").unwrap(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        run(Sha256, "abc").unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn sha256_is_lowercase_hex_of_a_fixed_length_of_the_exact_text() {
    for s in SAMPLES {
        let h = run(Sha256, s).unwrap();
        assert_eq!(h.len(), 64);
        assert!(
            h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
    }
    // Not trimmed or normalised: a trailing space or line break is part of the text.
    let plain = run(Sha256, "abc").unwrap();
    assert_ne!(plain, run(Sha256, "abc ").unwrap());
    assert_ne!(plain, run(Sha256, "abc\n").unwrap());
    assert_ne!(run(Sha256, "é").unwrap(), run(Sha256, "e\u{301}").unwrap());
}

#[test]
fn converters_ignore_the_replace_pair() {
    let r = Replace {
        find: "a".into(),
        with: "b".into(),
        regex: false,
    };
    assert_eq!(Base64Encode.try_apply("aaa", &r).unwrap(), "YWFh");
}

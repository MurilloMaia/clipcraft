use super::*;

/// Security review: an import file larger than the limit is refused before it is read.
#[test]
fn an_oversized_import_file_is_refused() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("import-size-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("big.json");
    std::fs::write(&p, format!("[{}]", " ".repeat(100))).unwrap();
    assert!(matches!(
        read_capped(&p, 50),
        Err(ImportError::TooLarge(102))
    ));
    assert_eq!(read_capped(&p, 102).unwrap().len(), 102);
    clipcraft_i18n::set_language(clipcraft_i18n::Language::English);
    assert_eq!(
        ImportError::TooLarge(300 * 1024 * 1024).to_string(),
        "That file is too large to import (300 MB; the most is 256 MB)."
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A PNG that is only a header claiming `w`×`h` pixels (enough for the size check).
fn png_header(w: u32, h: u32) -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for b in bytes {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = if c & 1 == 1 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &[0x78, 0x9c]);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Security review: many pictures that are each within the limit, but together would ask
/// for many gigabytes, make the import fail with a clear message (nothing is decoded).
#[test]
fn too_many_pixels_in_one_import_are_refused() {
    use base64::Engine;
    let side = 7000; // 49 million pixels: within MAX_PICTURE_PIXELS
    assert_eq!(png_pixels(&png_header(side, side)), Some(49_000_000));
    let file = |n: usize| {
        let png = base64::engine::general_purpose::STANDARD.encode(png_header(side, side));
        let snippets: Vec<serde_json::Value> = (0..n)
            .map(|i| {
                serde_json::json!({"id": i, "title": format!("p{i}"), "content": "",
                    "image": [side, side], PNG_KEY: png})
            })
            .collect();
        serde_json::json!([{"id": 1, "name": "Big", "enabled": true, "snippets": snippets}])
            .to_string()
    };
    // 20 × 49 = 980 million: fits. 21 × 49 = 1,029 million: refused.
    assert_eq!(parse_snippets(&file(20)).unwrap().pictures.len(), 20);
    let err = parse_snippets(&file(21)).unwrap_err();
    assert!(matches!(err, ImportError::TooManyPixels));
    clipcraft_i18n::set_language(clipcraft_i18n::Language::English);
    assert_eq!(
        err.to_string(),
        "The pictures in that file are too large to import together (the most is 1000 \
             million pixels in all)."
    );
}

#[test]
fn reads_clipy_snippet_export() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<folders>
  <folder>
    <title>python</title>
    <snippets>
      <snippet><title>main</title><content>if __name__ == "__main__":&#10;    main()</content></snippet>
      <snippet><title>a &amp; b</title><content>&lt;b&gt;</content></snippet>
    </snippets>
  </folder>
  <folder><title>personal-information</title><snippets></snippets></folder>
</folders>"#;
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"));
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("snippets.xml");
    std::fs::write(&p, xml).unwrap();
    let f = read_snippets_file(&p).unwrap().folders;
    assert_eq!(f.len(), 2);
    assert_eq!(f[0].name, "python");
    assert_eq!(f[0].snippets.len(), 2);
    assert_eq!(
        f[0].snippets[0].content,
        "if __name__ == \"__main__\":\n    main()"
    );
    assert_eq!(f[0].snippets[1].title, "a & b");
    assert_eq!(f[1].name, "personal-information");
}

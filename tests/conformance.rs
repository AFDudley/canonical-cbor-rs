//! Conformance tests for RFC 8949 §4.2 deterministic CBOR and strict RFC 4648 Base64.

use canonical_cbor::{
    decode_base64_any, decode_cbor, decode_cbor_prefix, encode_base64_std, encode_base64_url_nopad,
    encode_canonical_cbor, CborError, CborVal,
};

fn text(s: &str) -> CborVal {
    CborVal::Text(s.to_owned())
}

/// `levels` nested one-element arrays around a `null`, so `levels + 1` nesting levels.
fn nested_arrays(levels: usize) -> Vec<u8> {
    let mut bytes = vec![0x81; levels];
    bytes.push(0xf6);
    bytes
}

#[test]
fn rfc8949_vectors_encode_and_decode() {
    let vectors: Vec<(CborVal, Vec<u8>)> = vec![
        (CborVal::Uint(0), vec![0x00]),
        (CborVal::Uint(23), vec![0x17]),
        (CborVal::Uint(24), vec![0x18, 0x18]),
        (CborVal::Uint(255), vec![0x18, 0xff]),
        (CborVal::Uint(256), vec![0x19, 0x01, 0x00]),
        (CborVal::Uint(65_535), vec![0x19, 0xff, 0xff]),
        (CborVal::Uint(65_536), vec![0x1a, 0, 1, 0, 0]),
        (CborVal::Uint(4_294_967_295), vec![0x1a, 0xff, 0xff, 0xff, 0xff]),
        (CborVal::Uint(4_294_967_296), vec![0x1b, 0, 0, 0, 1, 0, 0, 0, 0]),
        (CborVal::Uint(u64::MAX), [&[0x1b][..], &[0xff; 8]].concat()),
        (CborVal::Neg(0), vec![0x20]),
        (CborVal::Neg(99), vec![0x38, 0x63]),
        (CborVal::Neg(u64::MAX), [&[0x3b][..], &[0xff; 8]].concat()),
        (CborVal::Bytes(vec![]), vec![0x40]),
        (CborVal::Bytes(vec![1, 2, 3, 4]), vec![0x44, 1, 2, 3, 4]),
        (text(""), vec![0x60]),
        (text("\u{6c34}"), vec![0x63, 0xe6, 0xb0, 0xb4]),
        (CborVal::Array(vec![]), vec![0x80]),
        (
            CborVal::Array(vec![CborVal::Uint(1), CborVal::Array(vec![CborVal::Uint(2)])]),
            vec![0x82, 0x01, 0x81, 0x02],
        ),
        (CborVal::Map(vec![]), vec![0xa0]),
        (
            CborVal::Map(vec![(text("a"), CborVal::Uint(1)), (text("b"), CborVal::Null)]),
            vec![0xa2, 0x61, b'a', 0x01, 0x61, b'b', 0xf6],
        ),
        (CborVal::Bool(false), vec![0xf4]),
        (CborVal::Bool(true), vec![0xf5]),
        (CborVal::Null, vec![0xf6]),
    ];
    for (val, bytes) in vectors {
        assert_eq!(encode_canonical_cbor(&val), bytes, "encode {val:?}");
        assert_eq!(decode_cbor(&bytes), Ok(val), "decode {bytes:02x?}");
    }
}

#[test]
fn lengths_at_every_head_width_round_trip() {
    for len in [0, 23, 24, 255, 256, 65_535, 65_536] {
        let items = CborVal::Array(vec![CborVal::Null; len]);
        for val in [CborVal::Bytes(vec![7; len]), text(&"x".repeat(len)), items] {
            assert_eq!(decode_cbor(&encode_canonical_cbor(&val)), Ok(val), "length {len}");
        }
    }
}

#[test]
fn nested_cose_key_and_metadata_document_is_a_fixed_point() {
    let doc = CborVal::Map(vec![
        (text("version"), CborVal::Uint(1)),
        (
            text("keys"),
            CborVal::Array(vec![CborVal::Map(vec![
                (CborVal::Neg(2), CborVal::Bytes(vec![0xaa; 32])),
                (CborVal::Neg(1), CborVal::Bytes(vec![0xbb; 32])),
                (CborVal::Neg(0), CborVal::Uint(1)),
                (CborVal::Uint(3), CborVal::Neg(6)),
                (CborVal::Uint(1), CborVal::Uint(2)),
            ])]),
        ),
        (text("active"), CborVal::Bool(true)),
        (text("meta"), CborVal::Map(vec![(text("tag"), text("ec2")), (text("id"), CborVal::Uint(42))])),
    ]);
    let encoded = encode_canonical_cbor(&doc);
    let decoded = decode_cbor(&encoded).expect("decode canonical document");
    assert!(matches!(decoded, CborVal::Map(_)));
    assert_eq!(encode_canonical_cbor(&decoded), encoded);
}

#[test]
fn map_keys_sort_by_encoded_length_then_bytes() {
    let keys = ["earth", "wind", "ice", "fire", "b", "a", ""];
    let map = CborVal::Map(keys.iter().map(|k| (text(k), CborVal::Null)).collect());
    let sorted = ["", "a", "b", "ice", "fire", "wind", "earth"];
    let want = CborVal::Map(sorted.iter().map(|k| (text(k), CborVal::Null)).collect());
    assert_eq!(decode_cbor(&encode_canonical_cbor(&map)), Ok(want));

    // RFC 8949 §4.2.3 length-first sorting across major types:
    // 10 (0x0a), 100 (0x18 0x64), -1 (0x20), "z" (0x61 0x7a), "aa" (0x62 0x61 0x61),
    // [100] (0x81 0x18 0x64), [-1] (0x81 0x20), false (0xf4)
    // Length 1: 0x0a (10), 0x20 (-1), 0xf4 (false)
    // Length 2: 0x18 0x64 (100), 0x61 0x7a ("z"), 0x81 0x20 ([-1])
    // Length 3: 0x62 0x61 0x61 ("aa"), 0x81 0x18 0x64 ([100])
    let mixed = CborVal::Map(vec![
        (CborVal::Array(vec![CborVal::Uint(100)]), CborVal::Null),
        (text("aa"), CborVal::Null),
        (CborVal::Bool(false), CborVal::Null),
        (CborVal::Uint(100), CborVal::Null),
        (CborVal::Neg(0), CborVal::Null),
        (text("z"), CborVal::Null),
        (CborVal::Array(vec![CborVal::Neg(0)]), CborVal::Null),
        (CborVal::Uint(10), CborVal::Null),
    ]);
    let mixed_want = CborVal::Map(vec![
        (CborVal::Uint(10), CborVal::Null),
        (CborVal::Neg(0), CborVal::Null),
        (CborVal::Bool(false), CborVal::Null),
        (CborVal::Uint(100), CborVal::Null),
        (text("z"), CborVal::Null),
        (CborVal::Array(vec![CborVal::Neg(0)]), CborVal::Null),
        (text("aa"), CborVal::Null),
        (CborVal::Array(vec![CborVal::Uint(100)]), CborVal::Null),
    ]);
    assert_eq!(decode_cbor(&encode_canonical_cbor(&mixed)), Ok(mixed_want));

    // COSE EC2 key labels: 1, 3, -1, -2, -3 are already in canonical order.
    let labels = [
        CborVal::Uint(1),
        CborVal::Uint(3),
        CborVal::Neg(0),
        CborVal::Neg(1),
        CborVal::Neg(2),
    ];
    let cose = CborVal::Map(labels.into_iter().rev().map(|k| (k, CborVal::Null)).collect());
    let bytes = [0xa5, 0x01, 0xf6, 0x03, 0xf6, 0x20, 0xf6, 0x21, 0xf6, 0x22, 0xf6];
    assert_eq!(encode_canonical_cbor(&cose), bytes);
}

#[test]
fn refuses_malformed_and_non_canonical_input() {
    use CborError::*;
    let cases: &[(&[u8], CborError)] = &[
        // Non-minimal integer and length heads.
        (&[0x18, 0x17], NonCanonical),
        (&[0x19, 0x00, 0xff], NonCanonical),
        (&[0x1a, 0, 0, 0xff, 0xff], NonCanonical),
        (&[0x1b, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff], NonCanonical),
        (&[0x58, 0x01, 0xaa], NonCanonical),
        (&[0x81, 0x18, 0x00], NonCanonical),
        // Unsorted keys, at the root and nested; then duplicate keys.
        (&[0xa2, 0x61, b'b', 0x01, 0x61, b'a', 0x02], NonCanonical),
        (&[0xa2, 0x62, b'a', b'a', 0x01, 0x61, b'b', 0x02], NonCanonical),
        (&[0x81, 0xa2, 0x02, 0xf6, 0x01, 0xf6], NonCanonical),
        (&[0xa2, 0x61, b'a', 0x01, 0x61, b'a', 0x02], DuplicateKey),
        (&[0xa3, 0x01, 0xf6, 0x02, 0xf6, 0x01, 0xf6], NonCanonical),
        // Truncation, including lengths far beyond the input.
        (&[], UnexpectedEof),
        (&[0x19, 0x01], UnexpectedEof),
        (&[0x42, 0x00], UnexpectedEof),
        (&[0x82, 0x00], UnexpectedEof),
        (&[0xa1, 0x00], UnexpectedEof),
        (&[0x5b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff], UnexpectedEof),
        (&[0x9b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff], UnexpectedEof),
        (&[0xbb, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff], UnexpectedEof),
        // Indefinite lengths, reserved heads, tags, floats, other simple values.
        (&[0x5f, 0x41, 0x00, 0xff], UnsupportedMajor),
        (&[0x7f, 0xff], UnsupportedMajor),
        (&[0x9f, 0xff], UnsupportedMajor),
        (&[0xbf, 0xff], UnsupportedMajor),
        (&[0x1c], UnsupportedMajor),
        (&[0xc0, 0x00], UnsupportedMajor),
        (&[0xf9, 0x3c, 0x00], UnsupportedMajor),
        (&[0xf7], UnsupportedMajor),
        (&[0xf8, 0x15], UnsupportedMajor),
        (&[0x62, 0xc3, 0x28], InvalidUtf8),
        (&[0x00, 0x00], TrailingBytes),
    ];
    for (bytes, want) in cases {
        assert_eq!(decode_cbor(bytes), Err(*want), "{bytes:02x?}");
    }
}

#[test]
fn prefix_decoder_reports_consumed_length() {
    // A COSE-like map followed by unrelated extension bytes, as in WebAuthn authData.
    let bytes = [0xa1, 0x21, 0x42, 0xaa, 0xbb, 0xa0, 0xff];
    let map = CborVal::Map(vec![(CborVal::Neg(1), CborVal::Bytes(vec![0xaa, 0xbb]))]);
    assert_eq!(decode_cbor_prefix(&bytes), Ok((map, 5)));
    assert_eq!(decode_cbor(&bytes), Err(CborError::TrailingBytes));
    assert_eq!(decode_cbor_prefix(&[0x18, 0x01, 0x00]), Err(CborError::NonCanonical));
}

#[test]
fn nesting_is_capped_at_64_levels() {
    assert!(decode_cbor(&nested_arrays(63)).is_ok());
    assert_eq!(decode_cbor(&nested_arrays(64)), Err(CborError::DepthExceeded));
    assert_eq!(decode_cbor(&nested_arrays(1_000_000)), Err(CborError::DepthExceeded));
    let nested_maps = |n: usize| [[0xa1, 0x00].repeat(n), vec![0xf6]].concat();
    assert!(decode_cbor(&nested_maps(63)).is_ok());
    assert_eq!(decode_cbor(&nested_maps(64)), Err(CborError::DepthExceeded));
}

/// Every input of up to two bytes, and every head byte with a fixed tail: whatever decodes must
/// re-encode to exactly the bytes consumed.
#[test]
fn accepted_input_is_always_its_own_encoding() {
    let two = (0..=0xffff_u16).map(|n| n.to_be_bytes().to_vec());
    let tailed = (0..=0xff_u8).flat_map(|b| {
        [[0u8; 9], [1; 9], [0x61; 9], [0xff; 9]].map(|tail| [&[b][..], &tail].concat())
    });
    let mut accepted = 0;
    for bytes in two.chain(tailed) {
        if let Ok((val, used)) = decode_cbor_prefix(&bytes) {
            assert_eq!(encode_canonical_cbor(&val), bytes[..used], "{bytes:02x?}");
            accepted += 1;
        }
    }
    assert!(accepted > 10_000, "only {accepted} inputs accepted");
}

#[test]
fn base64_rfc4648_vectors() {
    let vectors = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];
    for (plain, std) in vectors {
        let bare = std.trim_end_matches('=');
        assert_eq!(encode_base64_std(plain.as_bytes()), std);
        assert_eq!(encode_base64_url_nopad(plain.as_bytes()), bare);
        assert_eq!(decode_base64_any(std), Ok(plain.as_bytes().to_vec()));
        assert_eq!(decode_base64_any(bare), Ok(plain.as_bytes().to_vec()));
    }
}

#[test]
fn base64_std_and_url_agree_on_all_byte_values() {
    assert_eq!(encode_base64_std(&[0xfb, 0xff, 0xfe, 0xff]), "+//+/w==");
    assert_eq!(encode_base64_url_nopad(&[0xfb, 0xff, 0xfe, 0xff]), "-__-_w");
    let bytes: Vec<u8> = (0..=255).rev().chain(0..=255).collect();
    for len in 0..=bytes.len() {
        let input = &bytes[..len];
        let std = encode_base64_std(input);
        let url_padded = std.replace('+', "-").replace('/', "_");
        let url = encode_base64_url_nopad(input);
        assert_eq!(url, url_padded.trim_end_matches('='));
        for form in [&std, std.trim_end_matches('='), &url_padded, &url] {
            assert_eq!(decode_base64_any(form).as_deref(), Ok(input), "{form}");
        }
    }
}

#[test]
fn base64_refuses_non_canonical_input() {
    let bad = [
        "Zh==", "Zh", "Zm9=", "Zm9", // non-zero trailing bits
        "Z", "Zm9vY", "Zg=", "Zg===", "Zm8==", "Zm9v=", "Zm9v====", "=", "====", // length, padding
        "Zg==Zg==", "Z=g=", "Zm9v\n", " Zm9v", "Zm*v", "Zm\u{e9}v", "\u{0}\u{0}\u{0}\u{0}",
        "+/-_", "-_+/", // mixed alphabets
    ];
    for input in bad {
        assert_eq!(decode_base64_any(input), Err(CborError::NonCanonical), "{input:?}");
    }
}

#[test]
fn error_implements_display_and_std_error() {
    let all = [
        CborError::UnexpectedEof,
        CborError::TrailingBytes,
        CborError::UnsupportedMajor,
        CborError::NonCanonical,
        CborError::DepthExceeded,
        CborError::InvalidUtf8,
        CborError::DuplicateKey,
    ];
    for err in all {
        let rendered = err.to_string();
        assert!(!rendered.is_empty(), "{err:?} has empty Display");
        let boxed: Box<dyn std::error::Error> = Box::new(err);
        assert_eq!(boxed.to_string(), rendered);
    }
}

//! Demonstrates RFC 8949 §4.2 deterministic CBOR encoding, length-first map key
//! sorting, prefix decoding, and refusal of non-canonical input.

use canonical_cbor::{
    decode_cbor, decode_cbor_prefix, encode_canonical_cbor, CborError, CborVal,
};

fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn build_roundtrip_report() -> Result<String, CborError> {
    // Provide keys out of order: the encoder sorts by (encoded_len, encoded_bytes).
    let input = CborVal::Map(vec![
        (CborVal::Text("earth".into()), CborVal::Uint(1)),
        (CborVal::Text("wind".into()), CborVal::Uint(2)),
        (CborVal::Text("ice".into()), CborVal::Uint(3)),
        (CborVal::Text("b".into()), CborVal::Bool(false)),
        (CborVal::Text("a".into()), CborVal::Bool(true)),
        (CborVal::Text("".into()), CborVal::Null),
    ]);

    let encoded = encode_canonical_cbor(&input);
    let decoded = decode_cbor(&encoded)?;

    // Re-encoding a decoded value is always byte-identical.
    assert_eq!(encode_canonical_cbor(&decoded), encoded);

    // Prefix decoding handles a canonical CBOR item followed by trailing bytes.
    let mut stream = encoded.clone();
    stream.extend_from_slice(&[0xca, 0xfe]);
    let (prefix_val, consumed) = decode_cbor_prefix(&stream)?;
    assert_eq!(prefix_val, decoded);
    assert_eq!(consumed, encoded.len());

    // Refusal of non-canonical bytes:
    let overlong_uint = [0x18, 0x17]; // 23 encoded with 1-byte uint instead of 0x17
    let unsorted_map = [0xa2, 0x61, b'b', 0x01, 0x61, b'a', 0x02];
    let duplicate_key = [0xa2, 0x61, b'a', 0x01, 0x61, b'a', 0x02];

    let lines = [
        format!(
            "Canonical CBOR ({} bytes): {}",
            encoded.len(),
            format_hex(&encoded)
        ),
        format!("Decoded canonical map: {decoded:?}"),
        format!(
            "Prefix decoded {} bytes; {} trailing bytes left untouched",
            consumed,
            stream.len() - consumed
        ),
        format!("Overlong uint [18 17] -> {:?}", decode_cbor(&overlong_uint)),
        format!("Unsorted map          -> {:?}", decode_cbor(&unsorted_map)),
        format!("Duplicate key         -> {:?}", decode_cbor(&duplicate_key)),
    ];

    assert_eq!(decode_cbor(&overlong_uint), Err(CborError::NonCanonical));
    assert_eq!(decode_cbor(&unsorted_map), Err(CborError::NonCanonical));
    assert_eq!(decode_cbor(&duplicate_key), Err(CborError::DuplicateKey));

    Ok(lines.join("\n"))
}

fn main() -> Result<(), CborError> {
    let report = build_roundtrip_report()?;
    println!("{report}");
    Ok(())
}

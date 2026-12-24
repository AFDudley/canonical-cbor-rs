//! Demonstrates RFC 4648 standard Base64, URL-safe unpadded Base64URL, and
//! strict canonical decoding.

use canonical_cbor::{
    decode_base64_any, encode_base64_std, encode_base64_url_nopad, CborError,
};

fn main() -> Result<(), CborError> {
    let payload: &[u8] = &[0xfb, 0xff, 0xfe, 0xff];

    let std_encoded = encode_base64_std(payload);
    let url_encoded = encode_base64_url_nopad(payload);

    println!("Standard Base64 (padded):    {std_encoded}");
    println!("Base64URL (unpadded):        {url_encoded}");

    assert_eq!(decode_base64_any(&std_encoded)?, payload);
    assert_eq!(decode_base64_any(&url_encoded)?, payload);
    assert_eq!(decode_base64_any(std_encoded.trim_end_matches('='))?, payload);

    // Non-canonical inputs are rejected strictly:
    let non_zero_pad_bits = "Zh=="; // 'h' sets unused low bits compared to "Zg==" ("f")
    let mixed_alphabet = "+/-_";
    let bad_padding = "Zg=";

    println!(
        "Non-zero trailing bits ({non_zero_pad_bits:?}) -> {:?}",
        decode_base64_any(non_zero_pad_bits)
    );
    println!(
        "Mixed alphabet ({mixed_alphabet:?})         -> {:?}",
        decode_base64_any(mixed_alphabet)
    );
    println!(
        "Malformed padding ({bad_padding:?})         -> {:?}",
        decode_base64_any(bad_padding)
    );

    assert_eq!(decode_base64_any(non_zero_pad_bits), Err(CborError::NonCanonical));
    assert_eq!(decode_base64_any(mixed_alphabet), Err(CborError::NonCanonical));
    assert_eq!(decode_base64_any(bad_padding), Err(CborError::NonCanonical));

    Ok(())
}

//! Zero-dependency, `#![forbid(unsafe_code)]` RFC 8949 §4.2 deterministic CBOR
//! and strict canonical RFC 4648 Base64 / Base64URL codec.
//!
//! The core codec module ([`codec`]) is emitted deterministically from a
//! self-contained Lean 4 AST emitter with kernel-checked safety and
//! declaration-completeness certificates (`safeModule_no_unsafe`, `ModuleCert`).
//!
//! # Canonical CBOR guarantees
//!
//! - **Shortest integer and length encodings:** integers and container lengths
//!   must use the minimal head width required by RFC 8949 §4.2.1.
//! - **Length-first, then bytewise map key ordering:** [`encode_canonical_cbor`]
//!   sorts map entries by `(encoded_key.len(), encoded_key)`.
//! - **Parse-and-re-encode verification:** [`decode_cbor_prefix`] and
//!   [`decode_cbor`] decode an item, re-encode it canonically, and return
//!   [`CborError::NonCanonical`] if the re-encoding differs by even a single byte.
//! - **Strict subset:** indefinite lengths, tags (major 6), floats, and simple
//!   values other than `false`, `true`, and `null` are rejected with
//!   [`CborError::UnsupportedMajor`].
//! - **Bounded recursion:** nesting is capped at 64 levels (root is level 1),
//!   returning [`CborError::DepthExceeded`] beyond that limit.
//!
//! # Quick start
//!
//! ```
//! use canonical_cbor::{
//!     decode_cbor, decode_cbor_prefix, encode_canonical_cbor, CborError, CborVal,
//! };
//!
//! // Map keys are sorted canonically by encoded byte length, then bytewise.
//! let map = CborVal::Map(vec![
//!     (CborVal::Text("long".into()), CborVal::Uint(2)),
//!     (CborVal::Text("b".into()), CborVal::Bool(true)),
//!     (CborVal::Text("a".into()), CborVal::Uint(1)),
//! ]);
//! let bytes = encode_canonical_cbor(&map);
//! let decoded = decode_cbor(&bytes)?;
//! assert_eq!(
//!     decoded,
//!     CborVal::Map(vec![
//!         (CborVal::Text("a".into()), CborVal::Uint(1)),
//!         (CborVal::Text("b".into()), CborVal::Bool(true)),
//!         (CborVal::Text("long".into()), CborVal::Uint(2)),
//!     ])
//! );
//!
//! // Non-canonical encodings (such as overlong uint 23 = 0x18 0x17) are refused.
//! assert_eq!(decode_cbor(&[0x18, 0x17]), Err(CborError::NonCanonical));
//!
//! // Prefix decoding supports framed formats (e.g. COSE / WebAuthn authData).
//! let mut framed = bytes.clone();
//! framed.extend_from_slice(&[0xde, 0xad]);
//! let (prefix_val, consumed) = decode_cbor_prefix(&framed)?;
//! assert_eq!(prefix_val, decoded);
//! assert_eq!(consumed, bytes.len());
//! # Ok::<(), CborError>(())
//! ```
//!
//! # Strict RFC 4648 Base64 / Base64URL
//!
//! ```
//! use canonical_cbor::{
//!     decode_base64_any, encode_base64_std, encode_base64_url_nopad, CborError,
//! };
//!
//! let raw = [0xfb, 0xff, 0xfe, 0xff];
//! let std_b64 = encode_base64_std(&raw);
//! let url_b64 = encode_base64_url_nopad(&raw);
//! assert_eq!(std_b64, "+//+/w==");
//! assert_eq!(url_b64, "-__-_w");
//! assert_eq!(decode_base64_any(&std_b64)?, raw);
//! assert_eq!(decode_base64_any(&url_b64)?, raw);
//!
//! // Non-zero trailing bits or mixed alphabets are rejected.
//! assert_eq!(decode_base64_any("Zh=="), Err(CborError::NonCanonical));
//! # Ok::<(), CborError>(())
//! ```

#![forbid(unsafe_code)]

/// Lean-emitted canonical CBOR and Base64 codec implementation.
pub mod codec;

pub use codec::{
    decode_base64_any, decode_cbor, decode_cbor_prefix, encode_base64_std, encode_base64_url_nopad,
    encode_canonical_cbor, CborError, CborVal,
};

impl core::fmt::Display for CborError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let msg = match self {
            Self::UnexpectedEof => "unexpected end of input",
            Self::TrailingBytes => "trailing bytes after canonical CBOR item",
            Self::UnsupportedMajor => "unsupported CBOR major type, tag, float, or simple value",
            Self::NonCanonical => "input is not in canonical form",
            Self::DepthExceeded => "CBOR nesting depth exceeded 64 levels",
            Self::InvalidUtf8 => "CBOR text string is not valid UTF-8",
            Self::DuplicateKey => "CBOR map contains duplicate keys",
        };
        f.write_str(msg)
    }
}

impl std::error::Error for CborError {}

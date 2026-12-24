# canonical-cbor

Zero-dependency, `#![forbid(unsafe_code)]` Rust implementation of **RFC 8949 §4.2 deterministic CBOR** and **strict canonical RFC 4648 Base64 / Base64URL**, with its core module (`src/codec.rs`) emitted deterministically from a self-contained **Lean 4** AST emitter with kernel-checked certificates.

## Why RFC 8949 §4.2 deterministic CBOR?

Signed messages, content-addressed blobs, COSE keys, WebAuthn credentials, and cryptographic commitments require a **1-to-1 bijection** between semantic values and their serialized bytes. General CBOR permits multiple encodings of the same value (non-minimal integer widths, arbitrary map key order, indefinite-length containers), which creates signature malleability and hash divergence.

`canonical-cbor` eliminates that entire class of ambiguity by construction:

- **Canonical encoding:** minimal integer/length widths and **length-first, then bytewise** map key sorting (`(encoded_key.len(), encoded_key)` per RFC 8949 §4.2.3).
- **Round-trip canonical decoding:** both the CBOR and Base64 decoders parse, re-encode canonically, and reject any input that differs by even one byte (`CborError::NonCanonical`). Integer widths, key ordering, padding length, and zero trailing bits cannot drift between encoder and decoder.
- **Prefix decoding:** `decode_cbor_prefix` returns `(CborVal, usize)` for framed protocols (such as WebAuthn `authData` or streaming CBOR) while enforcing identical canonicality on the consumed prefix.

## Installation

Add `canonical-cbor` to your `Cargo.toml` (MSRV: Rust 1.87, zero external dependencies):

```toml
[dependencies]
canonical-cbor = { git = "https://github.com/AFDudley/canonical-cbor-rs" }
```

## Quick start

### Deterministic CBOR round-trip

```rust
use canonical_cbor::{
    decode_cbor, decode_cbor_prefix, encode_canonical_cbor, CborError, CborVal,
};

let map = CborVal::Map(vec![
    (CborVal::Text("earth".into()), CborVal::Uint(1)),
    (CborVal::Text("a".into()), CborVal::Bool(true)),
    (CborVal::Text("".into()), CborVal::Null),
]);

// Keys are sorted by (encoded_len, encoded_bytes): "", "a", "earth".
let bytes = encode_canonical_cbor(&map);
let decoded = decode_cbor(&bytes)?;
assert_eq!(encode_canonical_cbor(&decoded), bytes);

// Overlong integers and unsorted maps are refused:
assert_eq!(decode_cbor(&[0x18, 0x17]), Err(CborError::NonCanonical));
assert_eq!(
    decode_cbor(&[0xa2, 0x61, b'b', 0x01, 0x61, b'a', 0x02]),
    Err(CborError::NonCanonical)
);

// Prefix decoding for framed payloads:
let mut framed = bytes.clone();
framed.extend_from_slice(&[0xde, 0xad]);
let (val, consumed) = decode_cbor_prefix(&framed)?;
assert_eq!(val, decoded);
assert_eq!(consumed, bytes.len());
# Ok::<(), CborError>(())
```

### Strict RFC 4648 Base64 / Base64URL

```rust
use canonical_cbor::{
    decode_base64_any, encode_base64_std, encode_base64_url_nopad, CborError,
};

let bytes = [0xfb, 0xff, 0xfe, 0xff];
assert_eq!(encode_base64_std(&bytes), "+//+/w==");
assert_eq!(encode_base64_url_nopad(&bytes), "-__-_w");

assert_eq!(decode_base64_any("+//+/w==")?, bytes);
assert_eq!(decode_base64_any("-__-_w")?, bytes);

// Non-zero trailing bits, bad padding, and mixed alphabets are refused:
assert_eq!(decode_base64_any("Zh=="), Err(CborError::NonCanonical));
assert_eq!(decode_base64_any("+/-_"), Err(CborError::NonCanonical));
# Ok::<(), CborError>(())
```

Run the included examples:

```bash
cargo run --example roundtrip
cargo run --example base64
```

## API summary

| Item | Description |
| --- | --- |
| `CborVal` | Closed data model: `Uint(u64)`, `Neg(u64)` (represents `-1 - n`), `Bytes(Vec<u8>)`, `Text(String)`, `Array(Vec<CborVal>)`, `Map(Vec<(CborVal, CborVal)>)`, `Bool(bool)`, `Null` |
| `CborError` | `UnexpectedEof`, `TrailingBytes`, `UnsupportedMajor`, `NonCanonical`, `DepthExceeded`, `InvalidUtf8`, `DuplicateKey` (implements `Display` and `std::error::Error`) |
| `encode_canonical_cbor(&CborVal) -> Vec<u8>` | Deterministic RFC 8949 §4.2 encoder with length-first, bytewise map key sorting |
| `decode_cbor_prefix(&[u8]) -> Result<(CborVal, usize), CborError>` | Strict canonical prefix decoder returning the value and exact byte count consumed |
| `decode_cbor(&[u8]) -> Result<CborVal, CborError>` | Strict canonical full-buffer decoder (rejects trailing bytes with `TrailingBytes`) |
| `encode_base64_std(&[u8]) -> String` | Standard RFC 4648 §4 Base64 with `=` padding |
| `encode_base64_url_nopad(&[u8]) -> String` | URL-safe RFC 4648 §5 Base64URL without padding |
| `decode_base64_any(&str) -> Result<Vec<u8>, CborError>` | Strict canonical decoder accepting standard or URL-safe Base64 (padded or unpadded, never mixed) |

## Security guarantees & limits

- **`#![forbid(unsafe_code)]`**: crate-wide compile-time prohibition on `unsafe`, paired with the Lean theorem `safeModule_no_unsafe` over the emitted Rust AST.
- **Zero dependencies**: no transitive supply-chain surface.
- **64-level nesting cap**: the root item is level 1; any structure nested deeper than 64 levels returns `CborError::DepthExceeded` without risking stack exhaustion.
- **Allocation safety on crafted lengths**: byte/text slices are split directly from the input slice (`slice::split_off`), and containers decode element-by-element without pre-allocating untrusted lengths.
- **Strict subset**: indefinite-length items, CBOR tags (major 6), floating-point numbers, and simple values other than `false`, `true`, and `null` return `CborError::UnsupportedMajor`.
- **Duplicate key rejection**: adjacent duplicate keys return `CborError::DuplicateKey`; non-adjacent duplicates fail canonical ordering with `CborError::NonCanonical`.
- **Total encoder note**: `encode_canonical_cbor` is total; if given a `CborVal::Map` with duplicate keys, it produces bytes that `decode_cbor` will reject.

## Lean 4 emitter & drift verification

`src/codec.rs` is generated directly from the Lean 4 package in [`lean/`](lean/):

- [`lean-rust-ast`](https://github.com/AFDudley/lean-rust-ast) (pinned in [`lean/lakefile.toml`](lean/lakefile.toml)) — typed Rust AST, pure line renderer, `safeModule_no_unsafe` theorem, and `ModuleCert` declaration-completeness certificate (`ModuleCert.no_unsafe_lines`, `ModuleCert.required_rendered`, `ModuleCert.required_in_rendered`).
- [`lean/CanonicalCbor/CborEmitter.lean`](lean/CanonicalCbor/CborEmitter.lean) — defines `cborModule` and kernel-checked `cborModuleCert`.
- [`lean/Main.lean`](lean/Main.lean) — CLI executable `emit-cbor` supporting `--write <path>` and `--check <path>`.

To build the Lean 4 package and verify `src/codec.rs` is byte-identical to the emitter output:

```bash
(cd lean && lake build)
./scripts/verify_emit.sh
```

To regenerate `src/codec.rs` after modifying the Lean emitter:

```bash
(cd lean && lake exe emit-cbor --write ../src/codec.rs)
```

## License

Copyright (c) 2026 Arthur Frederick Dudley. All rights reserved.

If you would like to request a different license, please open an issue or contact the author directly.

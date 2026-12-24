import CanonicalCbor.CborEmitter

open CanonicalCbor.CborEmitter

private def checkFile (path : String) (expected : ByteArray) : IO UInt32 := do
  let actual ←
    try
      pure (some (← IO.FS.readBinFile path))
    catch e =>
      match e with
      | .noFileOrDirectory .. =>
          IO.eprintln s!"DRIFT: {path} does not exist"
      | _ =>
          IO.eprintln s!"DRIFT: could not read {path}: {e}"
      pure none
  match actual with
  | none => pure 1
  | some bytes =>
      if bytes == expected then
        IO.println s!"OK: {path} is byte-identical to Lean emitter output ({expected.size} bytes)"
        pure 0
      else
        IO.eprintln s!"DRIFT: {path} differs from Lean emitter output (actual {bytes.size} bytes, expected {expected.size} bytes)"
        IO.eprintln "Run `(cd lean && lake exe emit-cbor --write ../src/codec.rs)` to regenerate."
        pure 1

def main (args : List String) : IO UInt32 := do
  -- Reference the kernel-checked certificate in the executable entrypoint.
  let _cert := cborModuleCert
  let usage :=
    "Usage:\n  emit-cbor --check <path>   Verify <path> is byte-identical to emitted Rust\n  emit-cbor --write <path>   Write emitted Rust to <path>\n  emit-cbor                  Print emitted Rust to stdout"
  let expected := renderedCodec.toUTF8
  match args with
  | [] =>
      IO.print renderedCodec
      pure 0
  | ["--write", path] | ["-o", path] =>
      IO.FS.writeBinFile path expected
      IO.println s!"Wrote {path} ({expected.size} bytes)"
      pure 0
  | ["--check", path] =>
      checkFile path expected
  | ["--help"] | ["-h"] =>
      IO.println usage
      pure 0
  | _ =>
      IO.eprintln usage
      pure 2

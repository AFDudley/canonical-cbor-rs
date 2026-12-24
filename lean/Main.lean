import CanonicalCbor.CborEmitter

open CanonicalCbor.CborEmitter

private def usage : String :=
  "Usage:\n  emit-cbor --check <path>   Verify <path> is byte-identical to emitted Rust\n  emit-cbor --write <path>   Write emitted Rust to <path>\n  emit-cbor                  Print emitted Rust to stdout"

def main (args : List String) : IO UInt32 := do
  -- Reference the kernel-checked certificate in the executable entrypoint.
  let _cert := cborModuleCert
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
      let fp : System.FilePath := path
      if !(← fp.pathExists) then
        IO.eprintln s!"DRIFT: {path} does not exist"
        return 1
      let actual ← IO.FS.readBinFile fp
      if actual == expected then
        IO.println s!"OK: {path} is byte-identical to Lean emitter output ({expected.size} bytes)"
        pure 0
      else
        IO.eprintln s!"DRIFT: {path} differs from Lean emitter output (actual {actual.size} bytes, expected {expected.size} bytes)"
        IO.eprintln "Run `(cd lean && lake exe emit-cbor --write ../src/codec.rs)` to regenerate."
        pure 1
  | ["--help"] | ["-h"] =>
      IO.println usage
      pure 0
  | _ =>
      IO.eprintln usage
      pure 2

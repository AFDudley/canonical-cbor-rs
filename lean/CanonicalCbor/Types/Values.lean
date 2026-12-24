/-!
  Validated atomic value wrappers (`CanonicalCbor.Types.Values`).

  These single-constructor structures use `private mk` and carry proof witnesses
  for their domain invariants so invalid raw values cannot be constructed.
-/

namespace CanonicalCbor.Types.Values

/-- Non-empty string carrier used for Rust identifiers, header lines, and literals. -/
structure NonEmptyText where
  private mk ::
  raw   : String
  valid : raw ≠ ""
  deriving Repr, DecidableEq

namespace NonEmptyText

/-- Parse a runtime `String` into `NonEmptyText`. -/
def parse (s : String) : Option NonEmptyText :=
  if h : s ≠ "" then some ⟨s, h⟩ else none

/-- Construct a `NonEmptyText` from a string literal checked at elaboration time. -/
def ofLiteral (s : String) (h : s ≠ "" := by decide) : NonEmptyText :=
  ⟨s, h⟩

instance : ToString NonEmptyText := ⟨fun t => t.raw⟩
instance : BEq NonEmptyText := ⟨fun a b => a.raw == b.raw⟩

/-- `NonEmptyText` compares by `raw`, so its `BEq` is lawful; makes name membership decidable. -/
instance : LawfulBEq NonEmptyText where
  rfl {a} := beq_self_eq_true a.raw
  eq_of_beq {a b} h := by
    cases a
    cases b
    cases eq_of_beq (α := String) h
    rfl

end NonEmptyText

end CanonicalCbor.Types.Values

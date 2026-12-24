/-!
  Closed, typed Rust AST, pure line renderer, and kernel-checked module certificates
  (`CanonicalCbor.RustAst`).

  Items are built from typed AST nodes instead of concatenated source templates.
  `safeModule_no_unsafe` proves that a module of safe items renders no line opening
  an `unsafe fn` declaration at any visibility. `ModuleCert` pairs that safety proof
  with declaration-name completeness, and `ModuleCert.required_rendered` carries
  completeness through to the rendered source lines.
-/

namespace CanonicalCbor.RustAst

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

/-- Item and field visibility. -/
inductive RustVis | pub_ | pubCrate | priv_

/-- Rust type expressions. -/
inductive RustTy
  | unit | bool | u8 | u16 | u32 | u64 | i16 | i32 | i64 | usize
  | strRef | string | byteSlice
  | vec (elem : RustTy)
  | named (name : NonEmptyText)
  | option (elem : RustTy)
  | result (ok err : RustTy)

/-- Function safety qualifier. -/
inductive RustSafety | safe | unsafe_

/-- Named field; `vis` is rendered in structs only (Rust forbids it in enum variants). -/
structure RustField where
  vis  : RustVis
  name : NonEmptyText
  ty   : RustTy

/-- Function parameter. -/
structure RustParam where
  name : NonEmptyText
  ty   : RustTy

/-- Enum variant; no fields means a unit or tuple variant encoded in `name`. -/
structure RustVariant where
  name   : NonEmptyText
  fields : List RustField

/-- Top-level Rust items. -/
inductive RustItem
  | constStr (vis : RustVis) (name val : NonEmptyText)
  | structDef (vis : RustVis) (derives : List NonEmptyText) (name : NonEmptyText)
      (fields : List RustField)
  | enumDef (vis : RustVis) (derives : List NonEmptyText) (name : NonEmptyText)
      (variants : List RustVariant)
  | fnDef (vis : RustVis) (safety : RustSafety) (name : NonEmptyText) (params : List RustParam)
      (ret : RustTy) (bodyLines : List NonEmptyText)

/-- Rust module: `header` is comment text, rendered behind `//` on every line. -/
structure RustModule where
  header : NonEmptyText
  items  : List RustItem

/-- Visibility prefix, including its trailing space. -/
private def renderRustVis : RustVis → String
  | .pub_     => "pub "
  | .pubCrate => "pub(crate) "
  | .priv_    => ""

/-- Render a type expression. -/
private def renderRustTy : RustTy → String
  | .unit       => "()"
  | .bool       => "bool"
  | .u8         => "u8"
  | .u16        => "u16"
  | .u32        => "u32"
  | .u64        => "u64"
  | .i16        => "i16"
  | .i32        => "i32"
  | .i64        => "i64"
  | .usize      => "usize"
  | .strRef     => "&str"
  | .byteSlice  => "&[u8]"
  | .string     => "String"
  | .named n    => n.raw
  | .vec t      => "Vec<" ++ renderRustTy t ++ ">"
  | .option t   => "Option<" ++ renderRustTy t ++ ">"
  | .result t e => "Result<" ++ renderRustTy t ++ ", " ++ renderRustTy e ++ ">"

private def binding (n : NonEmptyText) (t : RustTy) : String :=
  n.raw ++ ": " ++ renderRustTy t

private def block (derives : List NonEmptyText) (head : String) (body : List String) : List String :=
  (if derives.isEmpty then [] else ["#[derive(" ++ ", ".intercalate (derives.map (·.raw)) ++ ")]"])
    ++ (head ++ " {") :: body.map ("    " ++ ·) ++ ["}"]

private def variantLine (v : RustVariant) : String :=
  v.name.raw ++ if v.fields.isEmpty then "," else
    " { " ++ ", ".intercalate (v.fields.map fun f => binding f.name f.ty) ++ " },"

/-- Render one item as source lines. -/
private def renderRustItemLines : RustItem → List String
  | .constStr v n s =>
      [renderRustVis v ++ "const " ++ n.raw ++ ": &str = " ++ s.raw.quote ++ ";"]
  | .structDef v ds n fs =>
      block ds (renderRustVis v ++ "struct " ++ n.raw)
        (fs.map fun f => renderRustVis f.vis ++ binding f.name f.ty ++ ",")
  | .enumDef v ds n vs =>
      block ds (renderRustVis v ++ "enum " ++ n.raw) (vs.map variantLine)
  | .fnDef v s n ps r body =>
      block (body := body.map (·.raw)) []
        (renderRustVis v
          ++ (if s matches .unsafe_ then "unsafe fn " else "fn ")
          ++ n.raw ++ "("
          ++ ", ".intercalate (ps.map fun p => binding p.name p.ty)
          ++ ") -> " ++ renderRustTy r)

/-- Render a module as source lines: header comment, then each item after a blank line. -/
def renderRustModuleLines (m : RustModule) : List String :=
  (m.header.raw.splitOn "\n").map ("// " ++ ·) ++ m.items.flatMap ("" :: renderRustItemLines ·)

/-- Render a module as source text. -/
def renderRustModule (m : RustModule) : String :=
  String.intercalate "\n" (renderRustModuleLines m)

/-- Rendered modules are nonempty: `splitOn` always yields a header line, which starts with `//`. -/
theorem renderRustModule_ne_empty (m : RustModule) : renderRustModule m ≠ "" := by
  have h s t b i j r : String.splitOnAux s t b i j r ≠ [] := by
    fun_induction String.splitOnAux <;> simp_all
  rcases hl : String.splitOnAux m.header.raw "\n" 0 0 0 [] with _ | ⟨a, _ | _⟩ <;>
    cases hi : m.items <;> simp_all [renderRustModule, renderRustModuleLines, String.splitOn]

/-- True iff no item is an `unsafe fn`. -/
def RustModule.isSafe (m : RustModule) : Bool :=
  m.items.all (!· matches .fnDef _ .unsafe_ _ _ _ _)

/-- `line` opens an `unsafe fn` declaration at some visibility. -/
def OpensUnsafeFn (l : String) : Prop :=
  ∃ v, (renderRustVis v ++ "unsafe fn ").toList <+: l.toList

/-- A module of safe items renders no line opening an `unsafe fn`. -/
theorem safeModule_no_unsafe (m : RustModule) (h : m.isSafe) :
    ∀ line ∈ renderRustModuleLines m, ¬ OpensUnsafeFn line := by
  simp only [renderRustModuleLines, List.mem_append, List.mem_map, List.mem_flatMap]
  rintro line (⟨_, _, rfl⟩ | ⟨i, hi, hl⟩) ⟨v, hv⟩
  · cases v <;> simp [renderRustVis] at hv
  · have hs := List.all_eq_true.mp h i hi
    revert line
    rcases i with ⟨w⟩ | ⟨w⟩ | ⟨w⟩ | ⟨w, _ | _⟩ <;> cases v <;> cases w <;>
      simp +contextual [renderRustItemLines, block, renderRustVis, or_imp] at hs ⊢

/-- Name an item declares. -/
def RustItem.declName : RustItem → NonEmptyText
  | .constStr _ n _ | .structDef _ _ n _ | .enumDef _ _ n _ | .fnDef _ _ n _ _ _ => n

/-- Names a module declares, in item order. -/
def RustModule.declNames (m : RustModule) : List NonEmptyText :=
  m.items.map RustItem.declName

/-- Kernel-checked evidence that `m` has no `unsafe fn` and declares every name in `required`. -/
structure ModuleCert (m : RustModule) (required : List NonEmptyText) : Type where
  safe     : m.isSafe = true
  complete : ∀ n ∈ required, n ∈ m.declNames

/-- Decide both certificate obligations; `none` when `m` is unsafe or omits a required name. -/
def checkModuleCert (m : RustModule) (required : List NonEmptyText) :
    Option (ModuleCert m required) :=
  if h : m.isSafe = true ∧ ∀ n ∈ required, n ∈ m.declNames then some ⟨h.1, h.2⟩ else none

/-- A certified module renders no line opening an `unsafe fn`. -/
theorem ModuleCert.no_unsafe_lines {m : RustModule} {req : List NonEmptyText}
    (cert : ModuleCert m req) : ∀ line ∈ renderRustModuleLines m, ¬ OpensUnsafeFn line :=
  safeModule_no_unsafe m cert.safe

/-- Every item's name is declared and occurs in a rendered line. -/
theorem ModuleCert.declName_subset_rendered {m : RustModule} {i : RustItem}
    (hi : i ∈ m.items) : i.declName ∈ m.declNames ∧
      ∃ line ∈ renderRustModuleLines m, i.declName.raw.toList <:+: line.toList := by
  refine ⟨List.mem_map_of_mem hi, ?_⟩
  rcases i with _ | ⟨_, _ | _⟩ | ⟨_, _ | _⟩ | ⟨_, _ | _⟩ <;>
    refine ⟨?_, List.mem_append_right _ (List.mem_flatMap.mpr ⟨_, hi, .tail _ ?_⟩), ?_⟩ <;>
    first | (refine .tail _ ?_; exact .head _) | exact .head _ | skip
  all_goals
    simp only [String.toList_append, RustItem.declName] <;>
    repeat first
      | exact (List.suffix_append _ _).isInfix
      | refine List.IsInfix.trans ?_ (List.prefix_append _ _).isInfix

/-- Every required name occurs in a rendered line of a certified module. -/
theorem ModuleCert.required_rendered {m : RustModule} {req : List NonEmptyText}
    (cert : ModuleCert m req) (n : NonEmptyText) (hn : n ∈ req) :
    ∃ line ∈ renderRustModuleLines m, n.raw.toList <:+: line.toList := by
  obtain ⟨_, hi, rfl⟩ := List.mem_map.mp (cert.complete n hn)
  exact (declName_subset_rendered hi).2

end CanonicalCbor.RustAst

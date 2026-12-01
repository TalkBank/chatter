import Std

/-!
Byte-level foundations for the source-bound splice assembly proof.

The operational model follows the production accumulator and cursor updates.
The declarative specification concatenates source gaps and replacements.
Rust extraction, machine-width arithmetic and UTF-8 correspondence have their
own obligations before this model can establish the production theorem.
-/

namespace SpliceAssembly

abbrev Bytes := List UInt8

/-- A target retaining ordered bounds against its exact immutable source. -/
structure Edit (source : Bytes) where
  start : Nat
  stop : Nat
  replacement : Bytes
  ordered : start ≤ stop
  bounded : stop ≤ source.length

/-- Each next target begins after the previous target's consumed source extent. -/
inductive OrderedFrom (source : Bytes) : Nat → List (Edit source) → Prop
  | nil {cursor} (bounded : cursor ≤ source.length) : OrderedFrom source cursor []
  | cons {cursor} {edit : Edit source} {rest}
      (separated : cursor ≤ edit.start) (ordered : OrderedFrom source edit.stop rest) :
      OrderedFrom source cursor (edit :: rest)

/-- An admitted plan retains geometry and ordering for the same source value. -/
structure Plan (source : Bytes) where
  edits : List (Edit source)
  ordered : OrderedFrom source 0 edits
  distinctStarts : edits.Pairwise (fun earlier later ↦ earlier.start < later.start)

/-- The untouched bytes between the cursor and the next target. -/
def gap (source : Bytes) (cursor stop : Nat) : Bytes :=
  (source.drop cursor).take (stop - cursor)

/-- Declarative output segments, followed by the final untouched tail. -/
def specification {source : Bytes} (cursor : Nat) : List (Edit source) → Bytes
  | [] => source.drop cursor
  | edit :: rest =>
      gap source cursor edit.start ++ edit.replacement ++ specification edit.stop rest

/-- The production-style accumulator and cursor recurrence over source coordinates. -/
def run {source : Bytes} (accumulator : Bytes) (cursor : Nat) : List (Edit source) → Bytes
  | [] => accumulator ++ source.drop cursor
  | edit :: rest =>
      run (accumulator ++ gap source cursor edit.start ++ edit.replacement) edit.stop rest

/-- Total source bytes covered by replacement targets. -/
def removed {source : Bytes} : List (Edit source) → Nat
  | [] => 0
  | edit :: rest => edit.stop - edit.start + removed rest

/-- Total declared replacement bytes. -/
def inserted {source : Bytes} : List (Edit source) → Nat
  | [] => 0
  | edit :: rest => edit.replacement.length + inserted rest

/-- The accumulator recurrence preserves the exact ordered-concatenation specification. -/
theorem run_eq_specification {source : Bytes} (edits : List (Edit source))
    (accumulator : Bytes) (cursor : Nat) :
    run accumulator cursor edits = accumulator ++ specification cursor edits := by
  induction edits generalizing accumulator cursor with
  | cons edit rest ih => simp only [run, specification, ih, List.append_assoc]
  | nil => rfl

/-- Ordered, in-bounds endpoints retain the complete untouched gap. -/
theorem gap_length (source : Bytes) (cursor stop : Nat)
    (ordered : cursor ≤ stop) (bounded : stop ≤ source.length) :
    (gap source cursor stop).length = stop - cursor := by
  simp only [gap, List.length_take, List.length_drop]
  omega

/-- Ordered source ranges account for every output, removed and inserted byte. -/
theorem specification_length {source : Bytes} {cursor : Nat} {edits : List (Edit source)}
    (admission : OrderedFrom source cursor edits) :
    (specification cursor edits).length + removed edits + cursor =
      source.length + inserted edits := by
  induction admission with
  | @cons current edit rest separated ordered ih =>
      simp only [specification, removed, inserted, List.length_append]
      have current_gap := gap_length source current edit.start separated
        (Nat.le_trans edit.ordered edit.bounded)
      have target_ordered := edit.ordered
      omega
  | nil bounded =>
      simp only [specification, removed, inserted, List.length_drop]
      omega

/-- Assemble only a plan whose ordering proof belongs to its source. -/
def assemble {source : Bytes} (plan : Plan source) : Bytes :=
  run [] 0 plan.edits

/-- Admitted model assembly produces the specified source gaps and replacements. -/
theorem assemble_eq_specification {source : Bytes} (plan : Plan source) :
    assemble plan = specification 0 plan.edits := by
  simpa only [assemble, List.nil_append] using run_eq_specification plan.edits [] 0

/-- Assembly accounts exactly for original, removed and inserted bytes. -/
theorem assemble_length {source : Bytes} (plan : Plan source) :
    (assemble plan).length + removed plan.edits = source.length + inserted plan.edits := by
  rw [assemble_eq_specification]
  simpa only [Nat.add_zero] using specification_length plan.ordered

end SpliceAssembly

/-
The following rubric applies to all five axiom-dependency guards.
Guards: each named foundation theorem retains its recorded standard Lean axiom set.
Kind: contract
Not a type: ordinary theorem elaboration permits declared axioms and admission through sorryAx.
Exact diagnostic guards check the dependencies of the actual compiled theorem constants.
State: one pinned Lean/Std compiler environment reflects the five theorem dependency sets.
Concurrency: each guard reads the local compiler environment without external mutable resources.
-/

/-- info: 'SpliceAssembly.run_eq_specification' depends on axioms: [propext] -/
#guard_msgs in
#print axioms SpliceAssembly.run_eq_specification
/-- info: 'SpliceAssembly.gap_length' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms SpliceAssembly.gap_length
/-- info: 'SpliceAssembly.specification_length' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms SpliceAssembly.specification_length
/-- info: 'SpliceAssembly.assemble_eq_specification' depends on axioms: [propext] -/
#guard_msgs in
#print axioms SpliceAssembly.assemble_eq_specification
/-- info: 'SpliceAssembly.assemble_length' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms SpliceAssembly.assemble_length

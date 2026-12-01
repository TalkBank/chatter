# Splice assembly foundations

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/proofs/splice-assembly/README.md)

This Lean 4 package checks the byte-level foundations of the production splice
assembly proof. Its source target is `MappedPlan::assemble` in
`crates/talkbank-transform/src/splice/mapping.rs`.

## Checked results

`Edit source` carries bounds against the exact immutable source value.
`OrderedFrom` carries the cursor-to-target ordering proof. `Plan source` retains
these facts and strict start ordering for the complete edit population. The
assembler model uses those admitted coordinates in its accumulator and cursor
recurrence.

Five theorems establish the following properties for arbitrary finite byte lists.

- `run_eq_specification` equates the accumulator recurrence with ordered source
  gaps, replacements and the final tail for every initial accumulator.
- `gap_length` establishes the exact gap extent from its admitted bounds.
- `specification_length` accounts for output, removed and inserted bytes from
  any admitted cursor.
- `assemble_eq_specification` applies concatenation to a source-bound plan.
- `assemble_length` establishes
  `output.length + removed = source.length + inserted`.

The module's five axiom checks admit exactly the observed Lean dependencies,
`propext` and `Quot.sound`. Each check runs as part of the library build.
The package uses the standard library distributed with Lean 4.35.0.

## Replay

From the Chatter repository root, check the pinned Rust source population.

```sh
shasum -a 256 -c proofs/splice-assembly/rust-sources.sha256
```

Then build the proof package.

```sh
cd proofs/splice-assembly
lake build
```

A source change requires reviewing its relationship to the model and updating
that source record deliberately. The pinned files identify the selected Rust
scope. The bridge from these byte-model results to Rust remains pending.

### Production offset replay

With Python 3.11 or newer and Verus `0.2026.11.02.8bf68ee` on `PATH`, run from
the repository root.

```sh
python3 proofs/splice-assembly/replay-offsets.py
```

The script reads the production `mapping/offsets.rs` and binds its five
functions to `offsets-contracts.toml`. It adds contracts at the signatures,
then checks the whole resulting module with `--no-cheating` and compiles the
erased module. The replay has its own temporary directory and ordinary Cargo
builds compile the stable Rust source directly.

The kernel starts with an empty prefix. For an ordered original range the
next replacement begins after the previously emitted prefix and the untouched
gap, and ends after that replacement's bytes. The carried prefix satisfies the
same invariant for the next step. Finishing appends the source tail's length.
The proof checks exact representable `usize` coordinates, safe internal
arithmetic, and the operands of the first overflow refusal. During qualification
an altered end coordinate equal to the start failed the extension postcondition.

These claims concern the executed arithmetic for admitted numeric ranges. The
wrapper owns the source borrow, range bounds and UTF-8 checks, sorting, overlap
policy and public error conversion. Native splice tests qualify that wiring and
the Unicode byte oracle independently qualifies assembly.

## Production correspondence

The operational model follows the Rust accumulator, source cursor and append
order. Its independent specification concatenates the declared byte segments.
The model uses natural-number offsets and finite byte lists. Machine-width
arithmetic, UTF-8 string boundaries and the relationship between Rust mapping
admission and `Plan source` require refinement proofs.

A direct Hax 0.5.0 / Charon nightly-2026.10.31 / Aeneas build-2b9e3ea trial
emitted the production assembler and its loop. Its CoreModels v0.3.41 package
reports model gaps at string dereferencing, string indexing,
`String::push_str` and `String::with_capacity`. These are the observed operation
categories at the current elaboration frontier. The independent reverse-edit
Unicode oracle retains its regression role while those models are qualified.

The complete production theorem must connect admitted Rust input and the
extracted loop to this specification, including successful execution, exact
output bytes and extents. The runtime byte-verification path has its existing
qualification owner. Semantic edit policy and filesystem publication have
additional contracts owned by their respective consumers.

## Assembly-proof ledger

This is an unweighted decomposition of the intended production theorem.

| Obligation | Current evidence |
| --- | --- |
| Byte-model recurrence and extent accounting | Checked through five theorem constants and five axiom guards |
| Rust admission and recorded extents refine `Plan source` | Offset transition and final extent checked in the shared production kernel. Source admission and full wrapper correspondence remain pending. |
| String operations and allocation behavior have qualified models | Pending at the observed model gaps |
| The extracted Rust loop refines the byte model and executes successfully | Pending on the preceding bridges |

## Practical scope and scheduling

The coordinate theorem justifies removing one checked addition per accepted
edit. The assembly and external byte checks retain their current contracts.
Completing the production assembly bridge could justify
removing the owned assembler's second byte-comparison traversal. The
[correctness architecture](https://talkbank.github.io/chatter/contributing/correctness-architecture.html#practical-value-and-scheduling)
records the measured cost of the bulk byte comparison and the bounded Verus
trial. Verus checked byte concatenation and exact length for a projected
`str::split_at` loop starting from an empty buffer and already-admitted edit
ranges. The equivalent theorem for the production allocator, indexing loop
and Rust admission remains open. The four obligations have substantially
different sizes. Their counts describe checked results.

The pinned CoreModels package represents Rust `String` as Lean `String`.
Aeneas represents Rust `str` as `Slice U8`. String dereferencing therefore needs
a UTF-8 byte-view correspondence. Indexing additionally needs admitted bounds
and character boundaries, append needs byte-concatenation correspondence, and
capacity needs a stated allocation model. Defining missing names alone would
leave those properties unresolved.

Further library-model development is deferred while the Chatter audit follows
source ownership, carried computations and Phon release qualification. The
runtime verifier and independent Unicode oracle retain their current roles.

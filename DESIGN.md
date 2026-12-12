# Design

*Simplex sigillum veri.*

Simplex (`.sx`) is a **general-purpose programming language** conceived for
PerishLab's human-agent collaboration paradigm. Its north star is a single
aesthetic and engineering invariant:

> **Any `.sx` program that passes compilation already looks clean, clear and
> comfortable to read.**

Rather than relying on style guides, linter suppressions or reviewer policing
after the fact, Simplex removes the syntactic and architectural degrees of
freedom through which visual entropy, dialect fragmentation and build latency
accumulate.

## Core principles

### 1. Systems-grade general-purpose scope (refusing kitchen-sink DSLs)

- **Benchmarking C++, Rust and Zig**: Simplex is a pure systems-grade
  general-purpose programming language focused on computation, data
  representation, deterministic memory layout and ownership, control flow,
  concurrency (`async`), compile-time metaprogramming (`comptime` and `meta`),
  fast native machine-code generation and dynamic library (`dylib`) linking.
- **No markup, layout, styling or specialized DSL scope**: Simplex does not
  solve markup, layout, styling or other specialized/future domain-specific
  language (DSL) problems. It neither absorbs declarative DSL sub-languages
  (such as HTML/XML markup or CSS stylesheets) into `.sx` nor contorts its
  general-purpose core into a kitchen-sink replacement for domain-specific
  declarative tools.

### 2. Visual and structural laws by construction

- **`singleword` and 1:1 file-is-module**: Every locally declared identifier is
  a single vocabulary atom (no underscore-joined or camelCase/PascalCase
  multi-word compounds). `#154` embeds a purified single-word lexicon. `#189`
  admits at most 20 `simplex.toml` `terms`, classifies concatenated known stems
  as `lexical.compound`, refuses role-masked AST shapes as `lexical.role`, and
  keeps per-Lemma and per-App distinct vocabulary inside `V <= V0 + alpha * N`.
  Module paths map
  1:1 to filesystem paths via
  prologue-only `import path.leaf` and `dylib path.leaf` directives at the top
  of each file (canonically sorted as the `import` group followed by the `dylib`
  group by dotted path, with a single blank line before declarations, zero `as`
  aliasing, zero duplicate leaf or top-level name collisions, zero mid-file or
  block-local imports), with strictly binary file-private vs `pub` visibility,
  zero barrel files (`mod.sx`, `index.sx`, `lib.sx`), zero `pub import` or `pub
  dylib <path>` re-exports, zero cyclic imports, and zero source-level
  `extern "c"` syntax (Capability-by-Import host namespaces `fs`, `net`,
  `process`, `clock`, `entropy`, `env` replace C FFI).
- **`no comment`**: The `.sx` grammar has no line or block comments. Intent that
  cannot be expressed through names, types, exhaustive structure and contracts
  belongs in governed design or Issue records, never inline excuses.
- **`#141` / `#152` `early`, enum-only `switch`, top-level `bucket` classifiers and first-class functions (`no-if`, `no-while`, `no-return`, `no-inline`)**:
  There is no `if`, `while`, `return` or `inline` construct (`inline` is retired
  everywhere and refused with `surface.inline` (`86`)). Open conditions and
  continuous ranges are partitioned into discrete `enum` states strictly through
  named top-level `bucket` classifier declarations (`[pub] [dylib] bucket name(params) -> Enum { ... }`
  for predicate mode, or `[pub] [dylib] bucket name(params) -> Enum on <subject> { ... }`
  for scalar range `a..b`, alternation `a | b`, or `Regexp` subject mode, whose
  final `_ =>` arm is the sole legal meaning of `_` across the entire language —
  value, parameter, payload and `switch` discards are forbidden; `on <subject>`
  forbids `bool` and `enum` subjects with `model.bucket` (`64`)). Top-level
  `bucket` enforces pure table guardrails and refuses anonymous `bucket`
  expressions, `loop bucket`, nested or method/async `bucket` declarations,
  missing or non-`enum` `-> Enum` return annotations, missing final `_ =>`
  fallback arms, `&var` mutable parameters or borrows, and `{ ... }`/`break`/`continue`
  arm outcomes with `surface.bucket` (`87`). Meanwhile, `switch`
  exhaustively dispatches over closed named `enum` values without `_` or
  fallthrough (refusing `bool` and other non-`enum` subjects with
  `model.switch`, and retiring `loop switch` with `control.switch`).
  Guard-style early exits inside `{ ... }` blocks use the statement-only
  `early` keyword when its `bool` condition evaluates to `true`:
  `early <bool> => <expr>` returns from the innermost enclosing
  value-returning function or block closure; `early <bool>` returns `()` from
  the innermost enclosing void (`-> ()`) function or block closure; and
  `early <bool> => break`, `early <bool> => break <expr>`, and
  `early <bool> => continue` exit or continue the innermost enclosing `loop`
  or `for` without crossing a closure boundary. Invalid `early` placement,
  syntax or typing — including `early` in expression position, block outcomes
  (`early <bool> => { ... }`), `early <bool> => <void_expr>` in a void
  function, bare `early <bool>` in a value-returning function, or loop
  `break`/`continue` outside a loop — reports `control.early` (`74`). Every
  `loop { ... }` body must retain at least one reachable back-edge to the loop
  header (not terminated along every path by unconditional `break`,
  `early true`, or diverging arms), otherwise it reports `control.loop`
  (`75`). Named functions start with `fn name(...)` (or `async fn name(...)`),
  while pure top-level state classifiers start with `bucket name(...) -> Enum`.
  Anonymous function values keep their parameter list and body, including the
  contextual inference used by closures.
- **Declarations** begin with their kind. Types use `struct Name`, `view Name`,
  `enum Name`, `interface Name` and `type Name = Target`; generic parameters
  follow the declared name. Interface and conformance methods use `fn` only
  (`bucket` and retired `inline` are refused). Fields keep `name: Type`.
  Visibility precedes
  the declaration, as in `pub dylib fn scan(...)` or
  `pub dylib bucket classify(...) -> Rule on value`. A `const` binding takes its value once. Module-level
  `const` accepts direct compile-time literals and pure constant expressions
  (integers, booleans, strings, regexps, fixed-size arrays, and constant
  arithmetic) without a redundant `comptime { ... }` wrapper; wrapping a pure
  literal or constant expression in `comptime { ... }` on a module-level `const`
  is refused with `surface.constant` (`88`), while genuine multi-statement or
  computed `comptime { ... }` blocks remain valid. Inside a function its
  initializer may depend on runtime inputs. A single `.sx` file admits at most
  6 module-level `const` declarations (`#149`); a seventh reports
  `module.constant` (`102`, exit 7) at that `const` keyword. `const` inside a
  function does not count. `surface.constant` also permanently refuses
  zero-argument functions whose body returns only a literal scalar, array,
  tuple, or record construction. All strict boolean structural, signature,
  receiver, slot, unused-binding, control-flow, canonical formatting, and
  purified-lexicon gates are permanently active with zero transition flags and
  zero lexicon quarantine wordlists.
  A `let` binding permits reassignment.
  Both accept an optional type annotation. `comptime` selects compile-time
  evaluation, and `&var` denotes a mutable borrow.
- **Bounded topology and canonical form**. The compiler allows at most four
  levels of block nesting and four parameters per routine. The parameter
  limit reports `module.arity` with rule code 89. A file may contain at most
  two routines with the same unordered pair of bare basic parameter types
  after resolving aliases. That rule reports `module.signature` with rule
  code 90 and exempts external declarations, interface implementations and
  derived methods. Structs and views admit at most six fields under
  `model.field`. Member access chains are limited to three segments and
  anonymous tuples are refused across boundaries. Each syntax tree has a
  canonical source representation. Each `.sx` source is limited to three
  hundred structural lines. The count excludes blank lines and top-level
  import and dynamic library declarations. `module.file` reports the first
  line beyond the limit with rule code 77 and exit code seven.
  - **Workspace root layout**. The optional `lemmas/` and `apps/` containers
    are the only visible directories allowed at the root and are exempt from
    the member fanout limit. A visible Lemma seat requires a directory with
    `simplex.toml`. A visible App seat requires a directory with `main.sx`.
    Root files and hidden directories remain allowed. Root manifest keys are
    limited to `schema`, `lemmas`, `apps` and `terms`. An explicit member
    list must match the visible on-disk seats one for one. Violations report
    `module.layout` with rule code 112 and exit code seven.
  - **Member directory layout**. Each Lemma and App directory admits at most
    ten direct visible entries. The count skips the seat anchor at the seat
    root. Each seat admits at most three subdirectory levels. Workspace builds
    walk active member trees. Targeted loads check the source directory and
    its ancestors through the owning seat root. `module.fanout` reports rule
    code 78 at the start of the offending directory. `module.path` reports
    rule code 111. Both exit with code seven.

#### Module-level const cap (#149)

Each `.sx` file admits at most 6 module-level `const` declarations. The
seventh reports `module.constant` (`102`) and exits 7. Homogeneous lookup
tables collapse to one `[T; N]` constant, discrete instruction and system
codes become named backed `enum` values, and arena slot indexes become
`struct` fields. Local `const` inside functions remains unrestricted. The
cap is not waived by splitting a module into fragments, by substituting bare
literals, by constant-false branches, by throwaway functions, or by an
exemption list. Executable and dynamic-library emission
  report program-wide constant-pool overflow as `emit.pool` (97, exit 7). The
  diagnostic gives the required byte count and the configured `limits.bytes`
  value. Source-located rejections emit a
  `path:line:col: rule` diagnostic on stderr, using `model.type` (`79`) as the
  semantic fallback, `module.capacity` (`80`) when an arena, IR, or emission
  buffer overflows, `surface.format` (`81`) when a read-only format check
  encounters an unformatted source file, `module.extern` (`39`) when source
  writes `extern "c"` (the syntax is retired; `foreign.reserved` (`82`) and
  `foreign.duplicate` (`83`) remain as residual linkage codes), and `surface.slice` (`84`) when a
  slice range carries redundant `0` lower, same-base `.len()` upper, or full
  `[..]` bounds. Concatenated known stems report `lexical.compound` (`95`).
  Other unknown words, banned English compounds such as `filename` /
  `filepath` / `username`, and unapproved abbreviations report
  `lexical.vocabulary` (`93`). Role-masked poison words, tuple disguises,
  scratch abbreviations, state adjectives, mutation verbs, prepositions and
  quantitative nouns used as `bool` report `lexical.role` (`96`). An invalid
  `simplex.toml` `terms` entry, a masked, compound, built-in or unused term, a `terms`
  quota above 20, a member term outside the workspace root, or a Bailiwick that
  exceeds the vocabulary budget for its size reports `module.vocabulary` (`94`).
  The clone gate derives the owning Bailiwick from paths held in memory.
  Files under a Lemma or App seat share its full seat path, including those
  in different subdirectories. Other paths use the entry directory for
  local source and the containing directory for unrelated source.
  Synthetic modules and empty paths are skipped. A non-entry file in a
  versioned package under `cache/` or `store/` is skipped if its package
  root differs from the entry's. The package path reads scope, package name,
  version and channel in that order. The entry package remains subject to
  the ordinary partition rules.

  Within each Bailiwick, procedural routines are normalized to canonical SSA
  dataflow graphs with De Bruijn slot numbering, abstracted literal constants,
  preserved nominal types and concrete operators, and commuted independent
  block effects. Duplicate graphs report `module.clone` with rule code 101
  and exit code seven.
  Block routines and `struct`/`enum`/`view` declarations also admit `{ ... }`
  skeleton stub bodies during convergence: `build` formats valid `.sx` files in
  place, runs full whole-Bailiwick type, borrow, contract, vocabulary and clone
  verification, prints `path:line:col: skeleton stub` on stderr without writing a
  binary, and exits `4`, while `seal` and `publish` refuse `{ ... }` stubs (`exit 7`).

#### Structural entropy telemetry (#340)

Run `simplex entropy` at a workspace root to rank structural hotspots after
read-only front-end verification. The probe formats source in memory before
measuring it. `simplex entropy --json` reports the
workspace, Lemma and App seats, internal directories, and source files. Each
row reports the local score and the subtree score in bits, its five components,
the dominant component, semantic mass, and public contract surface. The
workspace report includes directed modularity with seats as communities.

- `cap` rises as each applicable quota fills. It compares use with one more
  than the hard quota, then applies the Burg capacity barrier. File rows
  include canonical structural lines and module constants. Directory rows
  include fanout, and seat-relative paths include depth. Terms and the
  vocabulary budget belong to the workspace.
- `shallow` compares normalized public declarations and single-use
  forwarding deficits with semantic mass. The mass comes from the clone
  checker's local-alias normalization. An application's seat has zero public
  contract surface. An internal directory with one child adds a shallow
  penalty.
- `shape` compares descending child mass shares with the ordered broken-stick
  centroid using symmetric Jeffreys divergence. Only children with semantic
  mass enter the distribution. A file uses its declarations as children.
- `frag` measures Shannon entropy across connected components of the local
  declaration graph. Direct calls and nominal domain types shared through
  signatures or fields provide connections. Primitive types and private constants do not join components.
- `coup` measures incoming and outgoing import pressure relative to mass,
  plus the share of child dependency edges that are depth-first back edges.
  The child graph contracts each immediate child and deduplicates its edges.

The subtree score uses a mass-weighted log-sum-exp over children, then gives
equal weight to the local potential and the children's aggregate. The report
ranks by subtree score. The existing Boolean gates reject invalid source.
Continuous scores and modularity have no passing threshold. Use
`simplex cookbook module.entropy` to inspect the leading component and actual
consumers with the four questions. Follow `workshop` to raise genuine domain
overload with `@coordinator` or a `hanlin --tier leader` review.

### 3. Types, abstraction, memory and control

- **Type inference with explicit boundaries**: Local and expression-level type
  inference eliminates repetitive type noise, while explicit type annotations
  and explicit conversions remain supported and mandatory at conversion edges
  (zero implicit coercion).
- **No inheritance; orthogonal `interface`, aliases, generics and stack SAM
  closures**: Data declarations (`struct`, `enum`) carry data only and forbid
  scattered inherent methods (`Type.method`). Methods exist strictly through
  `interface` contracts bound in closed `Type : Interface { ... }` blocks
  (including cross-`dylib` conformances `Type : mod.Interface { ... }`), paired
  with type aliases and generics, with zero inheritance hierarchies. When a
  receiver conforms to two or more interfaces declaring the same method name,
  the call is hard-refused (`model.conformance`) rather than picking first-match.
  Generic `fn`, `bucket`, `struct`, `enum` and `interface` declarations accept
  up to four distinct interface bounds per type parameter, written
  `<K: Hash + Equal, V>`. Bounds may name imported interfaces, including
  `mod.Interface`. A duplicate or fifth bound reports `model.conformance`
  at that bound. Every instantiation checks each bound against the actual
  type, including conformances to interfaces in other modules or dylibs.
  A call on a bounded type parameter reports `model.conformance` at the
  method name if multiple bounds declare that method.
  Single-method `&Interface` and `&var Interface` targets (including concrete
  generic `Interface<Args>`) admit stack-borrowed SAM closures (`(x) { ... }`,
  `(x) switch ...`, `(x) loop ...`, `async (x) { ... }`) with
  contextual parameter/return inference and 4A stack capture borrow rules:
  read-only `&Interface` closures forbid mutating captured outer `let` bindings
  (`borrow.mutable`), `&var Interface` closures hold exclusive mutable borrows
  of mutated captures (`borrow.conflict` / `async.borrow`), and stack SAM
  closures cannot be stored in structs/enums (`borrow.storage`) or escape their
  lexical frame (`borrow.escape`).
- **Errors as values (`Option<T>`, `Result<T, E>` and postfix `?`)**: Failure
  and absence are represented as ordinary typed values decomposed through
  `switch`, with no exception unwinding. `Option<T>` (`Option.none`,
  `Option.some(T)`) and `Result<T, E>` (`Result.ok(T)`, `Result.err(E)`) are
  zero-import first-class built-in generic enums (`Copy` iff their payload
  types are `Copy`). Postfix `?` unwraps `Option.some(v)` or `Result.ok(v)` and
  short-circuit returns `Option.none` (into any `Option<U>`) or `Result.err(e)`
  (into any `Result<U, E>` with the same error type `E`), interoperating with
  `early` and `async` (`.await?`) and refusing mismatched target or error types
  with `model.type`.
- **IEEE-754 scalars (`f32`, `f64`)**: Binary32 and binary64 are built-in
  `Copy` types with respective sizes and alignments of 4 and 8 bytes.
  Decimal literals with a point or exponent use the contextual float type when
  available and otherwise use `f64`. Literal encoding rounds the decimal value
  directly to that width using round-to-nearest, ties-to-even. Unary minus flips
  the sign bit, including for zero. Arithmetic uses the scalar width, and
  comparisons follow IEEE-754 ordering. NaNs compare unequal and match no
  ordered comparison or `bucket` range. Float values cannot serve as indices
  or operands of bitwise operations.
- **Numeric conversion and representation**: Use `value.as<T>()` or
  `value.into<T>()` for numeric conversions between integers and floats or
  between float widths. These conversions require explicit syntax.
  Use `value.bits<T>()` for lossless reinterpretation between `f32` and
  `u32` or between `f64` and `u64`. This preserves every bit, including the
  sign of zero, infinity encodings and NaN payloads. Scalar parameters and
  results use the target's native floating-point registers across external
  calls. Published signatures and field types distinguish float widths in
  the `simplex.seal/v1` ABI fingerprint.
- **Zero-heap fixed-length arrays (`[T; N]`)**: Fixed-length arrays use `[T; N]`
  type syntax (where `N` is a compile-time `usize` constant, valid in bindings,
  parameters, returns, `struct` fields, `enum` payloads, generic arguments,
  module `const` declarations and nested `[[T; M]; N]`), `[value; N]` repeat
  construction (requiring `T: Copy` when `N > 1`, otherwise reporting
  `borrow.copy`), and `[e1, e2, ...]` element literals defaulting to `[T; N]`
  (with dynamic heap lists constructed explicitly via `List.filled` /
  `List.empty`). Arrays lay out contiguously inline with size `N * sizeof(T)`
  and alignment `alignof(T)` on the stack, inside structs/enums/Fiber frames,
  and across `pub dylib` transparent ABI boundaries (with `pack` ABI seal
  hashing distinguishing both element type `T` and length `N`). `[T; N]` is
  automatically `Copy` iff `T: Copy`; `&arr` / `&var arr` and `&[e1, e2, ...]`
  perform zero-cost fat-slice borrows to `&[T]` / `&var [T]` (or `&[T; N]` /
  `&var [T; N]` when expected); and module-level `const` arrays with
  compile-time constant elements emit directly into read-only binary data across
  ELF64, PE32+ and Mach-O 64 without triggering `module.storage`.
- **Ownership and low-noise `borrow` model**: Memory and resource safety follow
  a deterministic move-by-default ownership and borrow-checking model without a
  garbage collector or `'a` lifetime sigils. Pure scalar-field value types opt
  into implicit copying via `Type : Copy {}`; call sites distinguish read-only
  borrows (`&x`, `&[T]`), exclusive mutable borrows (`&var x`, `&var [T]`) and
  ownership transfers (`x`) at a glance; first-class borrows are strictly
  lexical views (forbidden inside `struct`/`enum` fields) with last-use NLL
  release and parameter-bound borrow returns. Owned `List<T>` values (and
  `struct`/`enum`/`[T; N]`/`List<List<U>>` aggregates containing them) are
  distinct from borrowed slices `&[T]`/`&var [T]` and are deterministically
  auto-dropped in reverse binding order across every exit edge — block
  fallthrough, function/closure return, `early`, `break`/`break expr`,
  `continue`, loop iteration exit, `?` failure propagation, reassignment,
  discarded temporaries, and `switch` destructuring — with runtime drop-flags
  guarding conditional moves, value evaluation preceding cleanup, and zero
  freeing of moved-out values or borrowed slices.
- **Half-open slices, container-to-slice borrows, and cross-module `&var`
  reborrowing (`#145`)**: Slice ranges omit redundant boundary expressions using
  half-open `[..end]` (implicit lower bound `0`) and `[start..]` (implicit upper
  bound `base.len()`, evaluating `base` once) across value and borrow slice
  paths while keeping `for i in 0..n` explicit dual-bound. Explicit `0` lower
  bounds (`x[0..end]`), explicit same-base `.len()` upper bounds
  (`x[start..x.len()]`, while permitting `x[start..x.len() - 1]` and
  `x[start..other.len()]`), and redundant full slices (`x[..]`, `x[0..x.len()]`,
  `x[0..]`, `x[..x.len()]`) are refused with `surface.slice` (`84`, exit 7).
  `&buf` and `&var buf` on `List<T>` and `[T; N]` perform zero-cost borrows to
  `&[T]` / `&var [T]`, and passing `&var [T]`, `&var T`, or `&var [T; N]` by
  name to formal borrow parameters (`&T`, `&var T`, `&[T]`, `&var [T]`)
  reborrows cleanly across local, static-import, and `dylib` module boundaries
  while preserving overlap, provenance, and escape checks (`borrow.conflict`,
  `borrow.mutable`, `borrow.escape`).
- **Branchless `pick`, fixed byte windows, and endian bijections (`#365`)**:
  `pick(cond, on_true, on_false)` evaluates both arms eagerly and yields their
  common `Copy` type. `cond` must be `bool`. A non-`Copy` result is rejected
  with `borrow.copy`. A non-`bool` condition or mismatched arms are rejected
  with `model.type`. Lowering is a conditional move (`cmovcc` on x86_64,
  `csel` on aarch64) and emits no conditional jump on the selection path.
  A byte slice projects a fixed-width borrow through `.window<N>(offset)`.
  The width `N` is a positive compile-time integer, and `offset` is a
  `usize` evaluated at run time. The result is `Option<&[u8; N]>`. The
  check is overflow-safe
  `offset <= len && N <= len - offset`. An out-of-range offset yields
  `Option.none`. The borrow stays tied to the parent and is rejected with
  `borrow.escape` when it outlives that slice. `.little()` and `.big()` on
  `u16`, `u32`, `u64`, and `u128` build `[u8; 2|4|8|16]`. `.little<T>()` and
  `.big<T>()` on those arrays, and on borrows of them, invert the mapping.
  Width `N` must match `T`. The bijection is explicit shifts and masks.
- **Closed dual-word carry algebra, `clmul`, `u8x16`/`shuffle`, and `x86_64` CPUID Auto-FMV (`#369`)**:
  Zero-import built-in `Copy` struct `Carry { low: u64, high: u64 }` exposes
  platform-neutral closed unsigned dual-word algebra via `u64` methods
  (`a.wide(b[, c[, d]])` satisfying $a \times b + c + d \le 2^{128}-1$,
  `a.carry(b[, carry])`, `a.borrow(b[, borrow])`, `a.clmul(b)`) as well as
  associated constructors `Carry.mul(a, b)`, `Carry.mac(a, b, c, d)`,
  `Carry.add(a, b, carry)`, `Carry.sub(a, b, borrow)`, `Carry.clmul(a, b)`
  and global
  `clmul(a, b)` for 64-bit $\mathbb{F}_2[x]$ carryless multiplication.
  Zero-import built-in `Copy` 16-byte register vector `u8x16` provides
  `[u8; 16].lanes()` / `&[u8; 16].lanes()`, `u8x16.from([u8; 16] | &[u8; 16])`,
  `u8x16.splat(u8)`, `u8x16.words(u64, u64)`, `.bytes()`, `.low()`, `.high()`,
  `.invert()`, bitwise `^`/`&`/`|`, constant-time `==`/`!=`, and constant-time
  16-byte table permutation `.shuffle(index: u8x16)` with exact out-of-range
  zeroing (`index[i] < 16 ? table[index[i]] : 0`). All six algebraic primitives
  lower through pure dual-output SSA IR (`Code.carry`): `aarch64` statically
  emits native `MUL`/`UMULH`/`ADDS`/`ADC`/`SUBS`/`CSET`/`CINC`, `PMULL`, and
  NEON `TBL`; `x86_64` emits inline `MUL`/`ADD`/`ADC`/`SUB` for wide carry
  arithmetic and single-binary startup `CPUID` Auto-FMV dispatch pairing
  `PCLMULQDQ` and `PADDUSB + PSHUFB` fast paths with constant-time
  bit-sliced/SWAR scalar fallbacks, locking the Linux dispatch page `PROT_READ`
  via `mprotect` before `main` (and supporting downward-only
  `SIMPLEX_CPU=portable` / `SIMPLEX_FMV={0..3}` masking for forced-path
  equivalence testing).
- **Native `async` and linear `Fiber<T>` concurrency**: Asynchronous functions
  and `interface` methods are first-class values (`async (...) -> T`) producing
  uniform address-stable `Fiber<T>` handles without `Pin<Box<dyn Future>>` type
  erasure, per-fiber `64 KiB` stacks or special concurrency block syntax. Fibers
  and `List<Fiber<T>>` batches compose via postfix `.await`, `.all().await` and
  cancellation-safe `.race().await`, with compile-time linear settlement
  (forbidding detached fibers) and NLL borrow tracking across suspension points.
  I/O parks inside a caller-owned per-thread Reactor buffer (`11328` bytes with
  an `8192`-byte payload window): Linux `epoll`, Darwin `kqueue`, Windows
  `select`/IOCP. Monotonic `Deadline` values sit in a min-heap.
  Fiber `Drop` deregisters wait slots before `CLOSE`. `import net` binds
  `Host.net` (crest 14, flag 32768) only into binaries that import `net`.


#### Regexp and byte spans (#142)

A backtick literal is a compile-time `Regexp`. Its spelling occupies one line.
A backslash quotes the next byte for lexing, including a backtick, and the
formatter preserves the literal byte for byte. In a regular expression, ordinary
bytes and UTF-8 sequences match literally. Escapes cover control characters,
metacharacters, hex bytes (`\xHH`), and the ASCII classes `\d`, `\w` and
`\s` and their complements. Classes support ranges and negation. Groups use
`(...)` and `(?:...)`. Flags `(?i)`, `(?m)` and `(?s)` at a pattern or group
start enable ASCII case folding, line anchors and newline-matching dot,
respectively. Alternatives, concatenation, anchors and bounded or unbounded
repeats compile to a Thompson automaton.

The compiler gives malformed syntax, backreferences, and patterns above the
automaton budget `lexical.regexp` (77). The budget is 96 states, including the
accepting state. Explicit repeat bounds are at most 64. Lowering places the
automaton in the native read-only data pool using four bytes per instruction
and separate bitmaps for character classes. The matcher visits each state at
most once per subject position, using fixed stack storage. Search chooses the
leftmost match and its longest extent. Replaying the automaton for each requested
capture keeps memory bounded and preserves linear time in the subject length.

- `subject ~ pattern` performs an unanchored search and returns `bool`. The
  operator has comparison precedence. A top-level `bucket name(...) -> Enum on subject`
  declaration tries literal `Regexp` patterns in order and requires a final `_`
  arm. Each arm produces a pure expression of the declared named `Enum` type.
  Both forms accept `Text` and `&[u8]`.
- `subject.prefix(pattern)` returns the longest match starting at byte zero.
  `bytes.prefixat(at, pattern)` starts at the supplied byte offset and returns
  zero for an out-of-range offset. `subject.find(pattern)` returns the
  half-open byte span as `[usize; 2]`. A miss gives `[1, 0]`.
- `text.strip(pattern)` removes a match touching either edge. It prefers the
  prefix when the match touches both edges. `text.capture<K>(literal)` and
  `bytes.spans<K>(literal)` select the first `K` groups in opening-parenthesis
  order. The literal must have at least `K` groups and `K` must be 1 through 8.
  Missing groups give empty Text or `[1, 0]` respectively. Both operations
  return fixed-size arrays.
- Text equality compares exact bytes, including comparisons with `&[u8]`.
  `text.write(dest, at)` copies the bytes that fit into `&var [u8]`, returning
  the next offset. An offset at or beyond the destination length returns
  unchanged.

The lexer refuses single-quoted character literals with `lexical.character` (8).
The model refuses `Text` indexing, slicing, `.len()`, and equality or inequality
involving an empty string literal with `model.text` (78). An empty `Text` can be
tested with `^$`. Byte slices (`&[u8]`) retain indexing, slicing and `.len()`.

#### Struct field shorthand, functional update and borrowed deref (#146)

A struct literal uses field shorthand when the value is the same identifier as
the field: `Type { field }`. Writing `field: field` reports `surface.record`
(`85`). Distinct names keep `name: expr`, so mixed literals
`Type { field, other: expr }` remain legal.

A functional update copies the remaining fields from one base:
`Type { changed: expr, ..base }`. An empty update `Type { ..base }` reports
`surface.record`. Two or more manual `f: base.f` copies from the same base
inside one literal also report `surface.record`.

Borrowed whole-value deref reads and writes a complete `T` through a borrow.
`*ref` copies from `&T` or `&var T` when `T : Copy`. `*slot = value` writes
through `&var T` and keeps the existing move and borrow-conflict checks.
`*ref` does not move a non-`Copy` value out of a borrow.

#### Lexical `view` bundles, `param <= 4` and signature cohesion (#143, #171)

Cohesive borrow bundles use first-class `'a`-free lexical views:
`[pub] view Name[<T>] { ... }` (`field <= 6`, reporting `model.field` (`76`)).
Unlike owning `struct`s (which forbid borrow fields with `borrow.storage` (`47`)),
a `view` bundles read-only and mutable borrows (`&T`, `&var T`, `&[T]`,
`&var [T]`), scalars, and nested `view`s without lifetime annotations, supports
same-name `{ field }` shorthand and `..base` record updates (`surface.record`
(`85`)), participates in `View : Interface { ... }` conformances, and admits
`View : Copy {}` iff no field (directly or transitively) carries `&var`
(`borrow.copy` (`56`)). Views remain strictly lexical: storing a `view` inside a
`struct`, `enum`, `[V; N]`, `List<V>`, or `&[V]` reports `borrow.storage`
(`47`), exposing a `view` across `pub dylib` is refused, and returning or
escaping a `view` derived from a local variable reports `borrow.escape` (`52`)
while parameter-derived `view` returns and NLL last-use release remain legal.

Every function, `bucket`, method and closure admits at most 4 parameters
(`param <= 4`), reporting `module.arity` (`89`). Within any single `.sx` file,
any unordered pair `{T1, T2}` of bare basic parameter types — primitive scalars,
borrows of primitive scalars, bare slices (`&[T]`, `&var [T]`), and fixed-size
arrays (`[T; N]`, `&[T; N]`, `&var [T; N]`), piercing `type` aliases while
excluding named `struct`, `view`, `enum`, `interface`, `Text`, `Regexp`,
`List<T>`, `Fiber<T>`, `Option<T>`, `Result<T, E>`, `Range<T>`, `Order`,
`Pool<T>`, `Id<T>`, `Span<T>`, and generic type parameters — may appear in at
most 2 function or `bucket` signatures (`extern`, `Type : Interface` conformance methods, and
`@derive` exempt), reporting `module.signature` (`90`) when exceeded.

#### Layer-0 I/O currency (#170)

Byte exchange uses the built-in read-only slice `&[u8]`, mutable slice
`&var [u8]`, and fixed-size array `[u8; N]`. The array supplies inline
storage and borrows as either slice. These types are the shared byte
representation across the host and independent Lemmas.

`Fault` is a zero-import, payload-less enum. A `switch` can cover all eight
variants. `Result<T, Fault>` uses the ordinary `Result` and postfix `?`
rules from #147, preserving the exact variant on propagation.

| Variant | Meaning |
| --- | --- |
| `end` | Clean exhaustion, such as EOF or the end of a directory scan. |
| `full` | The caller's destination buffer is too small. |
| `denied` | The caller lacks permission. |
| `busy` | The resource is occupied or a lock is contended. |
| `expired` | A monotonic deadline has elapsed. |
| `alien` | The platform or volume lacks the requested capability. |
| `fault` | A deterministic failure, such as known corruption or an operation known to have had no effect. |
| `unknown` | A durability barrier failed and the commit outcome is unknown. The caller must surface or reconcile the uncertainty before replaying. |

The three zero-import interfaces use the normal `Type : Interface` conformance
syntax and existing interface borrows and generic bounds. Parameter names
follow the single-word vocabulary from #154.

```sx
interface Pull {
    fn pull(self: &var Self, target: &var [u8]) -> Result<usize, Fault>
}

interface Push {
    fn push(self: &var Self, source: &[u8]) -> Result<usize, Fault>
}

interface Place {
    fn load(self: &var Self, offset: u64, target: &var [u8]) -> Result<usize, Fault>
    fn store(self: &var Self, offset: u64, source: &[u8]) -> Result<usize, Fault>
}
```

`Pull` and `Push` provide sequential operations and each supports borrowed
single-method closures. `Place` operates at explicit byte offsets. Each
success carries the number of bytes transferred within the supplied slice.

Layer-2 protocol, format, and crypto Lemmas are Sans-I/O. They operate
synchronously on slices or the three currency interfaces. Asynchronous host
adapters await readiness at the boundary and feed those same synchronous
operations. The language defines one interface family for both uses.

#### Orthogonal built-in host capabilities: `clock`, `entropy`, `env`, `process` (#167)

Under Capability-by-Import (#166), four core OS capabilities are provided as
built-in compiler-staged modules (`import clock`, `import entropy`, `import env`,
`import process`) with uniform `Result<T, Fault>` error semantics from #170:

- **Linux zero-`libc.so.6` direct syscall contract**: Every Linux x86_64
  executable using `clock`, `entropy`, `env`, or `process` lowers exclusively to
  direct Linux `syscall` instructions (and entry-stack `argc`/`argv`/`envp`
  inspection), emitting **zero** `libc.so.6` `DT_NEEDED` entries (`readelf -d`).
- **Windows on-demand PE32+ IAT pruning**: `clock`, `env`, and `process` bind
  only the referenced `KERNEL32.dll` APIs; `entropy` binds
  `bcrypt.dll!BCryptGenRandom` only when `entropy` is referenced; `ws2_32.dll`
  is never emitted unless `net` is referenced.
- **Darwin on-demand `libSystem.B.dylib` symbols**: `darwin-aarch64` binds only
  the `libSystem.B.dylib` symbols required by the referenced capability modules
  (`_clock_gettime`/`_nanosleep`/`___error` for `clock`, `_getentropy` for
  `entropy`, `__NSGetEnviron` for `env`, and POSIX spawn/pipe/kill/wait symbols
  for `process`).
- **`Fault` mapping**: OS error codes map deterministically to `Fault` variants:
  permission errors (`EACCES`/`EPERM`) -> `Fault.denied`, destination buffer too
  small (`ERANGE`) -> `Fault.full`, resource busy/contended (`EBUSY`/`EAGAIN`) ->
  `Fault.busy`, unsupported platform capability (`ENOSYS`/`ENOTSUP`) ->
  `Fault.alien`, EOF/exhaustion -> `Fault.end`, and deterministic invalid input
  or syscall failure -> `Fault.fault`.

Module surfaces:

```sx
// import clock — wall clock, monotonic clock, and sleep (no calendar/timezone/cron)
pub fn wall() -> Result<u64, Fault>              // UTC epoch nanoseconds
pub fn steady() -> Result<u64, Fault>            // Monotonic nanoseconds (CLOCK_MONOTONIC / QPC)
pub fn sleep(delay: u64) -> Result<usize, Fault> // Sleep nanoseconds (EINTR-safe)
pub fn pause(delay: u64) -> Result<usize, Fault> // Sleep milliseconds

// import entropy — OS CSPRNG fill (full fill or Fault, zero PRNG fallback)
pub fn fill(target: &var [u8]) -> Result<usize, Fault> // Linux getrandom loop / macOS <=256B getentropy loop / Windows BCryptGenRandom
pub fn random(target: &var [u8]) -> i64                // Raw byte-count fill compatibility wrapper

// import env — read-only process environment (no global mutable setenv)
pub fn count() -> usize                                                // Visible entry count (ignores Windows =C: drive entries)
pub fn find(key: &[u8], target: &var [u8]) -> Result<Option<usize>, Fault>  // Option.none if missing, Option.some(0) if empty, Fault.full if buffer too small; case-insensitive on Windows
pub fn entry(index: usize, target: &var [u8]) -> Result<Option<usize>, Fault> // KEY=VALUE entry at index
pub fn known(key: &[u8]) -> bool                                       // True iff key exists (even when value is empty)

// import process — argv, stdio, shell-free spawn, and single vs tree lifecycle
pub enum Scope { single, tree }       // Unix single pid vs isolated PGID; Windows single process vs Job Object
pub enum Stream { inherit, discard, pipe }
pub struct Spec { pub scope: Scope, pub input: Stream, pub output: Stream, pub error: Stream }
pub struct Child { pub id: i64, pub scope: Scope, pub input: i64, pub output: i64, pub error: i64, pub group: i64 }
pub struct Status { pub code: i64, pub signal: i64 }

pub fn count() -> usize
pub fn argument(index: usize, target: &var [u8]) -> Result<Option<usize>, Fault>
pub fn read(handle: i64, target: &var [u8]) -> Result<usize, Fault>
pub fn write(handle: i64, source: &[u8]) -> Result<usize, Fault>
pub fn close(handle: i64) -> Result<usize, Fault>
pub fn spawn(spec: Spec, command: &[u8], folder: &[u8], environ: &[u8]) -> Result<Child, Fault>
pub fn signal(child: Child, code: i64) -> Result<usize, Fault>
pub fn kill(child: Child) -> Result<usize, Fault>
pub fn wait(child: Child) -> Result<Status, Fault>
```

`process.spawn` executes `command` (NUL-separated `exe\0arg1\0...`) directly
without invoking a shell. `folder` sets the child working directory when
non-empty; `environ` supplies NUL-separated `K=V\0...` pairs when non-empty
(inheriting the current environment when empty). All newly created pipe handles
are non-inheritable by default (`O_CLOEXEC` on Unix, `HANDLE_FLAG_INHERIT`
cleared on Windows). `Scope.tree` isolates the child into a dedicated Unix
process group (`setpgid(0, 0)`) or Windows Job Object (`KILL_ON_JOB_CLOSE`) so
`process.signal` and `process.kill` target the entire descendant tree.

#### Filesystem capability (#169)

`import fs` provides opaque `File`, `Directory`, `Cursor`, and `Lock`
handles with explicit consuming operations `close`, `shut`, `stop`, and
`release`. All native handles default to non-inheritance. All path inputs are
byte slices holding nonempty, strictly valid UTF-8 without NUL, up to 4095
bytes. Windows converts to UTF-16 in native stack storage and uses wide
filesystem APIs. Normal paths retain each host filesystem's case and volume
semantics.

`fs.open(path, Access.read | Access.write | Access.create)` opens a regular
file. `Access.write` opens an existing file read/write. `Access.create`
opens or creates it read/write while preserving existing contents.
`fs.read(&file, offset, &var bytes)` and `fs.write(&file, offset, &bytes)`
transfer up to 8192 bytes per call and return the actual count, with a zero
read count at EOF. Offsets and lengths are explicit `u64` values bounded by
the signed 64-bit file range. Calls use Unix `pread` and `pwrite` on
descriptors opened without append mode, and a separate `OVERLAPPED` with
its own event for each Windows request. `fs.size` reads the byte length,
and `fs.truncate` sets it through `ftruncate` or `FileEndOfFileInfo`.
Page access uses explicit I/O with no memory mapping.

| Barrier | Linux | macOS | Windows |
| --- | --- | --- | --- |
| `fs.flush(&file)` | `fdatasync` | `fsync` | `FlushFileBuffers` |
| `fs.sync(&file)` | `fsync` | `fcntl(F_FULLFSYNC)` | `FlushFileBuffers` |
| `fs.persist(&directory)` | Directory `fsync` | Directory `fsync` | `Fault.alien` |

The directory barrier covers the containing directory. A cross-directory
rename can require barriers on both directories. Unsupported operations
return `Fault.alien` and failed barriers with uncertain durability return
`Fault.unknown`. `fs.rename(source, target)` atomically renames on one
volume using native replacement rules and refuses a cross-volume move.
Rename alone conveys no durability guarantee.

`fs.cursor(path)` opens an independent scan. `fs.next(&var cursor, &var
bytes)` returns the UTF-8 name length as `Entry.name`, reports a malformed
native name as `Entry.alien`, or reports exhaustion as `Entry.end`. A host
enumeration failure is returned as a `Fault` and remains the terminal state.
Use storage for up to 4095 name bytes to avoid `Fault.full` after advancing.
While positioned at `Entry.alien`, the caller may `fs.remove` the current
entry or `fs.repair` it to a valid UTF-8 leaf in the same directory. These
operations use the open directory and its current native name internally.
The next advance or successful rescue clears the current rescue reference.

`fs.lock(path, Lease.shared | Lease.exclusive)` acquires a nonblocking
process lock on a caller-chosen sidecar file. A competing acquisition
returns `Fault.busy`. Contenders use the same stable sidecar path and keep
it in place while acquiring or holding locks. Explicit release and process
exit release the lock. Unix uses `flock`, and Windows locks the first byte
with `LockFileEx`.

Linux uses direct syscalls with zero libc dependencies. Darwin binds
`libSystem.B.dylib`. PE32+ binds the wide file and I/O APIs from
`KERNEL32.dll` and uses `ntdll.dll` for directory-relative repair of
malformed UTF-16 names. Native builds consume the checked-in shim encodings.

#### Network capability (#168, #371)

`import net` provides `Kind` (`stream` IPv4 TCP, `packet` IPv4 UDP, `local` Unix
stream, `wide` IPv6 TCP, `gram` IPv6 UDP), linear `Socket` with a caller-owned
11328-byte Reactor + I/O buffer (3136-byte reactor/header plus an 8192-byte
payload window), and 14 public operations (`open`, `close`, `bind`, `listen`,
`connect`, `accept`, `read`, `write`, `local`, `peer`, `arm`, `poll`, `wait`,
`free`). Combined buffers place the I/O header at offset 3104 (`handle` at 3104,
`value` at 3112, `fiber` at 3120, explicit payload length `length` at 3128) and
payload at 3136. Wrappers return `Fault.busy` when non-blocking operations park
a wait slot, enabling either synchronous `poll` or asynchronous `wait(...).await`
readiness waits; `connect` checks `SO_ERROR` and `EISCONN` for idempotent
non-blocking completion and async error detection; `close` issues `DROP` then
`CLOSE`. Linux extras are `.text` syscalls with zero libc (`MSG_NOSIGNAL` on
writes). Darwin binds `libSystem.B.dylib` kqueue and POSIX socket entry points
(`SO_NOSIGPIPE`, `FD_CLOEXEC`, `O_NONBLOCK` on opened and accepted descriptors).
PE32+ binds `ws2_32.dll` and `KERNEL32.dll` only when `import net` is present,
initializes Winsock2 via `WSAStartup` on first reactor boot, waits on socket
readiness via `select` (monitoring `wfds` and `efds` for non-blocking `connect`)
while keeping `GetQueuedCompletionStatus` for pure timer `arm` slots.
Sub-millisecond remainders round up to at least 1 ms for epoll and
`GetQueuedCompletionStatus`; kqueue keeps remaining nanoseconds on `timespec`
and Winsock `select` rounds up to microseconds on `timeval`.

#### Structured OS threads and Futex-family `Lock<T>` (#173)

`import thread` provides Futex-family mutual exclusion (`Lock<T>`, `Guard<T>`)
and structured OS threads (`Task`, `Handle`, `spawn`, `join`) through the
compiler-staged `/\0/thread.sx` module and `Host.thread` (slot 18, capability
bit `65536`):

- **Futex-family `Lock<T>` and `Guard<T>`**: `thread.lock<T>(value)` allocates
  a heap-stable 64-byte OS lock cell and a 1-element `List<T>` cell so `Lock<T>`
  can be shared via `&Lock<T>` across OS threads and automatically freed on
  scope exit. `thread.acquire<T>(&lock)` acquires the lock and returns a linear,
  lexical `Guard<T>` view exposing `pub slot: &var [T]`. `thread.release<T>(guard)`
  consumes the guard and unlocks immediately; leaving scope (including `early`,
  `break`, `continue`, `?`, or loop back-edge) deterministically auto-unlocks
  any unconsumed `Guard<T>`.
- **Compile-time forbid `.await` under lock (`async.lock`, rule `105`, exit 7)**:
  At every `.await` site inside an `async fn`, the compiler scans all live
  (unmoved) locals in scope; if any local is or contains a `Guard<T>`, compilation
  is refused with `async.lock` (exit 7). Explicitly consuming the guard via
  `thread.release(guard)` or letting its lexical scope end before `.await`
  permits suspension.
- **Structured OS thread `spawn`/`join`**: `thread.spawn(task: &Task)` spawns a
  real OS thread executing `task.run() -> i64` and returns `Result<Handle, Fault>`.
  `thread.join(handle)` waits for completion, reclaims thread resources, and
  returns `Result<i64, Fault>`. Any unjoined `Handle` leaving scope is
  deterministically auto-joined before the enclosing stack frame tears down.
- **Tri-OS native backends**
  - **Linux x86_64 (zero-`libc.so.6`)**: 3-state atomic `SYS_futex`
    (`FUTEX_WAIT_PRIVATE`/`FUTEX_WAKE_PRIVATE`) for `Lock<T>`, and direct
    `SYS_mmap` + `SYS_clone` (`CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_SYSVSEM|CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID`)
    + `SYS_exit` + `FUTEX_WAIT` join + `SYS_munmap`, emitting zero `libc.so.6`
    `DT_NEEDED` entries.
  - **Windows x86_64 (`KERNEL32.dll` only)**: `SRWLOCK`
    (`AcquireSRWLockExclusive`/`ReleaseSRWLockExclusive`/`TryAcquireSRWLockExclusive`)
    and `CreateThread`/`WaitForSingleObject`/`CloseHandle` with on-demand PE32+
    IAT pruning.
  - **macOS ARM64 (`libSystem.B.dylib`)**: `os_unfair_lock`
    (`_os_unfair_lock_lock`/`_os_unfair_lock_unlock`/`_os_unfair_lock_trylock`)
    and `_pthread_create`/`_pthread_join` with on-demand Mach-O bindings.

#### Append-only contiguous pools and compact handles (#150)

Recursive ASTs, IR graphs, DAGs and cyclic structures live inside built-in
append-only contiguous pools (`Pool<T>`) indexed by compact handles (`Id<T>` and
`Span<T>`) rather than raw heap pointers, `Box`, `Rc`/`Arc` or lifetime
annotations:

- **`Pool<T>`**: An owned, append-only contiguous heap buffer (`(ptr, len, cap)`,
  24 bytes, no `remove`) requiring `T: Copy`; non-`Copy` element types and
  direct infinite by-value struct/enum self-recursion (unbroken by `Id<T>` or
  `Span<T>`) are refused with `model.pool` (`91`). `Pool.empty()` / `Pool.new()`
  constructs an empty pool, `.len()` / `.cap()` inspect counts, `.all()` returns
  a `Span<T>` covering all allocated elements, and every owned `Pool<T>` is
  freed in $O(1)$ on scope exit, overwrite, `early`, `break`, `continue`, `?`,
  or `Fiber<T>` cancellation.
- **`Id<T>` and `Span<T>`**: `Id<T>` is a 4-byte `Copy` relative slot (`u32`,
  valid range `0..0xffff_ffff`, `.index() -> usize`); `Span<T>` is an 8-byte
  `Copy` contiguous range `(start: u32, len: u32)` (`.start() -> usize`,
  `.len() -> usize`). `pool[id]` performs a bounds-checked `Copy` read (ending
  the pool borrow immediately) and `pool[id] = val` updates a slot through
  mutable access. `pool[span]`, `&pool[span]` and `&var pool[span]` produce
  overflow-safe zero-cost `&[T]` / `&var [T]` slices whose borrow is tied to
  `pool`; attempting to grow, write or move `pool` while a `Span<T>` slice view
  (or `for x in pool[span]` loop) is live is refused with `borrow.pool` (`92`).
- **4-byte `Option<Id<T>>` niche ABI**: Built-in `Option<Id<T>>` (and any
  user-defined 2-variant `{ unit, Id<T> }` enum) packs into 4 bytes using
  `0xffff_ffff` as the `none` sentinel (`size<Option<Id<T>>>() == 4`),
  preserved uniformly in fields, arrays, postfix `?`, native x86_64/ARM64 calls
  and `pub dylib` transparent ABI boundaries.
- **Write-side post-order anchored insertion (`pool <- expr`)**: `<-` is a
  distinct lowest-precedence right-associative operator (`a < -b` remains
  comparison with unary negation). Inside `pool <- expr` for `pool: Pool<T>`,
  sub-expressions in `Id<T>` positions that evaluate to `T` are inserted in
  bottom-up post-order without re-entrant `&var pool` conflicts; `[e1, e2, ...]`,
  `[v; N]` and `[]` in `Span<T>` positions append a contiguous run (after
  evaluating nested descendants) and return their `Span<T>`. Existing `Id<T>`
  and `Span<T>` values pass through unchanged (enabling shared DAGs and cyclic
  graphs), while implicit cross-pool `Id<U>` (`U != T`) insertion is refused
  with `model.pool` (`91`).
- **Read-side anchored pattern matching**: `switch pool[id] { ... }` copies out
  the indexed `T` before arm execution so arms may freely append to or mutate
  `pool`. Top-level `bucket name(...) -> Enum on pool[id] { Outer(Inner(x), right) => ..., _ => ... }`
  anchors nested constructor patterns to the header `pool`, descending through
  `Id<T>` slots and `Option<Id<T>>` niche tags via tag-first bounds-checked
  reads with mandatory `_ =>` fallback.

#### Domain modeling, slice combinators and interface contracts (#153)

- **Backed scalar `enum` and first-class `Range<T>`**: `enum Name : Scalar { variant = const_expr, ... }`
  assigns compile-time unique discriminants checked against `Scalar`'s exact bounds,
  reporting `model.backing` (`98`) on a non-scalar base, payload variant, missing
  `= expr`, out-of-range constant, or duplicate value. Backed enums provide
  zero-cost `val.raw() -> Scalar` and `Name.from(scalar) -> Option<Name>` using
  built-in `Option<T>` (`Option.some(T)`, `Option.none`). `low..high` constructs a
  first-class `Range<T>` (`low`, `high`) supporting `range.order(value) -> Order`
  (`Order.below`, `Order.within`, `Order.above`) and `for x in range`, alongside
  `for i in a..b`, `bucket` range arms, and half-open slice indexing `[..high]` /
  `[low..]`.
- **Refinement types (`refine`) and external projections (`map`)**:
  `[pub] refine Name : Base where <predicate>` binds `self` to a candidate `Base`
  with zero runtime layout overhead (`Copy` iff `Base : Copy`, `size<Name>() == size<Base>()`).
  Compile-time constant construction (`Name(expr)`, typed `const` bindings, and
  literal coercions) evaluates `<predicate>` statically and reports `model.refine`
  (`99`) on malformed predicates or failing constants; runtime `Name.parse(raw)`
  validates once at the boundary returning `Option<Name>`, while `val.raw()` and
  struct field reads project cleanly. `[pub] map Target : Protocol { field => spec }`
  declares a non-invasive exhaustive field mapping checked at compile time
  (`model.mapping`, `100` on missing, duplicate, or unknown fields), queryable via
  `mapped<Target, Protocol>()` and `mapping<Target, Protocol>().len()` in `comptime`.
- **Zero-allocation slice combinators**: `&[T]` and `&var [T]` (and `[T; N]` /
  `List<T>` receivers) lower `.find((x) { ... }) -> Option<T>`, `.any((x) { ... }) -> bool`,
  `.all((x) { ... }) -> bool`, `.fold(init, (acc, x) { ... }) -> U`, checked
  in-place `dest.copy(src)` (requiring mutable `&var` destination), and
  element-wise slice `a == b` / `a != b` directly to stack-resident loops without
  heap allocation.
- **`interface` compile-time contracts**: `interface Name { comptime { assert(...) } fn ... }`
  evaluates its `comptime` pre-conditions with `Self` bound to each conforming
  type at attachment (`Target : Name` and `@derive(Name)`), reporting contract
  failures directly at the conformance declaration header.

#### Purified single-word lexicon, compounds and roles (#154, #189)

The compiler embeds a deterministic purified single-word lexicon. Identifiers
must be atomic entries of that table or declared Bailiwick terms. A normalized
word that splits into two or more known stems (each segment at least 2
characters and at least one at least 3, including programming stems such as
`dir`, `len`, `buf` and `idx`) reports `lexical.compound` (`95`). Other
concatenated compounds (`filldistancesstep`), banned English compounds
(`filename`, `filepath`, `username`), and unapproved abbreviations (`nimp`,
`cnt`, `idx`, `tmp`) report `lexical.vocabulary` (`93`). Banned compounds
decompose through module or field structure (`file.name`, `user.name`).

Orthogonal AST-shape masks refuse a word only in the shapes that carry its
bit: poison words everywhere, tuple disguises on nominal types, `first` /
`second` / `third` on data fields, scratch abbreviations on paths, nominals,
interfaces and published contracts, pure state adjectives on paths, nominals,
interfaces and mutating void functions, imperative mutation verbs on nominals
and `bucket` classifiers, prepositions on paths, nominals and interfaces, and
quantitative nouns on explicit `bool` bindings. The scratch abbreviation `op` is refused on a published contract. `data` is refused when bound to a raw integer array, including a field such as `data: [usize; 4]`. A hit reports `lexical.role`
(`96`). Zero-derivation nouns such as `span` and `lock`, and `bucket`
classifiers `classify` and `decode` stay legal. Role auditing applies to
specification sources and production sources.

Each Lemma, App and workspace `simplex.toml` may declare `terms` with at most
20 domain words. The workspace root is the only pool. Lemma and App members inherit the root pool. A root term is used when any member references it; one unused
root term fails `build` once with `module.vocabulary` (`94`). Entries are
lowercase single words. A compound, a lexicon stem (including a refusal-masked
name such as `helper`, `legacy` or `context`), a duplicate, a quota greater
than 20, or a declared term that the bailiwick never references reports
`module.vocabulary` (`94`). Acronyms that are not lexicon stems, such as `ssa`
and `abi`, remain admissible when used. `seal` and `publish` reject a package
whose declared terms are not all referenced (`module.vocabulary`, before `source.tar`
is written) and otherwise emit only that consumed list.

Per Lemma and per App, distinct structural vocabulary size `V` stays inside a
loose sublinear envelope of source scale `N`: `V <= V0 + alpha * N` with
`V0 = 96` and `alpha = 2/5` (`5 * V <= 480 + 2 * N`). Excess
reports `module.vocabulary` (`94`). The baseline `V0` leaves room for precise
atoms such as `quotient` and `addend`. Developers do not maintain a wholesale
identifier whitelist file.

The matching Linux x86_64 seed SHA-256 is
`21804d24cabcf8827b5e82763ffead612abbea88483bd5e1dbada36479307d88`.

### 4. Metaprogramming, compilation, linking and verification

- **Isomorphic `comptime` and typed `@` decorators (no token macros)**:
  Compile-time evaluation (`comptime { ... }`, `comptime` parameters, `assert`,
  `fields<T>()` / `variants<T>()` / `size<T>()` reflection and `comptime for`
  field unrolling) pairs with declaration-level and member-level `@` decorators
  — zero separate `proc-macro` crate or `TokenStream` soup. Function decorators
  wrap synchronous and `async` functions inline without altering their
  signatures; `@derive(...)` synthesizes closed `Type : Interface` conformances
  without mutating transparent `struct` layouts; field tags are inspected via
  `has(field, tag)`; `@caller` injects zero-noise call-site provenance via
  `caller()`; and `embed("...")` confines read-only static assets strictly
  inside the package root. Expression-level AST rewrite macros are forbidden.
- **Zero unit-test syntax and zero `cfg` binary split**: Simplex permanently
  omits built-in unit-test constructs (`test` blocks, `@test`) and conditional
  compilation gates (`@cfg`). Every `.sx` source tree compiles into one exact
  production artifact; local invariants belong in `comptime { assert(...) }`,
  and behavioral contracts are verified exclusively through fast native builds
  paired with isolated black-box process trials (`Seatrial`) and function-level
  causal observation (`Locus`).
- **`no llvm` and first-class `dylib` ABI boundary**: Native machine-code
  generation without LLVM pairs with `pub dylib` / prologue `dylib path.leaf`
  dynamic library boundaries (zero-`dyn` `&Interface` fat-pointer dispatch,
  cross-`dylib` conformances, library-internal monomorphization and transparent
  layouts), targeting millisecond incremental builds so black-box integration
  trials run at inner-loop speed.
- **Deterministic SSA optimization (#368)**. Contification joins eligible
  direct leaf calls before SSA optimization and retains the original call
  when its eligibility or expansion budget fails. The SSA pass shares pure
  expressions along the dominator tree in one traversal. For eligible large
  aggregate returns, destination-passing style lets a forwarding routine
  pass its caller's return buffer to the callee. The callee constructs the
  result in that buffer, eliminating an intermediate copy on both native
  architectures.

## Target-neutral substrate and tri-OS binary ABI contract

Compiler diagnostics use the routine's symbol and a byte offset within its
source. The stack IR stores declaration offsets relative to the routine name
and the byte widths of the three largest named locals in its frame header.
SSA instructions retain the originating IR word index in their encoded
operand ranges. A failed machine shard carries the rule and routine ordinal
through the ordered merge. The CLI resolves these coordinates against the
formatted source when it renders a diagnostic. Source attribution does not
allocate a parallel instruction table or add sections to the emitted image.

1. **Target-neutral compilation pipeline (`HIR -> LIR -> Target -> Object`)**:
   `simplex-hir` lowers monomorphized `.sx` modules into target-isomorphic
   Block-Arg SSA (`simplex-ir`) preserving aggregate byte layouts, hardware
   memory ordering primitives and abstract linkages (`System`, `Dynamic`);
   `simplex-ir::prepare` lowers `async` functions and `Fiber<T>` operations into
   synchronous state-machine routines; `simplex-target` runs table-driven
   linear-scan register allocation and native instruction encoding; and
   `simplex-object` emits native executables and shared libraries without LLVM,
   external linkers or platform SDKs, unlinking any prior output path before
   writing so OS vnode code-signing caches never observe mutated pages.
2. **Zero-stack address-stable `Fiber<T>` continuation frame**: Each spawned
   fiber allocates a compact heap continuation frame prefixed by a uniform
   cross-`dylib` `FiberHeader` (`step`, `cancel`, `child`, `state`, `size`,
   inline `result` storage and suspension-live locals) stepped directly on the
   host thread stack with zero assembly context-switch stubs; `.all().await`
   polls round-robin and `.race().await` cancels uncompleted losers in reverse
   declaration order.
3. **Deterministic `dylib` mangling**: Exported symbols use deterministic names
   `sx$<ns>$<module>$<name>` and interface dispatch tables use
   `sx$vt$<ns>$<module>$<Type>$<Interface>` (prefixed with `_` in Mach-O symbol
   tables on Apple Silicon).
4. **Tri-OS calling conventions and binary containers**:
   - **`linux-x86_64` (`ELF64` + System V AMD64)**: Up to six GP arguments in
     `rdi, rsi, rdx, rcx, r8, r9` and eight FP arguments in `xmm0..7`; `9..=16 B`
     pairs and aggregates pass in consecutive registers and return in `rax + rdx`;
     aggregates above `16 B` use a hidden `rdi` `sret` pointer; emits standalone
     static `ET_EXEC` when dependency-free (including executables using the host
     runtime, which emits direct Linux syscalls with zero `libc.so.6`
     `DT_NEEDED`), dynamic `PT_INTERP` PIE when linking `<stem>.so`
     (`DT_RUNPATH=$ORIGIN`), and `ET_DYN` `<stem>.so` shared libraries.
   - **`windows-x86_64` (`PE32+` + Microsoft x64)**: Up to four arguments in
     `rcx/xmm0, rdx/xmm1, r8/xmm2, r9/xmm3` with mandatory `32 B` caller shadow
     space and `16 B` stack alignment before every call; `1, 2, 4, 8 B` values
     pass in registers while pairs (`16 B`) and all other aggregates pass via
     caller stack-copy pointers and return via hidden `rcx` `sret` pointer;
     links `KERNEL32.dll` (`ExitProcess`) on every executable, and on demand
     groups further PE32+ IAT DLLs from referenced host primitives (`msvcrt.dll`
     / `ucrtbase.dll` for file `Host.*`, `bcrypt.dll!BCryptGenRandom` only when
     `entropy` is referenced, `ws2_32.dll` only when `net` is referenced) plus
     `<stem>.dll` with ASCII-sorted `.edata` exports and `.reloc` `DIR64` base
     relocations.
   - **`darwin-aarch64` (`Mach-O 64` + Apple AAPCS64)**: Up to eight GP
     arguments in `x0..x7` and eight FP arguments in `d0..d7`; `9..=16 B` pairs
     and aggregates pass in consecutive register pairs and return in `x0 + x1`;
     aggregates above `16 B` return via dedicated `x8` indirect result register
     and pass via caller stack-copy pointers; enforces `16 KiB` Mach-O segment
     alignment paired with `4 KiB` `ADRP` page addressing, `LC_UUID`,
     `LC_DYLD_CHAINED_FIXUPS`, `LC_DYLD_EXPORTS_TRIE`
     (`@executable_path/<stem>.dylib`), `/usr/lib/libSystem.B.dylib` and
     built-in SHA-256 `CodeDirectory` (`LC_CODE_SIGNATURE`).
   - **Host process runtime**: Source-level `extern "c"` is refused at parse
     with `module.extern` (`39`, exit 7). Host access is Capability-by-Import:
     orthogonal namespaces `fs`, `net`, `process`, `clock`, `entropy`, `env`
     (plus compiler-recognized `Host.*`). `clock`, `entropy`, `env`, and
     `process` are compiler-staged built-in modules (#167) lowering to
     dedicated host opcodes (`Host.entropy`, `Host.clock`, `Host.env`,
     `Host.process`) with strict on-demand backend emission: Linux emits direct
     syscalls only (zero `libc.so.6` `DT_NEEDED`), Windows emits `KERNEL32.dll`
     plus `bcrypt.dll!BCryptGenRandom` only when `entropy` is referenced (and
     never `ws2_32.dll` unless `net` is referenced), and Darwin binds only the
     referenced `libSystem.B.dylib` symbols. File `Host.*` operations (`Host.count`,
     `Host.span`, `Host.load`, `Host.open`, `Host.read`, `Host.write`,
     `Host.close`, `Host.finish` — never raw `free`) still lower to the local
     host runtime ABI (`sx$rt$*` slots) when an executable uses them. Linux captures
     `argc`/`argv` from the entry stack and performs `openat`/`read`/`write`/
     `close` with raw syscalls, so the image stays standalone. Windows calls
     msvcrt `__getmainargs` (ucrtbase does not export it) and ucrt
     `_open`/`_read`/`_write`/`_close` with binary flags. A negative handle
     returns `-1` without entering the CRT. The command line is the process
     ANSI code page, not UTF-16. Callers pass those bytes unchanged into
     `open`. The measured page was 936, where `样例 输入.sx` is the 12 bytes
     `d1 f9 c0 fd 20 ca e4 c8 eb 2e 73 78`. The 16-byte UTF-8 spelling is
     kept as-is and `_open` fails. Linux and Darwin pass argv bytes through,
     so the same name arrives as that UTF-8 sequence. On Windows a directory
     fails inside `_open`; Linux and Darwin open it and the following read
     fails.
     Darwin reads `LC_MAIN`'s `x0`/`x1` and calls libSystem. `main` remains
     `() -> i64`. Without `--target`, the driver probes the running host and
     emits that platform's format. Output attempts staging in the target
     directory and falls back to reopening and writing the full path when
     staging is unavailable. Replacement of an executable recreates its
     inode before direct writes, which invalidates cached code-signature pages
     on Darwin. The language still
     cannot form a slice from a raw pointer, so `sx$rt$load` still fills a
     caller buffer and appends a NUL. `import host` is the consumer surface:
     `count`, `span`, `argument(index, dest)`, `open(path, kind)`,
     `read(handle, dest)`, `write(handle, src)`, `close(handle)`, and
     `finish(folder, path, mode)`. Slice
     length is the caller's capacity. `open` copies the slice into a
     4096-byte routine buffer and appends the NUL; a longer path returns
     `-1`. Darwin passes `open`'s mode on the stack because the libSystem
     argument is variadic.
     A shared library that references the runtime is refused.

## Library identity, mechanical seal and S3 distribution

1. **Four-tuple Lemma identity (`Coordinate`) and three-tier `x.y.z` law**:
   Every published Lemma release is uniquely addressed by four mandatory
   fields `(scope, name, version, channel)` — where `scope` is a lowercase
   `singleword` and `name` is a 1- or 2-level dot-separated lowercase
   `singleword` (`package` or `package.subpackage`) — with zero defaults and
   zero pre-release or build-metadata version suffixes:
   - **`x` (Architectural Epoch)**: Full paradigm or architectural overhaul
     governed by explicit human authorization (`--epoch`); routine automated
     publishes across `x` fail closed (`0.y.z` carries no special exemption).
   - **`y` (Breaking)**: Any removal or modification of an existing `pub`
     signature, `pub` struct field offset/size/alignment, `pub` enum discriminant
     or variant payload layout, or `pub` interface vtable slot order.
   - **`z` (Compatible)**: Any evolution that preserves 100% of prior `pub`
     declarations and `pub` ABI layouts, covering both private implementation
     edits and purely additive `pub` exports.
   - **`channel`**: First-class exact-match coordinate atom (`stable`, `rc`,
     `canary`, etc.); the compiler enforces exact equality with zero cross-channel
     ranking or fallback, leaving channel admission policy to repository guards.
2. **Lockfile-free manifests (`simplex.lemma/v1`, `simplex.workspace/v1`)**:
   Lemma manifests (`simplex.toml`) declare `[lemma]` (zero `entry` field;
   directory-is-Lemma), optional `terms` (`<= 20` domain words, no compounds;
   `#154`), and `[dependencies]` using only complete 4-tuple
   coordinates, `{ workspace = "*" }`, or `{ workspace = "pkg.sub" }` workspace
   references, with multi-Lemma workspaces organized under `lemmas/*`. Fuzzy
   version ranges (`^`, `~`, `>=`, `*`), missing `channel` fields, `[library]`,
   `entry`, and any `simplex.lock` file fail closed: because every external edge
   names an immutable SHA-256-sealed 4-tuple coordinate. Before loading
   source, `build`, `specs`, `seal`, and `publish` resolve transitive
   manifests to one coordinate per `(scope, name)`. Requests must agree on
   epoch `x`, minor `y`, and channel. The resolved coordinate uses the
   highest requested patch `z` in that group. Incompatible requests report
   `dependency coordinate conflict`, print both introduction chains, and
   exit 7. During `seal` and `publish`, workspace
   entries are mechanically rewritten to each workspace member's exact
   `Coordinate`, refusing unpublished workspace dependencies.
3. **Deterministic `source.tar` and mechanical `simplex.seal/v1` audit**:
   Source archives pack the rewritten `simplex.toml`, all `.sx` modules under
   the Lemma directory (zero barrel entry file; directory-wide `pub` surface),
   and Lemma assets in strict lexicographic path order with normalized metadata
   (`mtime=0`, `uid=0`, `gid=0`, `mode=0o644`). `seal.toml` records 64-hex
   SHA-256 digests for `source`, `api`, and `abi` plus dependency digests.
   The frontend resolves aliases and records normalized public signatures,
   constants, variants, and conformances in the API contract. The ABI contract
   records physical size, alignment, field offsets, enum payload layout,
   vtable order, and native call shape, including private types that determine
   a public layout. The `[contract]` section stores the individual surface
   and layout hashes. When auditing a semantic baseline, a patch must retain
   every prior contract record. Removed or changed records require a minor
   bump within the epoch. The API and ABI digests also bind incremental
   cache reuse.
4. **Create-Only S3 object store and `<16hex>` `dylib` isolation**:
   `AWS SigV4` (`AWS4-HMAC-SHA256`) publishes exclusively to
   `<scope>/<name>/<x.y.z>/<channel>/{source.tar, seal.toml}` with
   `If-None-Match: "*"` (`source.tar` first, `seal.toml` commit point; zero
   prebuilt binaries and zero compiler-held credentials, accepting public
   read-only `GET` without credentials). `Store::fetch` verifies coordinate
   equality and `sha256(source.tar) == seal.source` before populating
   `$SIMPLEX_HOME/cache/<scope>/<name>/<x.y.z>/<channel>/` with zero fallback.
   Cross-Lemma HIR derives a 16-hex-char SHA-256 digest (`"simplex.dylib/v1\0"
   + prefix`) to isolate symbols under `sx$<16hex>$<module>$<item>` and
   compiles `dylib` dependencies from verified source into `<16hex>.{so,dll,dylib}`
   shared libraries (zero `lib` prefix) with compile-time hash and output-path
   collision refusal.

## Native workspace

A root `simplex.toml` identifies the workspace. The same layout applies to
Simplex and to a repository using Simplex.

| Source | Unit | How it is used |
| --- | --- | --- |
| `lemmas/<name>/` | A reusable library with its own Lemma manifest | Apps and other Lemmas import modules under the existing dependency and visibility rules. |
| `apps/<name>/main.sx` | One executable with its own process entry | Build one named application or build all applications as separately runnable artifacts. |

The compiler CLI lives in `apps/simplex/` and consumes compiler modules from
fifteen strictly acyclic (0-back-edge DAG) workspace Lemmas under `lemmas/`:
foundational and formatting (`ir`, `site`, `ink`), manifest and Create-Only S3
packaging (`pack`), five front-end pipeline stages (`syntax -> model -> check ->
flow -> lower`), four back-end pipeline stages (`ssa -> machine -> {arm,
intel}`), tri-OS binary emission (`object`), and CLI orchestration (`cli`). A repository can add an API server or a worker by adding
another application. Each has its own entry and output and may share the same
Lemma. Changing a worker must allow building and running that worker alone.

The native driver embeds the read-only, code-addressed recovery authority
`simplex cookbook [--json] [CODE]`. Human and JSON output share one ordered
catalog, including `surface.bucket` and `module.file`. Each code identifies a trigger, a structural repair, evidence to
collect and a condition for retiring the recovery. Lookup requires no project,
manifest or store. This follows the organization’s [product guidance
authorities](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md#product-guidance-authorities).

The driver accepts `simplex format [--check] [PATH]`. The default scope is
the workspace. An explicit path selects a directory or one `.sx` source.
The formatter writes changed files only and preserves parse-failing files.
`--check` rejects a canonical byte mismatch with `surface.format` (`81`,
exit 7) and never writes source files.

A local build formats or checks sources before topology, frontend checks,
and emission. The workspace build loads the shared graph of Lemmas and Apps
and can emit zero binaries in a pure Lemma workspace.
`build --verify` (also used for a directory build without `-o`), `outline`,
`seal`, and `publish` use read-only formatting checks. A build containing
`{ ... }` skeleton stubs verifies the Bailiwick and exits 4 without
emitting binaries. `seal` and `publish` refuse stubs with exit 7. Unknown
subcommands such as `check` return usage exit 2.
A bare entry name resolves to an App at `apps/<name>/main.sx`.

`simplex outline ENTRY` lists a module's public declarations in source order.
Public methods in type implementation blocks have their own rows, with the
method's source line and a qualified signature such as
`pub fn Device.mirror(self: &Self, source: &place.Place) -> Status`.

### Demand-driven builds, hot cache, and zero-capability specs

Targeting a single application loads and compiles only the subgraph
reachable from that entry through its import edges, so unrelated broken seats
elsewhere in the workspace do not block an independent target build. Full
workspace builds and verification continue to check the entire shared Bailiwick
graph.

Local incremental state lives outside the repository under the `cache`
directory of the home path resolved from `--home` or `SIMPLEX_HOME`, leaving
the workspace tree free of generated cache folders or lockfiles. Each reachable
Lemma is keyed transitively by the compiler binary digest, workspace and
package manifests, seal metadata, sorted unit sources, and dependency keys.
Verified token tapes reside under `cache/lemmas`, verified semantic interfaces
and lowered intermediate representations reside under `cache/ir`, and
target-specific native machine-code shards reside under `cache/shards` keyed by
target triple, build mode, runtime layout, routine span, and referenced
intermediate code. Whole-target build and verification receipts sit under
`cache/build` and `cache/verify`. Every cache file carries a trailing SHA-256
integrity footer so truncated or altered files miss cleanly and trigger a
deterministic rebuild. When an upstream Lemma hits its cached verified
interface and native shard, the compiler reuses those artifacts directly and
skips redundant frontend checking, lowering, register allocation, and encoding
for that untouched package.

Both frontend and backend stages schedule work along the topological waves of
the acyclic Lemma dependency graph. Uncached sibling Lemmas in the same wave
run concurrently on worker threads for lexing, surface auditing, type and
borrow checking, lowering, and native machine-code generation, and heavy
multi-unit Lemmas further partition backend routine spans across range-sized
worker shards while the main thread merges chunks and writes cache artifacts in
deterministic topological order. Standard workspace executables built from
`apps/<name>/main.sx` embed a 4096-byte `RELEASE.IDENT.V2` slot (`.relid` on
ELF64 and PE32+, `__DATA,__relid` on Mach-O 64) carrying the normalized `<NAME>`
field prefix for offline Wharf binding. Because merging order and per-routine
layout depend solely on the canonical graph order rather than thread completion
timing, single-core runs, multi-core runs configured via `--jobs` or
`SIMPLEX_JOBS`, cold builds, and warm builds emit byte-for-byte identical
binaries across Linux, Windows, and Apple Silicon.

External unit specifications run through `simplex specs` over files placed
under `specs` directories outside production seats. Compatible cases are
batched into a minimal host executable cached under `cache/run` and sealed by a
receipt under `cache/specs` that records both the input key and the on-disk
executable digest; any truncation or byte modification forces a fresh rebuild
before execution. Specification sources may call only public module interfaces
and are refused with exit code seven if they import host capabilities, thread
primitives, dynamic libraries, or foreign function declarations.

Plumb Guard obtains the specs suite from `https://specs.simplex.perish.uk`
using the current stable baseline and runs `simplex specs .simplex/specs`.
The source delivery gate is `plumb guard`. Seatrial exercises distributed
binaries in black-box scenarios through their public interfaces. Native
self-bootstrap compares the second and third generations byte for byte.

## Cold-start method

Start from a known native Simplex executable for the host. Record its version,
platform, retrieval location and digest. From a clean checkout, use it to
build the compiler application, then invoke that application to rebuild itself.
Compare two successive native generations byte for byte. Change an observable
compiler behavior in an isolated copy and exercise it with the rebuilt compiler.
Run this generation check at integration time.

Rust retirement includes the developer workflow and the delivered compiler.
Run workspace verification with the native tool, compile and execute consumers
of the supported language and Fiber features, and load the resulting dynamic
libraries. Exercise Lemma sealing, API and ABI version checks, publication and
dependency retrieval in an isolated store. Rebuild and run the successor on
Linux x86_64, Windows x86_64 and Apple Silicon. Once these paths have native
owners, the Rust compiler, Cargo manifests and Rust-based gates can be removed.

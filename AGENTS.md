# Simplex

Read the canonical [PerishLab delivery governance](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)
at work start and again before delivery or Issue closure. That document owns
organization-wide Issue, pull-request, acceptance, version and release policy;
this file keeps repository-specific charter and constraints without copying it.

## Standing

`simplex` is a **candidate bailiwick** with completed 9-domain cold-start
specification, `Cycle 2` (`Substrate`) target-neutral zero-stack `Fiber<T>` +
tri-OS native backends, `Cycle 3` (`Package`) Create-Only S3 & 3-tier seal,
and `Cycle 4` (`Lemma`, `Project #13 · Simplex · Native`): the native `.sx`
compiler and Lemma system (`Coordinate` two-level `scope/package[.subpackage]` identity,
lockfile-free `simplex.lemma/v1` `[lemma]` & `simplex.workspace/v1` `lemmas/*`
manifests, `{ workspace = "pkg.sub" }`, directory-wide `surface::extract`,
mechanical `simplex.seal/v1` 3-tier `x.y.z` API/ABI gate, Create-Only S3 SigV4
distribution, cross-Lemma `import alias.mod` & `<16hex>.{so,dll,dylib}` zero-`lib`-prefix
compilation with hash/output collision guards, and
`simplex {build, seal, publish}`) are live and hardware-verified
across Linux, Windows 11, and Apple Silicon (`M4`); a released Depot `SKILL.md`
promise remains `unknown` until formal release. The Rust crates workspace is
retired. Daily compilation, guard, seal and publish run through the
native `.sx` driver.

## Explored question

How a general-purpose programming language and native compiler built directly
around structural clarity, ownership memory safety, fast non-LLVM machine-code
generation and first-class dynamic libraries (`dylib`) can make every program
that passes compilation inherently clean to read and sub-second to verify under
high-density human-agent collaboration. Previously, PerishLab carried that cost
externally through host-language syntax projections (`Ectropy`), heavy LLVM
rebuild serialization (`Plumb Guard` leases and cache parcels), and manual
discipline against host-language escape hatches.

## Responsibility

Simplex owns the `.sx` general-purpose language specification, the native workspace under `simplex.toml`, grammar, type and borrow checker, `comptime`/`meta` evaluator, 4-tuple library manifest/seal/audit and Create-Only S3 SigV4 store (`simplex-package`), standalone and cross-package `HIR -> LIR` and zero-stack `Fiber<T>` lowering (`simplex-hir`, `simplex-ir`), non-LLVM `x86_64`/`aarch64` native code generator (`simplex-target`), and zero-linker `ELF64`/`PE32+`/`Mach-O 64` binary emitter (`simplex-object`).

## Workspace topology

Root `simplex.toml` (`schema = "simplex.workspace/v1"`) names the workspace.
`lemmas/<name>/` is a reusable package with its own `simplex.toml`.
`apps/<name>/main.sx` is one program that can be built, run, and
delivered on its own. `tools/<name>.sx` is a repository-private tool, run by
name, and it may import Lemmas. A workspace build does not emit tools.
An ordinary repository uses the same discovery. A bare name opens
`apps/<name>/main.sx` when that file exists, otherwise `tools/<name>.sx`.
A path that contains `/` or ends in `.sx` is a file. `build` with no entry
writes one executable per app at the workspace root. The workspace schema
alone enables directory discovery. An explicit list for a category selects
its members. Root `build` verifies the whole-Bailiwick shared graph
(`lemmas/*`, `apps/*`, `tools/*.sx`), formats valid sources in place with
zero redundant writes, leaves parse-failing files unchanged, and emits
`apps/*` artifacts. A pure Lemma with no `apps/` still exits 0.
When any loaded source contains `{ ... }` skeleton stubs (`fn` or `struct`/`enum`/`view`),
`build` formats valid sources in place, runs whole-Bailiwick type, borrow,
contract, vocabulary and clone checks, writes a `path:line:col: skeleton stub`
notice on stderr without emitting binaries, and exits 4, while `seal` and
`publish` refuse `{ ... }` stubs with exit 7.

The production members are the compiler Lemma, the Simplex app and the guard
tool. The isolated workspace under `tools/workspace` contains two programs
sharing `witness.mark`, an argument-counting tool and a private sealing fixture.
The native compiler entry is `lemmas/compiler/cli/process.sx`.

From a clean checkout the matching fixed-digest native seed builds the first
driver. Linux x86_64 seed SHA-256 is
`21804d24cabcf8827b5e82763ffead612abbea88483bd5e1dbada36479307d88`.
Windows x86_64 seed SHA-256 is
`5a4f43c9612f0f6812aabf478b3200fa88c52a7e5e62bda6fd053d3b6c0ea44e`.
macOS ARM64 seed SHA-256 is
`9f22533ebe9fd91b1f1e048baf0833d0c21f9c0d09d66e875a4dfe1efd12dfa0`.

```sh
<seed> build lemmas/compiler/cli/process.sx -o ./sxc
./sxc build simplex -o ./simplex
./simplex build simplex -o ./simplex2
```

Successive builds from the same sources are byte-identical. Changing one
observable source changes the result. The driver defaults to its host target
and accepts explicit `--target` values `linux-x86_64`, `windows-x86_64` and
`darwin-aarch64`. All three backends emit their binaries directly without a
system linker. Daily lifecycle verbs are `build`, `seal` and `publish`.
Unknown subcommands including `check` and `format` return usage exit 2.
Repository-private tools such as `tools/guard.sx` still run as `./simplex guard`.

For a structural or vocabulary refusal, `simplex cookbook [--json] [CODE]`
is the read-only, code-addressed recovery authority, including `surface.bucket`
and `module.file`. Each entry gives its trigger, mechanical repair, evidence
to collect and exit condition.

```
./simplex build <target> -o <path>
./simplex build
./simplex prove
./simplex guard
./simplex guard tools/corpus/fault
./simplex seal tools/workspace/lemmas/parcel
./simplex publish tools/workspace/lemmas/parcel --home <existing-dir>
```

`prove` and `./simplex guard` with no argument read `tools/corpus/list`.
Guard also runs the executable, target, topology and package specimens.
`./simplex guard tools/corpus/fault` exits 7. The native package path
accepts a `simplex.lemma/v1` manifest. It audits an optional `--base` and
`--epoch` and writes `source.tar` and `seal.toml` under
`<home>/store/<scope>/<name>/<version>/<channel>/` with Create-Only semantics.
The seal includes API, ABI and archive hashes. Workspace dependencies are
resolved to published coordinates and recorded in the seal. `publish` writes
into an existing local `--home` and opens no S3 client from this driver.

Import search tries the importing file's directory, the entry directory, and
a sibling `pass/` directory. It then tries that file's Lemma root
(`lemmas/<name>/`) and `lemmas/` plus the dotted path (`import witness.mark`
opens `lemmas/witness/mark.sx`). The driver resolves a manifest's
exact external dependencies from `--home` or `SIMPLEX_HOME` and verifies the
archive digest before unpacking under `<home>/cache`. When the program's native constant pool exceeds `limits.bytes`,
`build` exits 7 and prints `emit.pool` with the required and available byte counts.
Source-located build rejections exit 7 with a `path:line:col: rule` diagnostic on stderr (including
fallback `model.type` for uncategorized type/borrow failures and `module.capacity`
for arena or output-buffer overflow). `seal` and `publish` keep the worktree
read-only and refuse unformatted files with `surface.format` (exit 7).
An unresolved import exits 9. Usage exits 2. Unknown subcommands including
`check` and `format` return that usage exit.
`List.filled` of a byte buffer needs a `u8` fill value. A bare integer `0`
is not a `[u8]` slice.

## Core objects

- **Token**: One lexically classified `.sx` source span produced without
  backtracking or comment channels.
- **Code**: A deterministic law identifier naming the exact syntactic or
  semantic rule that refuses an invalid `.sx` specimen.
- **Suite**: The native corpus in `tools/corpus`, listed by `tools/corpus/list`
  and executed by `simplex prove` or `./simplex guard`.
- **Coordinate**: One mandatory 4-tuple Lemma identity `(scope, name, x.y.z, channel)`
  with 1- or 2-level `name` (`package` or `package.subpackage`) addressing
  immutable `<scope>/<name>/<x.y.z>/<channel>/{source.tar, seal.toml}` objects,
  `<16hex>` HIR namespaces, and `<16hex>.{so,dll,dylib}` dynamic libraries.
- **Module**: One target-neutral `simplex-ir` Block-Arg SSA compilation unit
  lowered to pure synchronous routines after `prepare`.
- **Artifact**: One unified `simplex-object` code, data, symbol, import and
  `Fixup` relocation bundle targeting `Elf`, `Portable`, or `Mach`.

## Invariants

Named declarations begin with their kind. Use `const` for a binding assigned
once and `let` for one that can be reassigned. Local initializers may use
runtime values. The seed resolves integral module constants across static
imports. A function that needs mutable or runtime-initialized module storage,
or reads a data binding across a dylib, reports `module.storage`.

- **Truth over intention**: Keep implemented truth in `AGENTS.md` and target
  architecture in [DESIGN.md](DESIGN.md) and native Issues.
- **Pure `.sx` specimens**: native acceptance lives in `tools/corpus` and
  runs through `simplex prove` or `./simplex guard`. Expectation lines live in
  `tools/corpus/list`, not in the specimen sources. `tools/corpus/fault`
  must fail.
- **Lockfile-free Create-Only S3 & mechanical `x.y.z` law**: `simplex.toml`
  (`simplex.lemma/v1`, `[lemma]`, zero `entry` field) admits only complete
  4-tuple coordinates, `{ workspace = "*" }`, or `{ workspace = "pkg.sub" }`
  (mechanically rewritten and S3-verified on `publish`), forbids `simplex.lock`,
  gates `x` (`--epoch`), `y` (breaking `pub` API/ABI) and `z` (compatible)
  transitions via `simplex.seal/v1`, writes S3 objects strictly with
  `If-None-Match: "*"`, and fetches dependencies with SHA-256 verification and
  zero fallback.
- **Compiler topology (`#139`)**: `build` counts newline bytes in every loaded
  `.sx` source, including imported modules. More than 300 reports `module.file`
  at line 301, column 1 (`file <= 300`). Source directories in `lemmas`, `apps` and `tools`
  admit up to 10 direct non-hidden entries (`fanout <= 10`). A workspace build walks those trees
  and a targeted load checks its source directory and ancestors in the tree.
  The `tools/corpus` subtree is exempt from directory checks. A directory under `apps/` or `lemmas/` stays checked when its path also contains `tools/corpus/`. Excess entries
  report `module.fanout` at line 1, column 1 of the directory. Both rules exit 7.
- **Control & pure `bucket` law (`#141`, `#152`)**: `early` is the only
  guard-style exit. `switch` dispatches over named `enum` values only. `inline`
  is retired (`surface.inline`, `86`). `bucket` is strictly a top-level pure
  `enum` classifier declaration (`[pub] [dylib] bucket name(params) -> Enum [on <subject>] { ... }`)
  requiring an explicit named `-> Enum` return type and final `_ => expr` arm,
  and forbidding anonymous expression `bucket`, `loop bucket`, `&var` mutable
  parameters/borrows, `{ ... }` block arms, and method/async `bucket` forms
  (`surface.bucket`, `87`). `switch <bool>`, `loop switch`, `bucket ... on` of
  `bool` or `enum`, and a `loop` with no reachable back-edge are refused
  (`model.switch`, `control.switch`, `model.bucket`, `control.loop`).
- **Fixed-size arrays & struct width (`#140`)**: `[T; N]` is a first-class
  fixed-size inline value array (stack-resident, `Copy` iff `T : Copy`,
  borrowing as `&[T]`/`&var [T]` and indexing without heap allocation). Array
  literals `[e1, e2, ...]` and `[v; N]` unconditionally produce `[T; N]`
  (never `List<T>`), and `[v; N]` with `N > 1` requires `T : Copy`
  (`borrow.copy`). Every `struct` declaration admits at most 6 fields
  (`field <= 6`); excess fields are refused with `model.field` (exit 7).
- **Regexp and byte spans (`#142`)**: Backtick literals compile to `.rodata`
  linear-time Thompson NFA `Regexp` values (state budget 96, repeat cap 64;
  malformed syntax, backreferences or over-budget patterns report
  `lexical.regexp`). `subject ~ pattern`, `bucket` regex arms, `.prefix`,
  `.prefixat`, `.find`, `.strip`, `.capture<K>`, `.spans<K>`, `Text.write`,
  and `&[u8] == Text` replace byte-by-byte string loops. Single-quoted
  character literals are refused with `lexical.character`; `Text` indexing,
  slicing, `.len()`, and equality/inequality with `""` are refused with
  `model.text` (exit 7).
- **Half-open slices and cross-module `&var` reborrowing (`#145`)**: Slice
  ranges support half-open `[..end]` (default `0`) and `[start..]` (default
  `base.len()`, evaluating `base` once), while `for i in 0..n` remains explicit
  dual-bound. Explicit `0` lower bounds (`x[0..end]`), same-base `.len()` upper
  bounds (`x[start..x.len()]`), and full slices (`x[..]`, `x[0..x.len()]`) are
  refused with `surface.slice` (`84`, exit 7). `&buf` and `&var buf` on
  `List<T>` and `[T; N]` borrow zero-cost as `&[T]` / `&var [T]`, and passing
  `&var [T]` / `&var T` by name reborrows cleanly across local, static-import,
  and `dylib` module boundaries with overlap, provenance, and escape checks
  preserved.
- **Struct shorthand, `..base` update & borrowed deref (`#146`)**: Struct
  literals accept same-name shorthand `Type { field }` and trailing functional
  update `Type { changed: expr, ..base }` (evaluating `base` once with exact
  nominal type match). Writing `field: field`, empty `Type { ..base }`, or two
  or more manual `f: base.f` copies from the same same-type base reports
  `surface.record` (`85`, exit 7). `*ref` copies a complete `T` through `&T` or
  `&var T` when `T : Copy` (refusing non-`Copy` with `borrow.copy`), and
  `*slot = value` writes a complete `T` through `&var T` under existing
  mutability, borrow-conflict and move checks.
- **Module-level const cap (`#149`)**: Each `.sx` file admits at most 6
  module-level `const` declarations. A seventh reports `module.constant`
  (`102`, exit 7) at that `const` keyword. `const` inside a function does not
  count. Homogeneous tables are one `[T; N]`, discrete codes are backed enums,
  and arena slots are struct fields. No file split, literal substitution,
  constant-false branch, throwaway function, or exemption waives the cap.
- **Direct module `const`, built-in `Option`/`Result` and `?` (`#147`)**:
  Module-level `const` directly accepts compile-time literals and pure constant
  expressions without `comptime { ... }` wrappers; redundant `comptime { <lit> }`
  shells on module-level `const` are refused with `surface.constant` (`88`,
  exit 7) while genuine multi-statement or computed `comptime { ... }` blocks
  remain legal. `Option<T>` (`Option.none`, `Option.some(T)`) and
  `Result<T, E>` (`Result.ok(T)`, `Result.err(E)`) are zero-import first-class
  built-ins (`Copy` iff payloads are `Copy`), wired through postfix `?` across
  `Option<T> -> Option<U>` and `Result<T, E> -> Result<U, E>` (same `E`),
  interoperating with `early`, `#148` scope-exit auto-drop, and `async`
  (`.await?`) and refusing mismatched return or error types (`model.type`,
  exit 7).
- **Layer-0 I/O currency (`#170`)**: Built-in byte slices and arrays carry
  bytes through the zero-import `Pull`, `Push`, and `Place` interfaces.
  Their synchronous methods use `Result<usize, Fault>`. The payload-less
  `Fault` enum covers `end`, `full`, `denied`, `busy`, `expired`, `alien`,
  `fault`, and `unknown`. Layer-2 Lemmas compose through the same contracts
  for both synchronous and asynchronous host adapters.
- **Lexical `view`, `param <= 4` and signature cohesion (`#143`, `#171`)**:
  `[pub] view Name[<T>] { ... }` (`field <= 6`, `model.field`) bundles lexical
  borrows (`&T`, `&var T`, `&[T]`, `&var [T]`), scalars and nested `view`s
  without `'a` lifetime annotations, supports `{ field }` shorthand and `..base`
  updates (`surface.record`), `View : Interface` and read-only `View : Copy {}`
  (`borrow.copy` when containing `&var`), forbids storing a `view` in `struct`,
  `enum`, `[V; N]`, `List<V>`, or `&[V]` (`borrow.storage`) or across
  `pub dylib`, and enforces NLL provenance and local-escape bans
  (`borrow.escape`) while permitting parameter-derived `view` returns. Every
  function/routine admits at most 4 parameters (`module.arity`, `89`, exit 7),
  and any single `.sx` file admits at most 2 function/`bucket` signatures
  containing the same unordered bare basic-parameter pair `{T1, T2}` piercing
  `type` aliases (`module.signature`, `90`, exit 7;
  `Type : Interface` methods and `@derive` exempt).
- **Contiguous pools and compact handles (`#150`)**: `Pool<T>` (`T: Copy`,
  append-only, $O(1)$ auto-drop on scope exit / overwrite / `early` / `break` /
  `continue` / `?` / `Fiber` cancel), `Id<T>` (4-byte `u32`), `Span<T>` (8-byte
  `(start, len)`), and 4-byte niche `Option<Id<T>>` (`0xffff_ffff == none`)
  enable pointer-free recursive types, DAGs and cycles across native binaries
  and `pub dylib` boundaries. `pool <- expr` lowers nested `Id<T>`/`Span<T>`
  sub-values in bottom-up post-order, `switch pool[id]` copies out before arm
  mutation, and top-level `bucket name(...) -> Enum on pool[id]` matches nested
  `Id<T>` chains with tag-first reads. Non-`Copy` pool elements, direct by-value
  self-recursion and cross-pool implicit insertion report `model.pool` (`91`);
  growing, writing or moving `pool` while a `pool[span]` slice borrow is live
  reports `borrow.pool` (`92`, exit 7).
- **Purified lexicon, compounds and roles (`#154`, `#189`)**: The compiler embeds a
  front-coded purified single-word English lexicon (`lemmas/compiler/front/words`).
  Declared identifiers and `.sx` stems must be atomic lexicon entries or
  declared in the owning Bailiwick's `simplex.toml` `terms = [...]` (at most 20
  lowercase domain words, no compounds, and no refusal-masked names). A normalized
  word that is neither a lexicon stem nor a declared term, and that splits into
  two or more known stems (each segment at least 2 characters, at least one at
  least 3, including programming stems such as `dir`, `len`, `buf` and `idx`),
  reports `lexical.compound` (`95`, exit 7). An unsplittable unknown word reports
  `lexical.vocabulary` (`93`, exit 7). Orthogonal AST-shape masks refuse poison
  words, tuple disguises, scratch abbreviations, pure state adjectives, imperative
  mutation verbs, prepositions and quantitative nouns typed as `bool` with
  `lexical.role` (`96`, exit 7). `op` is refused on a published contract, and `data` is refused on a raw integer array. Paths under `apps/` or `lemmas/` are never spared, even when a later segment is `tools/corpus/`. Real `tools/corpus` specimens outside `vocabulary/` and `cookbook/` keep their syntax diagnostics. A term that exceeds the quota, carries a refusal
  mask, is a compound, repeats a lexicon stem, or is declared and never referenced reports
  `module.vocabulary` (`94`, exit 7). Root `simplex.workspace/v1` `terms` are the
  only pool. Members inherit that list and cannot declare a word outside it. A root
  term counts as used when any member references it, so one unused root term fails
  `build` once. `seal` and `publish` keep a declared term only when that package
  references it. An unused declared term fails both with `module.vocabulary` before `source.tar` is written. A Bailiwick whose distinct vocabulary `V` exceeds
  `V <= 96 + 2 * N / 5` (`5 * V <= 480 + 2 * N`) also reports `module.vocabulary`
  (`94`, exit 7).
- **Domain modeling, slice combinators & SSA clone gate (`#153`)**: Backed scalar
  `enum Name : Scalar { variant = expr }` enforces unique in-range discriminants
  (`model.backing`, `98`, exit 7) with `.raw()` and `Name.from(scalar) -> Option<Name>`;
  `low..high` forms `Range<T>` with `.order(v) -> Order` (`below`, `within`,
  `above`), `for x in range`, and `[..high]`/`[low..]`. `[pub] refine Name : Base where <pred>`
  checks compile-time constants (`model.refine`, `99`, exit 7) and exposes
  `Name.parse(raw) -> Option<Name>` and `.raw()`; `[pub] map Target : Protocol { field => spec }`
  enforces exhaustive non-invasive field projection (`model.mapping`, `100`, exit 7)
  with `mapped<T, P>()` and `mapping<T, P>().len()`. Slices provide zero-heap
  `.find`, `.any`, `.all`, `.fold`, `dest.copy(src)`, and `==`/`!=`. `interface` admits `comptime { assert(...) }`
  contracts checked at `Target : Name` headers. Block routines and
  `struct`/`enum`/`view` declarations admit `{ ... }` skeleton stubs (`build`
  formats valid files idempotently, verifies the Bailiwick, skips binary output,
  and exits 4; `seal` and `publish` refuse stubs with exit 7). Within each single
  Bailiwick resolved via nearest `simplex.toml` precedence (skipping only sealed
  external `<home>/cache` and `<home>/store` dependencies, never cross-Lemma),
  procedural routines with identical canonical SSA dataflow graphs report `module.clone` (`101`, exit 7) with zero
  whitelist exemptions.
- **Native targets**: The `.sx` driver emits a static Linux x86_64 ELF, Windows
  x86_64 PE32+ or Apple Silicon Mach-O and defaults to the running host.
- **Zero-stack `Fiber<T>` and `dylib`**: Asynchronous work lowers to address-stable
  zero-stack `Fiber<T>` handles. First-class `dylib` compilation emits
  `<16hex>.{so,dll,dylib}` without a `lib` prefix and refuses hash or output collisions.
- **List auto-drop & FFI boundary (`#148`, `#166`)**: `List<T>` and owning
  `struct`/`enum`/`[T; N]`/nested `List<List<U>>` values are deterministically
  auto-dropped across all exit edges (block fallthrough, return, `early`,
  `break`/`continue`, loop back-edge, `?`, reassignment, discarded temporaries)
  with runtime drop-flags for conditional moves and zero freeing of borrowed
  slices (`&[T]`/`&var [T]`) or moved-out values. Source-level `extern "c"` is
  refused with `module.extern` (`39`, exit 7). Host capabilities are imported
  as orthogonal namespaces (`fs`, `net`, `process`, `clock`, `entropy`, `env`).
- **Parameterless process entry**: `main` stays `() -> i64`; executables that use
  compiler-recognized `Host.*` operations (exposed via `import host`: `count`,
  `span`, `argument`, `open`, `read`, `write`, `close`, `finish`) or
  Capability-by-Import primitives such as `entropy.random` embed a local host
  runtime (direct syscalls on Linux with zero `libc.so.6` `DT_NEEDED`; Windows
  PE32+ IAT grouped on demand: `KERNEL32.dll`, `bcrypt.dll` only for entropy,
  `ws2_32.dll` only for net; Darwin binds libSystem symbols on demand) for
  the real command line, file bytes, and referenced host primitives, and every
  other program keeps the existing startup.
- **Orthogonal systems-language scope**: Simplex benchmarks directly against
  C++, Rust and Zig as a systems-grade general-purpose programming language; it
  does not solve markup, layout, styling or other specialized domain-specific
  language (DSL) problems and refuses kitchen-sink scope expansion.
- **Zero silent weakening**: All `.sx` source obeys domain `singleword`,
  comment-ban, `file <= 300`, `fanout <= 10` and the remaining structural
  limits without exemptions.

## Non-goals

- Solving or absorbing markup, layout, styling or other specialized/future
  domain-specific languages (DSLs).
- No LLVM, Cranelift or external system linker/SDK backend dependency.
- No tracing garbage collector.
- No class or struct inheritance hierarchy.
- No built-in white-box unit-test syntax (`test`, `@test`) or conditional
  compilation split (`@cfg`) in `.sx` source.
- No source comments, `if` statements (`only-switch`), implicit type coercions
  or multi-word local identifiers in `.sx` source.
- No `simplex.lock` lockfile, fuzzy version ranges, prebuilt remote `dylib`
  artifacts or implicit cross-version/cross-channel fallback.
- No replacement for domain delivery, norm, black-box trial or distribution
  authorities (`Concord`, `Plumb`, `Ectropy`, `Seatrial`, `Wharf`).

## Native records

- Active native-compiler planning lives in [Project #13 (`Simplex · Native`)](https://github.com/orgs/PerishLab/projects/13);
  closed cold-start history is archived in [Project #12 (`Simplex · Cold-start`)](https://github.com/orgs/PerishLab/projects/12).
- Decisions, specimen reviews, boundary changes, progress and acceptance live
  only in `PerishLab/simplex` GitHub Issues and pull requests.
- The repository carries no workflow, no skill source and no release notes.

## Verification

Daily Linux verification is `./simplex build`,
`./simplex prove` or `./simplex guard`, plus `seal` and local
`publish` on `tools/workspace/lemmas/parcel`. `./simplex guard tools/corpus/fault` must fail.
`plumb doctor .` and `ectropy .` check the native workspace seats. The daily
path is the native `.sx` driver.

## Exit condition

- **Retirement**: Retire if host languages combined with `Ectropy` and `Plumb`
  satisfy PerishLab's structural clarity, capability isolation and build/link
  latency needs at lower long-term cost than maintaining a dedicated compiler.
- **Split**: If Simplex's non-LLVM backend or `dylib` ABI substrate becomes
  independently consumed outside `.sx` compilation, extract that substrate into
  its own bailiwick.

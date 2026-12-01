# Simplex

Read the canonical [PerishLab delivery governance](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)
at work start and again before delivery or Issue closure. That document owns
organization-wide Issue, pull-request, acceptance, version and release policy;
this file keeps repository-specific charter and constraints without copying it.

## Standing

`simplex` is a **candidate bailiwick** with completed 9-domain cold-start
specification, `Cycle 2` (`Substrate`) target-neutral zero-stack `Fiber<T>` +
tri-OS native backends, `Cycle 3` (`Package`) Create-Only S3 & 3-tier seal,
and `Cycle 4` (`Lemma`, `Project #13 · Simplex · Native`): the 7-crate compiler
and Lemma system (`Coordinate` two-level `scope/package[.subpackage]` identity,
lockfile-free `simplex.lemma/v1` `[lemma]` & `simplex.workspace/v1` `lemmas/*`
manifests, `{ workspace = "pkg.sub" }`, directory-wide `surface::extract`,
mechanical `simplex.seal/v1` 3-tier `x.y.z` API/ABI gate, Create-Only S3 SigV4
distribution, cross-Lemma `import alias.mod` & `<16hex>.{so,dll,dylib}` zero-`lib`-prefix
compilation with hash/output collision guards, and
`simplex {check, format, build, seal, publish}`) are live and hardware-verified
across Linux, Windows 11, and Apple Silicon (`M4`); a released Depot `SKILL.md`
promise remains `unknown` until formal release.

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

Simplex owns the `.sx` general-purpose language specification, golden `pass / reject` specimen suites (`cases/*`), grammar, type and borrow checker, `comptime`/`meta` evaluator, 4-tuple library manifest/seal/audit and Create-Only S3 SigV4 store (`simplex-package`), standalone and cross-package `HIR -> LIR` and zero-stack `Fiber<T>` lowering (`simplex-hir`, `simplex-ir`), non-LLVM `x86_64`/`aarch64` native code generator (`simplex-target`), and zero-linker `ELF64`/`PE32+`/`Mach-O 64` binary emitter (`simplex-object`).

## Workspace topology

The lexical frontend for the seed CLI commands `build` and `check` lives in `compiler/scan.sx`.
From a clean checkout, `cargo build --locked -p simplex-cli` uses the Rust seed
frontend to compile that source into a relocatable object and links it into the
CLI. To install it from the repository, run `cargo install --locked --path crates/cli`.
The single executable is `simplex` (`simplex.exe` on Windows).
The scanner follows the platform of that executable. The user's `build --target`
selects the generated program's platform independently.

Every ordinary build uses the linked scanner for standalone and Lemma sources,
recursive imports and the formatted text used for parse verification. The seed CLI uses the same scanner when checking the specimen suites,
including their recursive imports and formatted text. The native call borrows the UTF-8 bytes for one call and receives
the lexeme kind and exclusive byte end. The host retains the source, advances
from the returned boundary, and reports the first lexical error at the starting
line and byte column. The Linux corpus trial also builds the scanner through
the ordinary CLI and compares its output with the seed.

The scalar compiler in `compiler/compile.sx` accepts source bytes and writes a
Linux x86_64 ELF into caller-provided storage. It uses the native scanner and
parser, supports up to 16 functions and 128 intermediate words, and returns
the output length on success or zero on rejection. Run
`cargo test --locked -p simplex-cli --test blackbox spine::native` on Linux
x86_64 to build this compiler and execute programs using the scanner's real
`ascii.escape` implementation.

`compile.image(data, files, words, bytes)` takes four slices. The file table
indexes paths and source ranges in `data`, with the entry file at `files[0]`.
On success it writes the IR to `words` and Linux x86_64 position-independent
code to `bytes`. The return value is the image length in bytes, and execution
starts at byte zero. A rejected input or a short output buffer returns zero
and preserves both output buffers.

On Linux x86_64, `frontend::parser` builds a callable parser from the repository's
`parse.sx`, `cursor.sx`, `scan.sx` and `ascii.sx` with this entry point. The
generated parser accepts source bytes and a writable `u64` slice. It returns the
number of IR words written, or zero on rejection or short capacity. The blackbox
test feeds those words to the scalar emitter and executes the resulting ELF.
The `frontend::pipeline::runtime` blackbox also compiles `emit.sx` and its
dependencies into a callable emitter. A fresh process loads both generated
images, parses runtime source and executes the emitted ELF. A separate seed
run supplies the reference IR and ELF bytes.

On Linux x86_64, `frontend::generations::generations` uses the seed to build
a four-slice entry point for `front.bundle.image`. That compiler reads its own
entry point and transitive Simplex sources to generate the first native image.
In fresh processes the first image builds the second, and the second builds the
third from the same sources. The test compares all three images byte for byte.
Each generation also builds and runs the scanner, parser and ELF emitter.

On Linux x86_64, the seed CLI builds the standalone compiler with
`simplex build compiler/process.sx -o ./sxc`. Run
`./sxc build compiler/process.sx -o ./next` from the repository root to
rebuild it from disk. The compiler resolves transitive imports and publishes
a complete executable after a successful write and close. Lexical, surface,
parser and control errors exit with status 7 and report the file path, rule,
and one-based line and byte column on stderr. An existing output file is preserved. The
`frontend::process::generations` blackbox runs two successive rebuilds,
compares their ELF bytes, and uses the second compiler to build a program
whose result changes when an imported source changes.

That same Linux executable also accepts `check`, `format`, `seal`, and `publish`.
`check FILE` and `format FILE` reuse the build loader. Each loaded file is
screened with `input.diagnose` before lowering, and the first lexical, surface,
parser, or control error is reported through `rules.spell`. A successful
`check` prints `checked PATH` and writes no artifact. `format` prints the
loaded entry in the seed formatter's layout when `input.diagnose` is clean:
four-space indentation, spaced operators other than `..`, sorted leading
`import` and `dylib` groups, the original bytes of string and byte literals,
and one trailing newline on a nonempty result. Formatting that text again
yields the same bytes. Comments and ternary forms exit 7 with empty stdout
and a spelled diagnostic. An `@` attribute exits 7 with empty stdout. An
entry the loader cannot resolve exits 9. A type or borrow failure that
records no shown diagnostic is still formatted and exits 0; `check` of that
same file exits 7 with empty stderr. `build`, `seal`, and `publish` are
unchanged. `seal DIR
--source REL [--output FILE]` and `publish DIR --home DIR --source REL` pack
one dependency-free private module into a `simplex.seal/v1` document and a
ustar `source.tar` whose digest matches the seed packer. `api` and `abi` are
the empty-surface digests, so a module that spells `pub` is refused.
`publish` writes `source.tar` then `seal.toml` into an existing `--home`
directory, refuses an existing object with `object already exists`, uses mode
`0755`, and opens no S3 client. Directory creation, corpus walks, workspace
rewrites, dependency locks, version audit, and targets other than
`linux-x86_64` stay on the seed CLI. `compiler/digest.sx` keeps
`pub dylib fn digest(&[u8], &var [u8]) -> bool` and computes SHA-256 with `u64`
values masked to 32 bits; this frontend has no `u32` and does not lower `^`.
A shared borrow of a by-value struct parameter is not used on this path
([#134](https://github.com/PerishLab/simplex/issues/134)).
`frontend::daily::workflow` runs the five
commands on the seed-built tool and again on the rebuilt successor.

The seed constructs a contiguous scalar list with `List.filled(count, value)`.
The count has type `usize`. A zero count, an unrepresentable allocation size,
or an allocation failure produces an empty list. The image compiler and its
module survey each release their private list after its final use.

The Rust workspace forms a strict zero-cycle DAG across seven crates (`ir`, `object`, and `target` have zero dependency on `.sx` syntax):

- `crates/lib` (`simplex`): Zero-backtracking lexer, parser, canonical
  formatter (including prologue-only sorted `import`/`dylib` directives), local
  semantic/borrow/`comptime`/`dylib`/`meta` checker (including multi-interface
  method ambiguity refusal and 4A stack SAM closures) and 9-domain golden
  verifier (`42 pass, 157 reject`).
- `crates/package` (`simplex-package`, depends on `simplex`): Two-level
  `Coordinate` / `Version` (`model`), `simplex.lemma/v1` &
  `simplex.workspace/v1` (`manifest`), deterministic UStar `source.tar`
  (`archive`), directory-wide canonical `pub` API/ABI `Contract` (`surface`),
  `simplex.seal/v1` (`seal`), 3-tier `x.y.z` auditor (`audit`), pure-Rust
  `AWS SigV4` (`signing`), and Create-Only `If-None-Match: "*"` S3 + SHA-256
  local cache (`store`).
- `crates/ir` (`simplex-ir`, zero dependencies): Target-neutral Block-Arg SSA
  `Module`, $O(N)$ `verify`, `simplify`, and zero-stack `Fiber<T>` continuation
  frame lowerer (`prepare`).
- `crates/hir` (`simplex-hir`, depends on `simplex`, `simplex-ir`,
  `simplex-package`): Standalone and cross-Lemma (`Linked`, `Graph`, `Plan`,
  `build`) monomorphized Typed HIR lowerer, `<16hex>` namespace/symbol
  isolation, `<16hex>` `Fault::Collision` guard, `<16hex>` dynamic library
  planner, and target-neutral `LIR` bridge (`translate`, `bridge`).
- `crates/object` (`simplex-object`, zero dependencies): Pure-Rust unified
  `ELF64` / `PE32+` / SHA-256 signed `Mach-O 64` `Artifact` emitter (`emit`).
- `crates/target` (`simplex-target`, depends on `simplex-ir`, `simplex-object`):
  Loop-aware linear-scan register allocator (`machine`, `allocate`), `x86_64`/SSE2
  (`intel`, `linux` SysV AMD64, `windows` Microsoft x64) and `aarch64` (`arm`,
  `apple` AAPCS64) native machine-code backends.
- `crates/cli` (`simplex-cli`): `simplex {check, format, build, seal, publish}`
  supporting standalone and Lemma/workspace builds, output path collision guard,
  zero-prefix `<stem>.{so,dll,dylib}` emission, S3 Create-Only publishing,
  `unlink`-before-write atomic output replacement, and end-to-end S3 + tri-OS
  `SIMPLEX_REMOTE` real-hardware black-box trials (`crates/cli/tests/`).

## Core objects

- **Token**: One lexically classified `.sx` source span produced without
  backtracking or comment channels.
- **Code**: A deterministic law identifier naming the exact syntactic or
  semantic rule that refuses an invalid `.sx` specimen.
- **Suite**: One orthogonal domain directory (`cases/<domain>`) pairing pure
  `pass/*.sx` and `reject/*.sx` specimens with a `suite.toml` refusal manifest.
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
- **Pure `.sx` specimens**: `.sx` files in `cases/*` never carry inline
  expectation comments; every `reject/*.sx` file on disk must be explicitly
  listed with its exact `Code` in that domain's `suite.toml`, and unlisted or
  missing files fail closed.
- **Lockfile-free Create-Only S3 & mechanical `x.y.z` law**: `simplex.toml`
  (`simplex.lemma/v1`, `[lemma]`, zero `entry` field) admits only complete
  4-tuple coordinates, `{ workspace = "*" }`, or `{ workspace = "pkg.sub" }`
  (mechanically rewritten and S3-verified on `publish`), forbids `simplex.lock`,
  gates `x` (`--epoch`), `y` (breaking `pub` API/ABI) and `z` (compatible)
  transitions via `simplex.seal/v1`, writes S3 objects strictly with
  `If-None-Match: "*"`, and fetches dependencies with SHA-256 verification and
  zero fallback.
- **Frozen tri-OS binary & zero-stack `Fiber<T>` contract**: `simplex build` emits zero-SDK `linux-x86_64` (`ELF64` `<stem>.so`), `windows-x86_64` (`PE32+` `<stem>.exe`/`<stem>.dll`), and `darwin-aarch64` (`16 KiB`-aligned signed `Mach-O 64` `<stem>.dylib` with `LC_UUID` and `LC_DYLD_CHAINED_FIXUPS`), passing byte-identical `N1–N4`, cross-Lemma S3, and `dylib` hot-swap black-box trials across Linux, Windows 11, and Apple Silicon.
- **Parameterless process entry**: `main` stays `() -> i64`; executables that reference `sx$rt$count`, `sx$rt$span`, `sx$rt$load`, `sx$rt$file`, `sx$rt$open`, `sx$rt$read`, `sx$rt$write`, or `sx$rt$close` link a local host runtime for the real command line and file bytes, and every other program keeps the existing startup.
- **Orthogonal systems-language scope**: Simplex benchmarks directly against
  C++, Rust and Zig as a systems-grade general-purpose programming language; it
  does not solve markup, layout, styling or other specialized domain-specific
  language (DSL) problems and refuses kitchen-sink scope expansion.
- **Zero silent weakening**: All Rust source obeys domain `singleword`,
  comment-ban and structural limits without exemptions.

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

Every repository change must pass `plumb doctor .`, `ectropy .`,
`cargo fmt --all --check`,
`cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo test --locked --workspace`, `cargo run --locked -p simplex-cli -- check`
and `plumb guard`.

## Exit condition

- **Retirement**: Retire if host languages combined with `Ectropy` and `Plumb`
  satisfy PerishLab's structural clarity, capability isolation and build/link
  latency needs at lower long-term cost than maintaining a dedicated compiler.
- **Split**: If Simplex's non-LLVM backend or `dylib` ABI substrate becomes
  independently consumed outside `.sx` compilation, extract that substrate into
  its own bailiwick.

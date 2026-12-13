# Simplex native workspace

Install the standing `simplex` release from Wharf (`curl -fsSL https://releases.simplex.perish.uk/manage.sh | sh` on Linux/macOS, or `https://releases.simplex.perish.uk/manage.ps1` on Windows), or bootstrap `./simplex` from an installed `simplex` binary. Build the workspace and run the frontend checks.

```sh
simplex build
./simplex build --verify
```

Wharf bootstraps each new release across `x86_64-unknown-linux-gnu`,
`aarch64-apple-darwin` and `x86_64-pc-windows-msvc` from the standing stable
`simplex` channel on `https://releases.simplex.perish.uk`; the user-facing
`SKILL.md` brief is hosted on Depot (`https://depot.simplex.perish.uk`).

Build and verification receipts live in `SIMPLEX_HOME/cache`. The compiler
checks the running compiler, source and manifest inputs, resolved dependencies,
and cached artifact integrity before reuse. Use `--home` or `SIMPLEX_HOME` to
select the cache location.

Set `SIMPLEX_TIMINGS=1` to trace a single `build`, including `--verify`.
Leave it unset for normal output. To compare the first and second build of
this workspace, use an isolated cache for both invocations.

```sh
cache=$(mktemp -d) || exit 1
SIMPLEX_HOME="$cache" SIMPLEX_TIMINGS=1 simplex build simplex -o ./sxc 2>cold.log
SIMPLEX_HOME="$cache" SIMPLEX_TIMINGS=1 simplex build simplex -o ./sxc 2>warm.log
```

Keep diagnostics separate by selecting only stderr lines starting with
`simplex.time/v1 ` or `simplex.work/v1 `. Each time record contains five
space-separated fields `simplex.time/v1 phase start_ns end_ns result`.
Times use the process's monotonic clock. A record is written when its
interval ends. Count records to count calls. Subtract the union of child
intervals from their parent for exclusive time. The final `total` covers
build dispatch through completion. Measure process startup, shutdown and
any surrounding Guard separately. Treat missing totals, truncated lines,
negative or reversed timestamps and inconsistent nesting as incomplete
evidence. Tracing is best effort.

Aggregate work records use four fields
`simplex.work/v1 phase elapsed_ns count` and are written immediately before
the enclosing time interval ends. Elapsed time sums the sequential calls
within that interval. Do not add it to the parent again. Count includes
the call that aborted a walk. A zero count indicates no calls.
A negative elapsed value means the clock failed. The driver checks the
setting before the loop. With tracing off, the loop reads no clocks and
emits no records.

Each instrumented walk reports three rows in order. `inspect.view`
counts calls to the file review routine, including early exits for
already checked files. `inspect.scan` includes import traversal, path
resolution and reading discovered files. `inspect.externs` covers the
trailing extern audit. Treat an incomplete group as missing evidence.

| Phase | Result and coverage |
|---|---|
| `workspace.build`, `workspace.verify`, `entry.build`, `entry.verify` | Requested scope and mode after option parsing. Directory arguments can take the shared verification path. |
| `format`, `topology`, `shared`, `inspect`, `audit`, `vertex`, `fallback` | Workspace driver stages. A `fallback` interval confirms per-entry processing. `shared` or `fallback` can return `-2` to continue with per-App emission. Only `total` reports the final exit code. |
| `load.raw`, `load.audit` | Initial load before reuse and regular load respectively. Each can contain `resolve`, `primary` and `graph.files`. The latter and `seed.files` report file counts, including partial progress on failure. `graph.files` and `inspect` can emit `inspect.view`, `inspect.scan` and `inspect.externs` work records for per-file review, import scanning, and the trailing extern audit. |
| `probe`, `produce`, `lemmas`, `compile` | A negative probe result continues to regular loading. Lemma preparation reports planned units. Compile reports the internal size or check result. The interval includes any concurrent work. |
| `slot.ready`, `key.compiler`, `key.source`, `key.manifests` | Slot preparation and compiler and source digests use one for success. Manifest processing reports the number of candidate manifest folders, including App and Lemma roots. |
| `slot.hit`, `build.hit`, `verify.hit`, `check.hit` | One means reuse succeeded at this lookup. Zero means no reuse, including an unavailable slot. A build receipt can include output restoration. An absent event makes no claim about a hit. |

A default workspace build still reads each source in traversal order. Once
the regular formatting pass has read 16 KiB, it can skip rendering bytes
that the same compiler previously accepted unchanged. Each compiler keeps a
bounded table of SHA-256 digests under `cache/format`. Missing or damaged
tables fall back to rendering. Explicit entries, verification, standalone
formatting and the large-file path retain their existing checks.

`simplex --help` prints command usage. `simplex --version` prints the
Wharf-bound release marker, or `simplex 0.0.0` for a local unbound build.
Builds of standard workspace app entries embed a 4096-byte `RELEASE.IDENT.V2`
region in ELF `.relid`, Mach-O `__DATA,__relid`, or PE `.relid`. The emitted
target determines the origin triple. The compiler leaves the commit and
binding payload empty for Wharf to bind offline. Windows builds also carry
`IMAGE_DEBUG_TYPE_REPRO`.

The workspace has fifteen acyclic compiler Lemmas and the Simplex app.
A schema-only manifest discovers Lemmas under `lemmas/` and app entries
at `apps/*/main.sx`. The root manifest accepts `schema`, `lemmas`,
`apps` and `terms`. Any explicit member list must match its directory
seats. Visible root directories are limited to `lemmas/` and `apps/`.
Root files and hidden directories may coexist with them.

Run `simplex format [--check] [PATH]` to format the current workspace, a
directory, or a single `.sx` file. `format` writes changed files only.
`format --check` leaves files untouched and reports `surface.format`
with exit code seven if a source needs formatting. Unknown subcommands
return usage exit code two.

Local builds and `run` apply or check canonical formatting before
compiling. A root build checks the shared graph of Lemmas and Apps and writes
application binaries to the workspace root. A pure Lemma workspace can build
successfully. `build --verify`, a directory build without `-o`, `outline`,
`seal` and `publish` check formatting without writing sources. Builds
containing skeleton stubs complete verification and exit with code four
before emission. `seal` and `publish` refuse stubs with exit code seven.
`--target` accepts `linux-x86_64`, `windows-x86_64` and `darwin-aarch64`.
Build an app's reachable graph for a chosen target with
`simplex build <app> --target <target> -o <output>`.

Use `pick` for eager selection between two `Copy` values. Use
`bytes.window<N>(offset)` for a checked fixed-width byte borrow and
`.little<T>()` or `.big<T>()` to decode it at the matching integer width.
`Carry` and `u8x16` provide wide arithmetic, carryless multiplication, and
byte-lane operations without imports. The language contracts and operand
forms are in [DESIGN.md](DESIGN.md#3-types-abstraction-memory-and-control).

The package resolver selects one coordinate per `(scope, name)` before
loading source. Requests sharing an epoch, minor, and channel converge on the
highest requested patch. If the resolver prints `dependency coordinate conflict`,
follow both reported introduction chains and align the conflicting upstream
manifests. The seal audits resolved public signatures and physical ABI layouts.
See [Library identity and seals](DESIGN.md#library-identity-mechanical-seal-and-s3-distribution).

The read-only recovery command `simplex cookbook [--json] [CODE]` lists codes
and their exit conditions, including `surface.bucket` and `module.file`.
Run `simplex cookbook model.type` for operand and byte-width recovery, or add
`--json` for the same entry as an object. `simplex cookbook borrow.escape` covers
the lifetime of a projected window.

If a code is unknown, the command exits with status 2 and writes a hint to
stderr. Stdout stays empty even with `--json`. Run `simplex cookbook` to list
diagnostic codes. For library APIs, run `simplex outline <file.sx>` on the
module or read its source.

Rebuild the compiler through three generations on each native host and compare
G2 and G3 byte for byte. The commands below use a POSIX shell. On Windows, use
`sxc.exe`, `simplex.exe` and `simplex2.exe` as the outputs and
`fc.exe /b simplex.exe simplex2.exe` for the comparison.

```sh
simplex build lemmas/cli/process.sx -o ./sxc
./sxc build simplex -o ./simplex
./simplex build simplex -o ./simplex2
cmp ./simplex ./simplex2
```

Run `plumb guard` for delivery. Plumb resolves the current stable specs
baseline from `https://specs.simplex.perish.uk`, stages the suite in
`.simplex/specs`, and invokes `simplex specs .simplex/specs`. The zero-capability
runner executes downloaded unit specifications against public module
interfaces. Seatrial runs black-box scenarios through the public interfaces
of distributed binaries in the intended runtime environment.

Workspace layout failures report `module.layout` with rule code 112.
Member sources are limited to three hundred structural lines. Member
directories admit up to ten visible entries, skipping the seat anchor
at the seat root, and allow up to three subdirectory levels.

Issue #140 adds
first-class fixed-size value arrays `[T; N]` (`[e1, e2, ...]` and `[v; N]`
unconditionally produce `[T; N]`, never `List<T>`) and limits every `struct` declaration to six fields (`model.field`). Issue #142 adds compile-time
`.rodata` linear-time `Regexp` literals, `~` / `bucket` regex arms and
`.prefix`/`.prefixat`/`.find`/`.strip`/`.capture<K>`/`.spans<K>`/`Text.write`
while refusing single-quoted character literals (`lexical.character`) and raw
`Text` byte-indexing, slicing, `.len()` or `""` equality (`model.text`).
Issue #156 introduces constant-time front-end indexing, single-pass lowering and
code generation, shared-graph workspace `build`, and non-silent diagnostics
(`model.coercion`, `model.type`, `module.capacity`) for every `build`
rejection. Issue #158 registers `surface.format` (`81`) for read-only
`seal`/`publish` canonical format refusal. Issue #148 wires deterministic
auto-drop for `List<T>` and owning aggregates across all exit edges, replaces
source-level `sx$rt$*` externs with compiler-recognized `Host.*` operations
and Capability-by-Import namespaces (`fs`, `net`, `process`, `clock`, `entropy`,
`env`), and refuses source-level `extern "c"` (`module.extern`) together with residual `sx$*` (`foreign.reserved`) and per-Lemma duplicate `extern "c"`
symbols (`foreign.duplicate`). Issue #145 adds half-open `[..end]` / `[start..]`
slice ranges, refuses redundant `0` lower / same-base `.len()` upper / full
`[..]` bounds (`surface.slice`, `84`), and enables zero-cost `&buf`/`&var buf`
borrowing and cross-module `&var` reborrowing across local, static-import and
`dylib` calls. Issue #146 adds struct field shorthand, `..base` struct update,
and whole-value `*ref` borrow reads/writes (`surface.record`, `85`). Issue #152
retires `inline` (`surface.inline`, `86`), anonymous `bucket` expressions, and
`loop bucket`, converging `bucket` onto top-level pure `enum` classifier
declarations (`[pub] [dylib] bucket name(params) -> Enum [on <subject>] { ... }`,
`surface.bucket`, `87`). Issue #147 allows direct compile-time literals and
constant expressions on module-level `const` while refusing redundant
`comptime { ... }` literal shells (`surface.constant`, `88`), and introduces
zero-import built-in `Option<T>` and `Result<T, E>` wired through postfix `?`
error propagation. Issue #150 adds append-only contiguous `Pool<T>`, compact
handles `Id<T>`/`Span<T>`, 4-byte niche `Option<Id<T>>`, post-order
`pool <- expr` insertion, and anchored `switch` / top-level `bucket ... on pool[id]`
pattern matching (`model.pool` and `borrow.pool`). Issue #143 and Issue #171
introduce `'a`-free lexical `view` declarations (`View : Interface`, read-only
`View : Copy {}`, `{ field }` shorthand and `..base` updates, `borrow.storage`
and `borrow.escape` provenance) and enforce `param <= 4` (`module.arity`, `89`)
and per-file unordered bare basic-parameter pair cap `<= 2` piercing `type`
aliases (`module.signature`, `90`). Issue #154 embeds a purified atomic
single-word lexicon (`lexical.vocabulary`, `93`). Issue #189 classifies
concatenated known stems as `lexical.compound` (`95`), refuses role-masked AST
shapes as `lexical.role` (`96`), admits at most 20 lowercase domain words in
`simplex.toml` `terms` (`module.vocabulary`, `94`, including masked, compound,
unused and workspace-union overflow), and bounds each Bailiwick's distinct
structural vocabulary inside `V <= 96 + 2 * N / 5`. Constant-pool overflow reports `emit.pool` (`97`). Issue #153 adds backed scalar `enum` (`model.backing`,
`98`), first-class `Range<T>.order`, `refine` (`model.refine`, `99`) and `map`
(`model.mapping`, `100`), zero-allocation slice `.find`/`.any`/`.all`/`.fold`/`.copy`/`==`
using built-in `Option<T>`, `interface comptime` pre-condition contracts, `{ ... }`
skeleton stubs (`build` exit 4; `seal`/`publish` exit 7), and the zero-exemption
single-Bailiwick canonical SSA clone gate (`module.clone`, `101`).

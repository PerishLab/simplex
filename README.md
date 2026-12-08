# Simplex native workspace

Install the standing `simplex` release from Wharf (`curl -fsSL https://releases.simplex.perish.uk/manage.sh | sh` on Linux/macOS, or `https://releases.simplex.perish.uk/manage.ps1` on Windows), or bootstrap `./simplex` from an installed `simplex` binary. Build the workspace and run the inner-loop checks:

```sh
simplex build
./simplex smoke
```

Use the workspace fixture to exercise sealing and publishing.

```sh
./simplex seal tools/workspace/lemmas/parcel
mkdir -p /tmp/simplex-home
./simplex publish tools/workspace/lemmas/parcel --home /tmp/simplex-home
```

Wharf bootstraps each new release across `x86_64-unknown-linux-gnu`,
`aarch64-apple-darwin` and `x86_64-pc-windows-msvc` from the standing stable
`simplex` channel on `https://releases.simplex.perish.uk`; the user-facing
`SKILL.md` brief is hosted on Depot (`https://depot.simplex.perish.uk`).

On Linux, a repeat workspace build keeps a byte-identical executable with its
original inode and modification time. For a single native app, the compiler
stores a 160-byte SHA-256 receipt in `.simplex-build` at the workspace root.
It checks the running compiler, source contents and file boundaries, resolved
graph and selected entries, and executable contents and mode before reusing
a successful compilation. Discovery, import resolution, manifest checks and
formatting run on each build. Removing the receipt or running without a kernel
SHA-256 socket takes the full build path.

`simplex --help` prints command usage. `simplex --version` prints the
Wharf-bound release marker, or `simplex 0.0.0` for a local unbound build.
Release builds of the Simplex app embed a 4096-byte `RELEASE.IDENT.V2`
region in ELF `.relid`, Mach-O `__DATA,__relid`, or PE `.relid`. The emitted
target determines the origin triple. The compiler leaves the commit and
binding payload empty for Wharf to bind offline. Windows builds also carry
`IMAGE_DEBUG_TYPE_REPRO`.

The workspace manifest selects the fifteen acyclic compiler Lemmas (`ir`, `site`, `syntax`, `ink`, `pack`, `model`, `check`, `flow`, `lower`, `ssa`, `machine`, `arm`, `intel`, `object`, `cli`), the Simplex app and the `guard`, `profile` and `smoke` tools. With a schema-only manifest, the driver discovers Lemmas under
`lemmas/`, app entries at `apps/*/main.sx` and private tools at `tools/*.sx`.
Run `simplex format [--check] [PATH]` to format the current workspace, a
directory, or a single `.sx` file. `format` writes changed files only.
`format --check` leaves files untouched and reports `surface.format` (exit 7)
if a source needs formatting. Unknown subcommands such as `check` return
usage exit 2.

Local builds, `run`, and repository tools apply or check canonical formatting
before topology and frontend checks. A root build verifies the shared graph
(`lemmas/*`, `apps/*`, `tools/*.sx`) and writes application binaries to the
workspace root. A pure Lemma workspace can build successfully without apps.
`build --verify`, a directory build without `-o`, `outline`, `seal`, and
`publish` check formatting without writing sources. Builds containing
`{ ... }` skeleton stubs complete verification and exit 4 without emitting
binaries. `seal` and `publish` refuse stubs with exit 7.
Repository-private tools such as `tools/guard.sx` still run as `./simplex guard`.
`--target` accepts `linux-x86_64`, `windows-x86_64` and `darwin-aarch64`.

The read-only recovery command `simplex cookbook [--json] [CODE]` lists codes
and their exit conditions, including `surface.bucket` and `module.file`.
Run `simplex cookbook lexical.compound` for a worked naming prescription, or
add `--json` for the same entry as an object.

`tools/workspace` is an ordinary workspace with two apps sharing a Lemma.
From that directory, run `../../simplex build` and `../../simplex arguments hello`.
The tool receives one five-byte argument and exits 25.

`./simplex smoke` runs machine and decoder unit checks and executes a
representative corpus case. For delivery, run the three-generation check
and full guard from the workspace root. The full guard also profiles fresh
images for all three targets.

```sh
./simplex build lemmas/cli/process.sx -o ./sxc
./sxc build simplex -o ./simplex
./simplex build simplex -o ./simplex2
cmp ./simplex ./simplex2
./simplex guard
./simplex guard tools/corpus/fault   # expected exit 7
```

`./simplex profile <binary>` prints a JSON instruction profile for a native
Simplex ELF64, PE32+, or Mach-O 64 image up to 16 MiB. It reports file-backed
executable bytes separately from the decoded startup, runtime and routine
code. The trap map identifies the code end, keeping constant pools, trailing
trap tables and import data out of the instruction totals. Family percentages
use one common instruction total. See [the measurement contract](DESIGN.md#native-image-profiles).

The native guard reads tools/corpus/list. A pass row checks an executable,
a read row checks the native frontend grammar, a reject row checks a numeric
rule and byte offset, and a fail row requires exit 7 from the compiler.
Issue #139 and Issue #326 enforce two-tier workspace topology: top-level
`lemmas/`, `apps/` and `tools/` member containers require exact directory/file
shapes (`module.layout`, `112`) and are exempt from `module.fanout`, while
member subdirectories enforce `file <= 300`, `fanout <= 10` and `path <= 3`. Issue #140 adds
first-class fixed-size value arrays `[T; N]` (`[e1, e2, ...]` and `[v; N]`
unconditionally produce `[T; N]`, never `List<T>`) and enforces `field <= 6`
(`model.field`) on every `struct` declaration. Issue #142 adds compile-time
`.rodata` linear-time `Regexp` literals, `~` / `bucket` regex arms and
`.prefix`/`.prefixat`/`.find`/`.strip`/`.capture<K>`/`.spans<K>`/`Text.write`
while refusing single-quoted character literals (`lexical.character`) and raw
`Text` byte-indexing, slicing, `.len()` or `""` equality (`model.text`).
Issue #156 introduces O(1) front-end indexing, single-pass lowering and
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

# Simplex native workspace

The prototype contains a native compiler and its sources. Unpack the
matching fixed-digest seed as `./simplex` and run the following commands.

```sh
./simplex check
./simplex format
./simplex build
./simplex guard
./simplex guard tools/corpus/fault   # expected exit 7
./simplex seal tools/workspace/lemmas/sealbox
mkdir -p /tmp/simplex-home
./simplex publish tools/workspace/lemmas/sealbox --home /tmp/simplex-home
```

Linux x86_64 seed SHA-256 is
`ee20cd503e181670eb237518d71c275ae2eda791196c8a07bd566a55ced1885c`.
Windows x86_64 seed SHA-256 is
`5a4f43c9612f0f6812aabf478b3200fa88c52a7e5e62bda6fd053d3b6c0ea44e`.
macOS ARM64 seed SHA-256 is
`9f22533ebe9fd91b1f1e048baf0833d0c21f9c0d09d66e875a4dfe1efd12dfa0`.

The workspace manifest selects the compiler Lemma, Simplex app and guard
tool. With a schema-only manifest, the driver discovers Lemmas under
`lemmas/`, app entries at `apps/*/main.sx` and private tools at `tools/*.sx`.
A root build writes each application to the workspace root. Root formatting
updates sources in place. Single-file formatting writes to standard output.
`--target` accepts `linux-x86_64`, `windows-x86_64` and `darwin-aarch64`.

`tools/workspace` is an ordinary workspace with two apps sharing a Lemma.
From that directory, run `../../simplex build` and `../../simplex args hello`.
The tool receives one five-byte argument and exits 25.

To reproduce the compiler from disk, run the following commands in this directory.

```sh
./simplex build lemmas/compiler/cli/process.sx -o ./sxc
./sxc build simplex -o ./simplex
./simplex build simplex -o ./simplex2
cmp ./simplex ./simplex2
```

The native guard reads tools/corpus/list. A pass row checks an executable,
a read row checks the native frontend grammar, a reject row checks a numeric
rule and byte offset, and a fail row requires exit 7 from the compiler.
Issue #139 makes `file <= 300` and `fanout <= 10` hard gates on loaded
sources and on `lemmas`, `apps` and `tools` directories. Issue #140 adds
first-class fixed-size value arrays `[T; N]` (`[e1, e2, ...]` and `[v; N]`
unconditionally produce `[T; N]`, never `List<T>`) and enforces `field <= 6`
(`model.field`) on every `struct` declaration. Issue #142 adds compile-time
`.rodata` linear-time `Regexp` literals, `~` / `bucket` regex arms and
`.prefix`/`.prefixat`/`.find`/`.strip`/`.capture<K>`/`.spans<K>`/`Text.write`
while refusing single-quoted character literals (`lexical.character`) and raw
`Text` byte-indexing, slicing, `.len()` or `""` equality (`model.text`).
Issue #156 introduces O(1) front-end indexing, single-pass lowering and
code generation, shared-graph workspace `check`, and non-silent diagnostics
(`model.coercion`, `model.type`, `module.capacity`) for every `check`/`build`
rejection.

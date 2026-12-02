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
`f781f2de76e2106fe715788b3a4a40fcfd9b5d54283adf54a5fe1e4dddcccb37`.
Windows x86_64 seed SHA-256 is
`69bab696b165e30835ccc00ca1b4fa7a696e695db2c220aca65501d1b332a27e`.
macOS ARM64 seed SHA-256 is
`3545b8f7c0c443d1d57643b6b3edb0794997c8a60a5c866dd0071ddbfdc00f32`.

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

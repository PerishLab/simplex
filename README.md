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
`db04f8f41e6f0b5386823b8778702fdc07a3fae98e80801cc6495a43cc46e956`.
Windows x86_64 seed SHA-256 is
`f91b43501aa2fc95e01e84a32d992ecd69bc82500aac9fa89b4c8a1333af1767`.
macOS ARM64 seed SHA-256 is
`378acaf091e1dc06a8a050b066036f3129904cf3ac3cd90509338c312fdf9781`.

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
sources and on `lemmas`, `apps` and `tools` directories.

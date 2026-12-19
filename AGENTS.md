# Simplex

开工与交付或关闭 Issue 前须阅读 [PerishLab 交付治理](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)。本文件仅保留本封域章程与硬约束，不复写组织法源。

## Question

一门围绕结构清澈度、所有权内存安全、无 LLVM 快速机器码生成与一等动态库（`dylib`）原生构建的系统级通用语言与编译器，如何让通过编译的程序天然易读并实现亚秒级确定性核验？此前该代价只能由宿主语言外部语法投影、沉重的 LLVM 串行重编译租约及人工防逃生口纪律在外部承担。

## Responsibility

Simplex（`Project #13 · Simplex · Native`）拥有 `.sx` 语言规范、`simplex.toml` 原生工作区、前端检查与降级管线、四元组 Lemma 印章与 Create-Only S3 分发、无 LLVM 的 `x86_64`/`aarch64` 机器码生成，以及无系统链接器的 `ELF64`/`PE32+`/`Mach-O 64` 二进制发射。三端稳定版经 Wharf 分发（`https://releases.simplex.perish.uk`），单文件 `SKILL.md` 经 Depot（`https://depot.simplex.perish.uk`）交付。

## Invariants

- **工作区拓扑**：根 `simplex.toml`（`simplex.workspace/v1`）承载 15 个无环编译器 Lemma（`ir`、`site`、`ink`、`pack`、`syntax`、`model`、`check`、`flow`、`lower`、`ssa`、`machine`、`arm`、`intel`、`object`、`cli`）、独立的终端界面 Lemma `tui` 与 `apps/simplex`，严守零回边 DAG。
- **三代确定性自举**：干净检出经 Wharf 稳定版自举（`simplex build lemmas/cli/process.sx -o ./sxc` → `./sxc build simplex -o ./simplex` → `./simplex build simplex -o ./simplex2`），`G1 == G2` 逐字节一致。
- **热缓存与并发确定性**：增量缓存仅驻留 `SIMPLEX_HOME/cache`（仓内零生成缓存与锁文件）并附 SHA-256 校验，冷热缓存及单多核波次产物逐字节一致。
- **发行槽位**：`apps/<app>/main.sx` 内嵌 4096 字节 `RELEASE.IDENT.V2` 槽位（ELF64/PE32+ `.relid`，Mach-O `__DATA,__relid`）供 Wharf 离线绑定，本地构建输出 `0.0.0`。
- **三端零链接器直出**：Linux x86_64 ELF64 直走 syscall 且零 `libc.so.6` `DT_NEEDED`；Windows x86_64 PE32+ 按需分组 IAT（`KERNEL32.dll`、`bcrypt.dll`、`ws2_32.dll`）；Darwin arm64 Mach-O 64 按需绑定 `libSystem` 并内嵌 `LC_CODE_SIGNATURE`。
- **零栈协程与 FFI 封禁**：异步降级为地址稳定的零栈 `Fiber<T>` 延续帧，源码禁 `extern "c"`，宿主能力仅经正交导入命名空间赋权。
- **四元组身份与动态库隔离**：发布 Lemma 由 `(scope, name, x.y.z, channel)` 唯一寻址，动态库以 `<16hex>.{so,dll,dylib}` 隔离符号与文件名，编译期拒绝碰撞。
- **无锁文件与机械印章**：禁 `simplex.lock` 与模糊版本范围，S3 严守 `If-None-Match: "*"`，由 `simplex.seal/v1` `[contract]` 机械门控 `x`（`--epoch`）、`y`（公开契约与物理布局变更）与 `z`（兼容补丁）。
- **传递依赖解析**：同 `(scope, name)` 仅选相同 `x/y/channel` 下最高 `z`，主次版本或频道冲突直接打印双引入链并退出 `7`，拉取强制 SHA-256 校验且零回退。
- **零权能单测与黑盒边界**：`simplex specs` 仅经公开接口调用被测模块并禁绝宿主权能、线程、动态库或外部导入（违者退出 `7`）；真实宿主黑盒场景归 Seatrial。
- **热点暂存与驱逐**：根 `AGENTS.md` 为唯一非结构化章程，硬约束单行成条；热点一旦下沉为编译器门禁、`simplex cookbook` 或 `plumb` 规则，须同提交驱逐。

- **终端边界**：`import tty` 提供 `open()`、`Session.raw()`、`size()` 和 `restore()`。重定向时处理不可用结果。一次会话由同一调用方持有，退出时显式恢复。输入、输出走 `process`。独立应用在清单中声明正式发布的 `perish/tui` 后可导入 `tui.{cell, edit, history, keys, paint, screen}`。这些模块只处理数据。
- **交互循环**：按 `keys.Decoder.read` 返回的 `used` 前进，保留解码器跨块接收 UTF-8 和括号粘贴。仅 `submit` 确认输入，流尾调用 `finish()`。输出到达时追加到 `history.create(行数, 每行字节上限)`，编辑与滚动独立。按窗口尺寸更新 `paint.Painter`，仅在 `draw` 成功后写出 `frame()`。处理容量不足和短写，回看锚点随旧行淘汰而钳制。显示列宽按标量估算，不能保证所有终端的组合字形一致。

## Non-goals

- 不解决或吞并标记、布局、样式（视觉交互层语言）或其他专用领域语言（DSL）。
- 不依赖 LLVM、Cranelift 或外部系统链接器/SDK 后端。
- 不引入追踪式垃圾回收器（GC）或类/结构体继承层级。
- 不在 `.sx` 源码内内建白盒单测语法（`test`、`@test`）或条件编译分叉（`@cfg`）。
- 不允许源码注释、`if` 语句（严守 `only-switch`）、隐式类型转换或多词局部标识符。
- 不引入 `simplex.lock`、模糊版本范围、远端预编译 `dylib` 或跨版本隐式回退。
- 不替代域内交付、骨架守卫、黑盒海试或分发控制面（`Concord`、`Plumb`、`Seatrial`、`Wharf`）。

## Authorities

- [plumb.toml](plumb.toml) 与 [simplex.toml](simplex.toml)：骨架席位、封域身份（`ns = "simplex"`）、Wharf 发布配置与原生工作区/词池清单。
- 语言与工具链规范由 Depot 托管（`https://depot.simplex.perish.uk`，经 `plumb depot skill` 读取），恢复与门禁细则以 `simplex cookbook [--json] [CODE]` 与 `simplex --help` 为准。
- 规划归于 [Project #13 (`Simplex · Native`)](https://github.com/orgs/PerishLab/projects/13)（冷启动归档见 [Project #12](https://github.com/orgs/PerishLab/projects/12)）；决策与验收记录于本仓 Issues 与 pull requests。

## Verification

分层验证纪律（主控派单前单次执行 `runseal :identity.liberte plumb specs pull --refresh` 预热 `SIMPLEX_HOME/cache/specs`，执行席位直接离线快验，内环禁盲跑三代自举）：

- **内环静态快验（约 `29s`）**：语法、类型、所有权或词池改动，仅跑 `simplex format --check` 与 `simplex build --verify`。
- **内环单代探针（首建约 `47s`，发射 `< 0.1s`）**：`intel`/`arm`/`object` 或产物头改动，在 `$TMPDIR` 单次构建 `simplex build lemmas/cli/process.sx -o "$TMP/sxc"`，复用 `"$TMP/sxc" build "$TMP/probe.sx" --target <linux-x86_64|darwin-aarch64|windows-x86_64> -o "$TMP/probe"` 证伪，禁仓内留临时制品。
- **定稿单次终局门禁**：冻结代码树上单次通过三代自举（`G0 -> sxc -> G1 == G2`）与下述门禁（离线复用或水合基线 specs 并写 `Plumb-Guard-Proof`）；异源复核在 `.sx` 树哈希未变时直接复用已验 `G2` 做对抗探针，零重复三代重编。
- **性能配对基准**：安静窗口预锁唯一 `primary`，冷暖 `AB/BA` 交替跑满，次要场景 `median(g)>=0`、`P95(B)<=P95(A)`，`max(A[:5])/min(A[:5])-1>8%` 熔断重采。

```sh
simplex format --check
simplex build --verify
plumb doctor .
plumb guard
```

## Exit

- **退役（Retire）**：若宿主语言配合外部静态门禁能以低于长期维护专用编译器的综合成本满足结构清澈度、能力隔离及编译延迟要求，则按治理程序冻结退役。
- **拆分（Split）**：若无 LLVM 原生机器码后端或 `dylib` ABI 底座在 `.sx` 编译之外出现独立异构消费方，则拆分为独立封域并移交对应权威与核验集。

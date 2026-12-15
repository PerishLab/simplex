# Simplex

开工与交付或关闭 Issue 前须阅读 [PerishLab 交付治理](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)。该文件拥有组织级 Issue、pull request、验收、版本与发布政策；本文件仅保留本封域章程与硬约束，不复写组织法源。

## Question

一门围绕结构清澈度、所有权内存安全、无 LLVM 快速机器码生成与一等动态库（`dylib`）原生构建的系统级通用编程语言与编译器，如何让每一份通过编译的程序在高密度人机协作下天然易读，并实现亚秒级确定性核验？此前，PerishLab 只能通过宿主语言外部语法投影（`Ectropy`）、沉重的 LLVM 串行重编译租约与缓存包裹（`Plumb Guard`），以及抵御宿主语言逃生口的人工纪律在外部承担这笔代价。

## Responsibility

Simplex（正式封域 / Standing Bailiwick，`Project #13 · Simplex · Native`）拥有 `.sx` 系统级通用语言规范、`simplex.toml` 原生工作区、前端检查与降级管线、四元组 Lemma 印章与 Create-Only S3 分发、无 LLVM 的 `x86_64`/`aarch64` 原生机器码生成，以及无系统链接器的 `ELF64`/`PE32+`/`Mach-O 64` 三端二进制发射。日常编译、守卫、封印与本地发布统一经原生 `.sx` 驱动执行；三端正式稳定版经 Wharf 分发（`https://releases.simplex.perish.uk`），面向使用者的托管单文件 `SKILL.md` 经 Depot（`https://depot.simplex.perish.uk`）交付。

## Invariants

- **工作区拓扑**：根 `simplex.toml`（`simplex.workspace/v1`）承载 15 个无环编译器 Lemma（`ir`、`site`、`ink`、`pack`、`syntax`、`model`、`check`、`flow`、`lower`、`ssa`、`machine`、`arm`、`intel`、`object`、`cli`）与 `apps/simplex`，成员变更不得破坏零回边 DAG。
- **三代确定性自举**：干净检出经 Wharf 稳定版自举（`simplex build lemmas/cli/process.sx -o ./sxc` → `./sxc build simplex -o ./simplex` → `./simplex build simplex -o ./simplex2`），`G1 == G2` 逐字节一致。
- **热缓存与并发确定性**：增量热缓存仅驻留 `SIMPLEX_HOME/cache`（仓内零生成缓存与锁文件），条目均附 SHA-256 完整性校验，冷热缓存及单多核拓扑波次构建产物逐字节一致。
- **发行槽位**：标准应用入口 `apps/<app>/main.sx` 按规范化 `<APP>` 前缀内嵌 4096 字节 `RELEASE.IDENT.V2` 槽位（ELF64/PE32+ `.relid`，Mach-O `__DATA,__relid`），供 Wharf 离线绑定，未绑定本地构建输出 `0.0.0`。
- **三端零链接器直出与宿主边界**：Linux x86_64 ELF64 直走 syscall 且零 `libc.so.6` `DT_NEEDED`，Windows x86_64 PE32+ 按需分组 IAT（`KERNEL32.dll`、按需 `bcrypt.dll`/`ws2_32.dll`），Darwin arm64 Mach-O 64 按需绑定 `libSystem` 并内嵌 `LC_CODE_SIGNATURE`。
- **零栈协程与 FFI 封禁**：异步计算降级为地址稳定的零栈 `Fiber<T>` 延续帧，源码禁 `extern "c"`，宿主能力仅经正交导入命名空间按需赋权。
- **四元组身份与动态库隔离**：已发布 Lemma 由 `(scope, name, x.y.z, channel)` 唯一寻址，动态库经 16 位十六进制摘要隔离符号与文件名（零 `lib` 前缀 `<16hex>.{so,dll,dylib}`），编译期拒绝哈希或输出碰撞。
- **无锁文件 Create-Only S3 与机械印章**：禁止 `simplex.lock` 与模糊版本范围，S3 写入严守 `If-None-Match: "*"`，由 `simplex.seal/v1` `[contract]` 机械门控 `x`（`--epoch`）、`y`（破坏性 `pub` 签名、结构体物理布局、`pub enum` 判别值与虚表槽位）与 `z`（兼容补丁）。
- **传递依赖确定性解析**：加载源码前对同 `(scope, name)` 仅选相同 `x/y/channel` 下最高 `z`，主次版本或频道冲突直接打印两条引入链并退出 `7`，拉取强制 SHA-256 校验且零回退。
- **零权能单测与黑盒边界**：`simplex specs` 仅经公开接口调用被测模块并禁绝一切宿主权能、线程、动态库或外部函数导入（违者退出 `7`），真实宿主环境黑盒场景由 Seatrial 经正式分发产物执行。
- **文档与热点暂存纪律**：根 `AGENTS.md` 为仓内唯一非结构化章程与未固化跨任务热点暂存区，每条硬约束单行独立成条；任何热点一旦下沉为编译器门禁、`simplex cookbook`、`ectropy` 或 `plumb` 规则，必须在同次提交中从 `AGENTS.md` 驱逐。

## Non-goals

- 不解决或吞并标记、布局、样式（如视觉交互层语言）或其他专用领域语言（DSL）。
- 不依赖 LLVM、Cranelift 或外部系统链接器/SDK 后端。
- 不引入追踪式垃圾回收器（GC）或类/结构体继承层级。
- 不在 `.sx` 源码内内建白盒单测语法（`test`、`@test`）或条件编译分叉（`@cfg`）。
- 不允许源码注释、`if` 语句（严守 `only-switch`）、隐式类型转换或多词局部标识符。
- 不引入 `simplex.lock` 锁文件、模糊版本范围、远端预编译 `dylib` 制品或跨版本/跨频道隐式回退。
- 不替代域内交付、结构规范、黑盒海试或分发控制面（`Concord`、`Plumb`、`Ectropy`、`Seatrial`、`Wharf`）。

## Authorities

- [plumb.toml](plumb.toml) 与 [simplex.toml](simplex.toml)：仓库骨架席位、封域身份（`ns = "simplex"`）、Wharf 三端自举发布配置（`https://releases.simplex.perish.uk`）与原生工作区/词池清单。
- 面向使用者的语言与工具链规范由 Depot 托管（`https://depot.simplex.perish.uk`，经 `plumb depot skill` 读取），错误恢复与门禁细则由 `simplex cookbook [--json] [CODE]` 与 `simplex --help` 提供只读权威。
- 活跃规划归于 [Project #13 (`Simplex · Native`)](https://github.com/orgs/PerishLab/projects/13)，冷启动归档见 [Project #12 (`Simplex · Cold-start`)](https://github.com/orgs/PerishLab/projects/12)；设计决策与验收统一记录于 `PerishLab/simplex` GitHub Issues 与 pull requests。

## Verification

分层验证纪律（Linux `x86_64` Wharf 稳定版基准；日常按改动面走内环快验，禁每次微调盲跑三代自举与 48 项远端 specs）：

- **内环静态快验（约 `29.4s`）**：前端语法/类型/所有权及 `ectropy` 词表改动，跑 `simplex format --check`、`simplex build --verify` 与 `ectropy .`。
- **内环单代探针（首次约 `47.1s`，发射 `< 0.1s`）**：`intel`/`arm`/`object` 机器码、ABI 或产物头改动，在仓外 `$TMPDIR` 构建一次 `simplex build lemmas/cli/process.sx -o "$TMP/sxc"`，复用 `"$TMP/sxc" build "$TMP/probe.sx" --target <linux-x86_64|darwin-aarch64|windows-x86_64> -o "$TMP/probe"` 反汇编或真机证伪，禁仓内落盘临时制品。
- **定稿单次终局门禁（约 `314.0s`，单代 `6.7x` / 静态 `10.7x`）**：内环仅用于局部试错；定稿提审及合入已同步 `main` 前，须在冻结代码树单次通过三代自举（`G0 -> sxc -> G1 == G2` 逐字节一致）及下述全量门禁（`plumb guard` 拉取 48 项远端基线 specs 并写 `Plumb-Guard-Proof`）；异源复核在 `.sx` 树哈希与输入未变时复用已证 `G2` 与暂存证明做对抗探针，零重复三代重编；真实宿主黑盒由 Seatrial 执行。
- **性能配对基准**：安静窗口（入口 `load1 <= 2.0`，无外部编译器重叠）预锁唯一 `primary`，冷暖 `AB/BA` 交替跑满，禁事后挑指标。次要场景均跑满且 `median(g)>=0`、`P95(B)<=P95(A)`。`max(A[:5])/min(A[:5])-1>8%` 熔断整批重采。`k=5` 仅影子记录，暂禁自动早停，多文件满额复核。

```sh
simplex format --check
simplex build --verify
plumb doctor .
ectropy .
plumb guard
```

## Exit

- **退役（Retire）**：若宿主语言配合 `Ectropy` 与 `Plumb` 能以低于长期维护专用编译器的综合成本满足 PerishLab 的结构清澈度、能力隔离及编译链接延迟要求，则按治理程序冻结并退役本封域。
- **拆分（Split）**：若 Simplex 的无 LLVM 原生机器码后端或 `dylib` ABI 底座在 `.sx` 编译之外出现独立异构消费方，则将该底座拆分为独立封域并移交对应权威与核验集。

# Simplex

开工与交付或关闭 Issue 前须阅读 [PerishLab 交付治理](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)。该文件拥有组织级 Issue、pull request、验收、版本与发布政策；本文件仅保留本封域章程与硬约束，不复写组织法源。

## Question

一门围绕结构清澈度、所有权内存安全、无 LLVM 快速机器码生成与一等动态库（`dylib`）原生构建的系统级通用编程语言与编译器，如何让每一份通过编译的程序在高密度人机协作下天然易读，并实现亚秒级确定性核验？此前，PerishLab 只能通过宿主语言外部语法投影（`Ectropy`）、沉重的 LLVM 串行重编译租约与缓存包裹（`Plumb Guard`），以及抵御宿主语言逃生口的人工纪律在外部承担这笔代价。

## Responsibility

Simplex（正式封域 / Standing Bailiwick，`Project #13 · Simplex · Native`）拥有 `.sx` 系统级通用语言规范、`simplex.toml` 原生工作区、词法/语法、类型与借用检查器、`comptime`/`meta` 求值器、四元组 Lemma 清单/印章/审计与 Create-Only S3 SigV4 分发（`simplex-package`）、单包及跨包 `HIR -> LIR` 与零栈协程 `Fiber<T>` 降级（`simplex-hir`、`simplex-ir`）、无 LLVM 的 `x86_64`/`aarch64` 原生机器码生成器（`simplex-target`），以及无系统链接器的 `ELF64`/`PE32+`/`Mach-O 64` 二进制发射器（`simplex-object`）。早期 Rust crates 工作区已退役，日常编译、守卫、封印与本地发布统一经原生 `.sx` 驱动执行；三端正式稳定版经 Wharf 分发（`https://releases.simplex.perish.uk`），面向使用者的托管单文件 `SKILL.md` 经 Depot（`https://depot.simplex.perish.uk`）交付。

### 工作区拓扑与原生自举

- 根 `simplex.toml`（`schema = "simplex.workspace/v1"`）命名工作区：`lemmas/<name>/` 为带自身 `simplex.toml` 的可复用包；`apps/<name>/main.sx` 为可独立构建、运行与交付的程序；`tools/<name>.sx` 为按名运行、可导入 Lemma 的仓内私有工具（工作区 `build` 不发射 `tools` 产物），`tools/<subdir>/` 承载仓内私有支撑套件（`tools/corpus`、`tools/host` 豁免 `.sx` 模块检查；含 `simplex.workspace/v1` 的子目录按嵌套工作区递归核验）。顶层 `lemmas/`、`apps/`、`tools/` 容器在磁盘上均按需可选；若根 `simplex.toml` 显式声明 `lemmas = [...]`、`apps = [...]` 或 `tools = [...]`（裸词干，不带 `.sx`），磁盘席位须与声明清单 1:1 无重无漏双向匹配，违者报 `module.layout`（`112`，退出 `7`）。
- 裸名在 `apps/<name>/main.sx` 存在时打开它，否则打开 `tools/<name>.sx`；含 `/` 或以 `.sx` 结尾的路径视为文件。无入口参数的 `build` 在工作区根目录为每个 `app` 写出可执行体，并核验整封域共享图（`lemmas/*`、`apps/*`、`tools/*.sx`），在拓扑检查及源码加载前对合法源码原地零冗余格式化（解析失败文件保持原样）；无 `apps/` 的纯 Lemma 工作区仍以退出码 `0` 完成。
- `build --verify`（同义 `--front`）对工作区或指定目录/入口先只读检查格式（不规范报 `surface.format`，退出 `7`），再做单遍封域模块图加载，跑完全部前端与模块级门禁（类型、借用、`{ ... }` 骨架桩退出 `4`、词法/词表/扇出/文件定律、`module.signature`、全封域 SSA `module.clone` 退出 `7`），跳过 `SSA -> Machine -> RegAlloc -> Encode -> Object` 且不发射二进制。无 `-o` 的目录目标 `build <dir>` 走同一单遍零代码生成路径。并行分支合入 `main` 前须对已同步的 `main` 跑通 `./simplex build --verify`，以免跨 PR 的 `module.clone` / `module.signature` 碰撞漏入主干。
- `simplex format [--check] [path]` 默认处理当前工作区，也接受单个 `.sx` 文件或目录。默认仅写入发生变化的文件，`--check` 全程只读且以 `surface.format`（退出 `7`）拒绝不规范源码。普通构建、`run` 与工具执行在读取源码时先应用或检查规范格式，使文件行数、诊断位置和编译均以规范字节为准。
- 当加载源码含 `{ ... }` 骨架桩（`fn` 或 `struct`/`enum`/`view`）时，`build` 原地格式化合法源码，执行整封域类型、借用、契约、词法与克隆检查，在 `stderr` 输出 `path:line:col: skeleton stub` 且不发射二进制，以退出码 `4` 结束；`seal` 与 `publish` 以退出码 `7` 拒绝 `{ ... }` 骨架桩。
- 生产成员为 15 个严格无环（0-back-edge DAG）编译器工作区 Lemma——基础与排版层 `ir`、`site`、`ink`，封印分发层 `pack`，前端五阶段 `syntax -> model -> check -> flow -> lower`，后端四阶段 `ssa -> machine -> {arm, intel}`，三端二进制发射层 `object`，以及顶层驱动 `cli`（自举入口 `lemmas/cli/process.sx`）——连同 `simplex` 应用及 `guard`、`profile`、`smoke` 仓内工具；`tools/workspace` 下含共享 `witness.mark` 的双程序、参数计数工具与私有封印夹具。
- 干净检出由 Wharf 当前稳定版（`https://releases.simplex.perish.uk`）已安装的 `simplex` 驱动完成三阶段确定性原生自举：
  ```sh
  simplex build lemmas/cli/process.sx -o ./sxc
  ./sxc build simplex -o ./simplex
  ./simplex build simplex -o ./simplex2
  ```
  同一源码连续构建字节级完全一致，可观测源码变动则产物随之变化。`apps/simplex` 内嵌 `RELEASE.IDENT.V2` 发行槽位，`simplex --version`（`-V`）输出 Wharf 绑定发行标识（未绑定本地构建输出 `simplex 0.0.0`）。驱动默认取宿主机目标，支持显式 `--target`（`linux-x86_64`、`windows-x86_64`、`darwin-aarch64`），三端均零系统链接器直出二进制。日常生命周期动词为 `format`、`build`、`specs`、`seal`、`publish`（未知子命令含 `check` 返回用法退出码 `2`；仓内工具如 `tools/guard.sx` 仍按 `./simplex guard` 运行）。
- 导入搜索依次尝试导入文件所在目录、入口目录、同级 `pass/` 目录、所属 Lemma 根（`lemmas/<name>/`）及 `lemmas/` 加点分路径（如 `import witness.mark` 打开 `lemmas/witness/mark.sx`）；外部依赖从 `--home` 或 `SIMPLEX_HOME` 解析并在解包至 `<home>/cache` 前校验归档摘要。常量池超 `limits.bytes` 时 `build` 打印 `emit.pool` 及所需/可用字节数并退出 `7`；源码定位的编译拒绝输出 `path:line:col: rule` 并退出 `7`（含未归类类型/借用回退码 `model.type` 与内存池/输出缓冲溢出 `module.capacity`）；`seal` 与 `publish` 保持工作树只读并以 `surface.format`（退出 `7`）拒绝未格式化文件；未解析导入退出 `9`；字节缓冲的 `List.filled` 须传 `u8` 填充值，裸整数 `0` 不是 `[u8]` 切片。

- 按需可达子图、逐包热缓存与拓扑波次并发：针对单个应用或工具的构建与核验仅加载并编译从该入口经导入边可达的源码子图，不会因为工作区内其他无关席位存在坏文件而受阻；无入口的全工作区构建与核验继续审查整封域共享图。本地热缓存统一落盘于 `SIMPLEX_HOME` 下的 `cache` 目录（可通过环境变量或 `--home` 覆盖），工作区仓库内不新增缓存目录或状态文件：其中 `lemmas` 分区按编译器自身摘要、工作区与包清单、印章、包内源码及上游依赖传递摘要存放已验词法带，`ir` 分区存放已验接口与降级后的中间表示，`shards` 分区按目标平台三元组、构建形态与例程区段存放原生机器码分片，`build` 与 `verify` 分区存放整图热命中回执与产物，所有条目均附带完整性摘要并在损坏或版本变动时自动重建。编译前后端均沿无环 Lemma 依赖图的拓扑波次推进，同一波次内无依赖关系的兄弟包由工作线程并发执行词法表层审计、类型与借用检查降级以及原生机器码生成，主线程按确定性拓扑顺序归并结果，确保单核与多核以及冷热缓存产出的三端二进制字节完全一致（可通过 `--jobs` 控制并发度）。
- 零权能外部单测入口：`simplex specs [path]` 发现并运行独立于生产席位之外的 `specs` 目录单测文件，将同批兼容用例合编进极简零权能宿主机可执行体并缓存在 `SIMPLEX_HOME` 的 `cache/run` 与 `cache/specs` 中，热命中前逐字节核验缓存可执行体摘要并在截断或篡改时自动重建。单测只能经公开接口访问被测模块，严禁导入 `host`、`fs`、`net`、`process`、`clock`、`entropy`、`env`、`thread` 等宿主权能、动态库声明或外部函数，违者以退出码七拒绝。

- `simplex entropy [--json]` 只读核验工作区，按子树势能排列文件、内部目录与 Lemma、App 席位，报告 `cap`、`shallow`、`shape`、`frag`、`coup`、主导分量与有向模块度。有效源码的连续评分仅作遥测，退出 `0`。既有布尔门禁继续裁决源码。遇结构热点时用 `simplex cookbook module.entropy` 四问核对实际消费者和责任边界，真实过载按 `workshop` 上报 `@coordinator` 或交由 `hanlin --tier leader` 审议。

### 核心对象

- **Token**：无回溯、无注释通道切分出的 `.sx` 词法片段。
- **Code**：拒绝非法 `.sx` 标本的确定性语法或语义法则标识；`simplex cookbook [--json] [CODE]` 提供触发条件、机械修复、留证要求与退出判据的只读恢复权威。
- **Suite**：位于 `tools/corpus`、由 `tools/corpus/list` 编目并经 `simplex prove` 或 `./simplex guard` 执行的原生语料集。
- **Coordinate**：强制四元组 Lemma 身份 `(scope, name, x.y.z, channel)`（`name` 为一级 `package` 或二级 `package.subpackage`），寻址不可变 `<scope>/<name>/<x.y.z>/<channel>/{source.tar, seal.toml}` 对象、`<16hex>` HIR 命名空间与零 `lib` 前缀的 `<16hex>.{so,dll,dylib}` 动态库。
- **Module**：经 `prepare` 降级为纯同步例程的目标无关 `simplex-ir` Block-Arg SSA 编译单元。
- **Artifact**：面向 `Elf`、`Portable` 或 `Mach` 的统一 `simplex-object` 代码、数据、符号、导入与 `Fixup` 重定位束。

## Invariants

具名声明均以其种类关键字起始：单次绑定用 `const`，可重赋绑定用 `let`；局部初始化允许运行期值，种子跨静态导入解析整型模块常量；需要可变或运行期初始化模块存储、或跨 `dylib` 读取数据绑定的函数报 `module.storage`。

- **实装真值优先**：`AGENTS.md` 仅记录已实装真值；目标架构与在途演化归入 [DESIGN.md](DESIGN.md) 与原生 GitHub Issues。
- **纯 `.sx` 标本集**：原生验收位于 `tools/corpus`，期望行存于 `tools/corpus/list` 而非标本源码内；`./simplex guard tools/corpus/fault` 必须以退出码 `7` 失败。
- **无锁文件 Create-Only S3 与机械 `x.y.z` 印章**：`simplex.toml`（`simplex.lemma/v1`，`[lemma]`，禁设 `entry`）仅接纳完整四元组坐标、`{ workspace = "*" }` 或 `{ workspace = "pkg.sub" }`（`publish` 时机械重写并核验），禁止 `simplex.lock`；由 `simplex.seal/v1`（含 API、ABI 与归档哈希）门控 `x`（`--epoch`）、`y`（破坏性 `pub` API/ABI）与 `z`（兼容）演进；S3 写入严守 `If-None-Match: "*"`，本地驱动 `publish --home <existing-dir>` 按 Create-Only 写入 `<home>/store/<scope>/<name>/<version>/<channel>/{source.tar, seal.toml}` 而不自启 S3 客户端；依赖拉取强制 SHA-256 校验且零回退。
- **编译期双层工作区布局与文件/目录拓扑（`#139`, `#314`, `#326`）**：工作区顶层容器与成员子目录实行分层门禁——顶层 `lemmas/`、`apps/`、`tools/` 容器按需可选且豁免 `module.fanout`，但存在时必须为目录：`lemmas/*` 非隐藏直接子项须为含 `simplex.toml` 的目录，`apps/*` 非隐藏直接子项须为含 `main.sx` 的目录，`tools/` 顶层非隐藏文件须以 `.sx` 结尾（禁止 `lemmas/*.sx` 与 `apps/*.sx` 游离源码文件；显式 `lemmas`/`apps`/`tools` 清单须与磁盘 1:1 对齐；`tools/<subdir>` 下 `simplex.workspace/v1` 递归核验至深度 4，`tools/corpus` 与 `tools/host` 豁免 `.sx` 模块检查），违者报 `module.layout`（`112`）。成员子目录层维持零松动：每个加载 `.sx` 文件净结构行（非空且非顶层 `import`/`dylib` 行）上限 `file <= 300`，超出报 `module.file`（`77`）；`lemmas/<name>/**`、`apps/<name>/**`、`tools/<subdir>/**` 每级目录直接非隐藏条目上限 `fanout <= 10`（席位根部跳过锚点文件 `simplex.toml` 或 `main.sx`，子目录零豁免；`apps/` 或 `lemmas/` 下即便路径后段含 `tools/corpus/` 或 `tools/host/` 仍受检），超出报 `module.fanout`（`78`）；席位根以下子目录层级上限 `path <= 3`，超出报 `module.path`（`111`）。上述拓扑违规均退出 `7`。
- **控制流与纯 `bucket` 法则（`#141`, `#152`）**：`early` 为唯一守卫式提前退出；`switch` 仅分派具名 `enum`；`inline` 已退役（`surface.inline`, `86`）。`bucket` 严格为顶层纯 `enum` 分类器声明（`[pub] [dylib] bucket name(params) -> Enum [on <subject>] { ... }`），必须显式标注具名 `-> Enum` 返回类型与末尾 `_ => expr` 分支，禁止匿名表达式 `bucket`、`loop bucket`、`&var` 可变参数/借用、`{ ... }` 块分支及方法/`async` 形态（`surface.bucket`, `87`）。`switch <bool>`、`loop switch`、对 `bool`/`enum` 做 `bucket ... on` 以及无可达回边的 `loop` 均被拒绝（`model.switch`、`control.switch`、`model.bucket`、`control.loop`）。
- **定长数组与结构体宽度（`#140`）**：`[T; N]` 为一等栈上定长值数组（`Copy` 当且仅当 `T : Copy`，零堆分配借用为 `&[T]`/`&var [T]`）；字面量 `[e1, e2, ...]` 与 `[v; N]` 恒生成 `[T; N]`（从不生成 `List<T>`），`N > 1` 的 `[v; N]` 要求 `T : Copy`（`borrow.copy`）。每个 `struct` 最多 6 个字段（`field <= 6`），超出报 `model.field`（退出 `7`）。
- **正则与字节跨度（`#142`）**：反引号字面量编译为 `.rodata` 线性时间 Thompson NFA `Regexp`（状态预算 96，重复上限 64；语法错误、反向引用或超预算报 `lexical.regexp`）。以 `subject ~ pattern`、`bucket` 正则分支、`.prefix`、`.prefixat`、`.find`、`.strip`、`.capture<K>`、`.spans<K>`、`Text.write` 与 `&[u8] == Text` 替代逐字节字符串循环；单引号字符字面量报 `lexical.character`；对 `Text` 做下标、切片、`.len()` 或与 `""` 判等/不等报 `model.text`（退出 `7`）。
- **半开切片与跨模块 `&var` 重借用（`#145`）**：切片支持半开 `[..end]`（默认 `0`）与 `[start..]`（默认 `base.len()`，`base` 只求值一次），而 `for i in 0..n` 保持显式双界；显式下界 `0`（`x[0..end]`）、同基 `.len()` 上界（`x[start..x.len()]`）及全切片（`x[..]`、`x[0..x.len()]`）报 `surface.slice`（`84`，退出 `7`）。`List<T>` 与 `[T; N]` 的 `&buf`/`&var buf` 零开销借用为 `&[T]`/`&var [T]`，按名传递 `&var [T]`/`&var T` 可跨本地、静态导入与 `dylib` 边界安全重借用并保留重叠、来源与逃逸检查。
- **结构体简写、`..base` 更新与借用解引用（`#146`）**：结构体字面量支持同名简写 `Type { field }` 与尾部函数式更新 `Type { changed: expr, ..base }`（精确名义类型匹配，`base` 求值一次）；手写 `field: field`、空 `Type { ..base }` 或对同类型 `base` 手写两处及以上 `f: base.f` 报 `surface.record`（`85`，退出 `7`）。`T : Copy` 时 `*ref` 可经 `&T`/`&var T` 复制完整 `T`（非 `Copy` 报 `borrow.copy`），`*slot = value` 在既有可变性、借用冲突与移动检查下经 `&var T` 写入完整 `T`。
- **模块级常量上限（`#149`）**：每个 `.sx` 文件最多 6 个模块级 `const`，第 7 个报 `module.constant`（`102`，退出 `7`）；函数内 `const` 不计入。同质表用单一 `[T; N]`，离散码用带底标量 `enum`，内存槽用 `struct` 字段，严禁靠拆文件、字面量替换、恒假分支或一次性函数绕过上限。
- **直接模块 `const`、内建 `Option`/`Result` 与 `?`（`#147`）**：模块级 `const` 直接接受编译期字面量与纯常量表达式，冗余 `comptime { <lit> }` 外壳报 `surface.constant`（`88`，退出 `7`），真正的多语句或计算型 `comptime { ... }` 保持合法。`Option<T>`（`Option.none`、`Option.some(T)`）与 `Result<T, E>`（`Result.ok(T)`、`Result.err(E)`）为零导入一等内建类型（载荷 `Copy` 则自身 `Copy`），通过后缀 `?` 贯通 `Option<T> -> Option<U>` 与同 `E` 的 `Result<T, E> -> Result<U, E>`，与 `early`、作用域退出自动析构及 `.await?` 协同，不匹配返回或错误类型报 `model.type`（退出 `7`）。
- **零参数字面量返回（`#340`）**：零参数函数仅返回字面量标量、数组、元组或记录构造时，过渡门禁报 `surface.constant`（`88`，退出 `7`）。门禁在 `tools/corpus/control/stage/` 与 `tools/corpus/model/stage/` 生效，生产过渡开关默认关闭。
- **第 0 层 I/O 货币（`#170`）**：内建字节切片与数组通过零导入 `Pull`、`Push`、`Place` 接口流转字节，同步方法统一返回 `Result<usize, Fault>`；无载荷 `Fault` 覆盖 `end`、`full`、`denied`、`busy`、`expired`、`alien`、`fault`、`unknown`，第 2 层 Lemma 在同步与异步宿主适配器上复用同一契约。
- **词法 `view`、`param <= 4` 与签名内聚（`#143`, `#171`）**：`[pub] view Name[<T>] { ... }`（`field <= 6`，`model.field`）无需 `'a` 生命周期标注即可打包词法借用（`&T`、`&var T`、`&[T]`、`&var [T]`）、标量与嵌套 `view`，支持简写、`..base`（`surface.record`）、`View : Interface` 与只读 `View : Copy {}`（含 `&var` 报 `borrow.copy`），禁止存入 `struct`、`enum`、`[V; N]`、`List<V>`、`&[V]`（`borrow.storage`）或跨 `pub dylib`，执行 NLL 来源与局部逃逸封禁（`borrow.escape`）并允许派生自参数的 `view` 返回。每个函数/例程最多 4 个参数（`module.arity`, `89`，退出 `7`）；单 `.sx` 文件内穿透 `type` 别名后含相同无序裸基础参数对 `{T1, T2}` 的函数/`bucket` 签名最多 2 个（`module.signature`, `90`，退出 `7`；`Type : Interface` 方法与 `@derive` 豁免）。
- **连续内存池与紧凑句柄（`#150`）**：`Pool<T>`（`T : Copy`，仅追加，在作用域退出/覆写/`early`/`break`/`continue`/`?`/`Fiber` 取消时 $O(1)$ 自动释放）、4 字节 `Id<T>`（`u32`）、8 字节 `Span<T>`（`(start, len)`）与 4 字节空位优化 `Option<Id<T>>`（`0xffff_ffff == none`）支撑跨原生二进制与 `pub dylib` 的无指针递归结构、DAG 与环。`pool <- expr` 自底向上后序降级嵌套子值，`switch pool[id]` 在分支变更前先复制读出，顶层 `bucket ... on pool[id]` 按标签优先读取匹配嵌套 `Id<T>` 链。非 `Copy` 元素、按值直接自递归与跨池隐式插入报 `model.pool`（`91`）；在 `pool[span]` 切片借用存活期间扩容、写入或移动 `pool` 报 `borrow.pool`（`92`，退出 `7`）。
- **净化词表、复合词拒绝与词法预算（`#154`, `#189`）**：编译器内嵌前缀编码单字英文净化词表（`lemmas/syntax/words`）。声明标识符与 `.sx` 文件名词干必须属于词表或所属封域根 `simplex.toml` 的 `terms = [...]`（最多 20 个小写领域单字，禁复合词与掩码禁用词）。既非词表词干亦非声明 `terms` 的词，若可切分为两段及以上已知词干（每段 `>= 2` 字符且至少一段 `>= 3` 字符，含 `dir`、`len`、`buf`、`idx` 等编程词干）报 `lexical.compound`（`95`，退出 `7`），不可切分未知词报 `lexical.vocabulary`（`93`，退出 `7`）。正交 AST 角色掩码对毒词、元组伪装、临时缩写、纯状态形容词、祈使变更动词、介词及标为 `bool` 的数量名词报 `lexical.role`（`96`，退出 `7`）；公开契约禁 `op`，原始整型数组禁 `data`；`apps/` 与 `lemmas/` 下永不豁免。根 `simplex.workspace/v1` 的 `terms` 为唯一词池，成员继承且不得越池声明；任一未使用词或超额/违规词在写出 `source.tar` 前报 `module.vocabulary`（`94`，退出 `7`）；单封域不同词汇量 `V` 超出 `V <= 96 + 2 * N / 5`（`5 * V <= 480 + 2 * N`）同样报 `module.vocabulary`（`94`，退出 `7`）。
- **领域建模、切片组合子与 SSA 克隆门禁（`#153`）**：带底标量 `enum Name : Scalar { variant = expr }` 强制判别值唯一且在界内（`model.backing`, `98`，退出 `7`）并提供 `.raw()` 与 `Name.from(scalar) -> Option<Name>`；`low..high` 构成 `Range<T>` 并提供 `.order(v) -> Order`（`below`/`within`/`above`）；`[pub] refine Name : Base where <pred>` 校验编译期常量（`model.refine`, `99`，退出 `7`）并提供 `Name.parse` 与 `.raw()`；`[pub] map Target : Protocol { field => spec }` 强制穷尽非侵入字段投影（`model.mapping`, `100`，退出 `7`）并提供 `mapped<T, P>()` 与 `mapping<T, P>().len()`；切片提供零堆分配 `.find`、`.any`、`.all`、`.fold`、`dest.copy(src)` 与 `==`/`!=`；`interface` 支持在 `Target : Name` 头部核验 `comptime { assert(...) }` 契约。单封域内（按最近 `simplex.toml` 定界，仅跳过已封印外部 `<home>/cache` 与 `<home>/store` 依赖）具有相同规范化 SSA 数据流图的过程例程报 `module.clone`（`101`，退出 `7`），零白名单豁免。
- **三端原生发射、零栈协程与一等 `dylib`**：驱动默认面向当前宿主直出静态 Linux x86_64 ELF、Windows x86_64 PE32+ 或 Apple Silicon Mach-O；异步计算降级为地址稳定的零栈 `Fiber<T>` 句柄；一等 `dylib` 编译发射无 `lib` 前缀的 `<16hex>.{so,dll,dylib}` 并拒绝哈希或输出碰撞。
- **`List` 自动析构、FFI 封禁与无参 `main` 宿主运行时（`#148`, `#166`）**：`List<T>` 及持有所有权的复合值在全部退出边（块自然结束、`return`、`early`、`break`/`continue`、循环回边、`?`、重赋值、丢弃临时值）确定性自动释放，条件移动使用运行期 drop-flag，绝不释放借用切片或已移出值。源码级 `extern "c"` 报 `module.extern`（`39`，退出 `7`），宿主能力按正交命名空间（`fs`、`net`、`process`、`clock`、`entropy`、`env`）导入。`main` 固定为 `() -> i64`；调用编译器识别的 `Host.*`（经 `import host` 暴露 `count`、`span`、`argument`、`open`、`read`、`write`、`close`、`finish`）或按导入赋权原语（如 `entropy.random`）的可执行体按需内嵌本地宿主运行时（Linux 直接走系统调用且零 `libc.so.6` `DT_NEEDED`；Windows PE32+ 按需分组 IAT：`KERNEL32.dll`、仅熵源引入 `bcrypt.dll`、仅网络引入 `ws2_32.dll`；Darwin 按需绑定 `libSystem` 符号），其余程序保持极简启动序列。
- **正交系统语言边界与零静默弱化**：Simplex 直接对标 C++、Rust 与 Zig，绝不吞并标记、布局、样式或其他领域专用语言（DSL）问题；全部 `.sx` 源码无豁免遵守单字词法、禁注释、`file <= 300`、`fanout <= 10` 等结构铁律。

## Non-goals

- 不解决或吞并标记、布局、样式（如视觉交互层语言）或其他专用领域语言（DSL）。
- 不依赖 LLVM、Cranelift 或外部系统链接器/SDK 后端。
- 不引入追踪式垃圾回收器（GC）或类/结构体继承层级。
- 不在 `.sx` 源码内内建白盒单测语法（`test`、`@test`）或条件编译分叉（`@cfg`）。
- 不允许源码注释、`if` 语句（严守 `only-switch`）、隐式类型转换或多词局部标识符。
- 不引入 `simplex.lock` 锁文件、模糊版本范围、远端预编译 `dylib` 制品或跨版本/跨频道隐式回退。
- 不替代域内交付、结构规范、黑盒海试或分发控制面（`Concord`、`Plumb`、`Ectropy`、`Seatrial`、`Wharf`）。

## Authorities

- [DESIGN.md](DESIGN.md)：Simplex 语言设计基线、美学法则、目标无关 LIR/`Fiber` 架构、三端二进制 ABI 契约与 S3 包分发规格。
- [README.md](README.md)：原生三端工作区安装、自举、构建与运行导览。
- [plumb.toml](plumb.toml) 与 `simplex.toml`：仓库骨架席位声明、封域身份（`ns = "simplex"`）、Wharf 三端自举发布配置（`https://releases.simplex.perish.uk`）及原生工作区/词池清单；面向使用者的托管 `SKILL.md` 位于 Depot（`https://depot.simplex.perish.uk`，经 `plumb depot skill` / `plumb depot export --kind skill` 读取消费）。
- 原生编译器活跃规划归于 [Project #13 (`Simplex · Native`)](https://github.com/orgs/PerishLab/projects/13)，冷启动归档见 [Project #12 (`Simplex · Cold-start`)](https://github.com/orgs/PerishLab/projects/12)；设计决策、标本审查、边界变更与验收统一记录于 `PerishLab/simplex` GitHub Issues 与 pull requests；本仓不携带工作流副本、静态 Skill 源或发布手记。

## Verification

日常 Linux 验证通过原生 `.sx` 驱动执行：
```sh
./simplex format --check
./simplex build --verify
./simplex build
./simplex prove
./simplex guard
./simplex guard tools/corpus/fault
./simplex seal tools/workspace/lemmas/parcel
./simplex publish tools/workspace/lemmas/parcel --home <existing-dir>
```
`./simplex build --verify` 为单遍零代码生成封域检查（目录目标如 `./simplex build lemmas/ssa` 同路径），须在并行分支合入已同步的 `main` 前跑通；`./simplex guard tools/corpus/fault` 必须以退出码 `7` 失败；同时运行 `plumb doctor .` 与 `ectropy .` 核验原生工作区骨架席位，提交须经 `plumb guard` 附带 `Plumb-Guard-Proof`。

## Exit

- **退役（Retire）**：若宿主语言配合 `Ectropy` 与 `Plumb` 能以低于长期维护专用编译器的综合成本满足 PerishLab 的结构清澈度、能力隔离及编译链接延迟要求，则按治理程序冻结并退役本封域。
- **拆分（Split）**：若 Simplex 的无 LLVM 原生机器码后端或 `dylib` ABI 底座在 `.sx` 编译之外出现独立异构消费方，则将该底座拆分为独立封域并移交对应权威与核验集。

# 0082 实施与验收记录

日期：2026-12-02。实施基线：`4ac439b8`，本地 `master`。按本轮完整 Spec 实施授权执行，保留历史原话；委托阶段不提前提交，宿主独立验收后按仓库约定本地提交；不推送、不操作远程 Issue。`external/q-e` 的既有 checkout／gitlink 差异保持原状，其他 external 源码及第 8 步科学求解未修改。

## 实现与原因

- 第 4 步默认同次 PH／插值 EPC，单独准备一次相容电子输入与原生 `a2Fsave`。该电子任务取实际 SCF 带数，网格同时容纳 SCF 和 q 网格，并覆盖配置的 NSCF 密度；不改写第 1／2 步。
- EPC 使用暂存树、显式局部到全局 q 映射和实体复制。先发布 PH 的正式 `save/`，再核对并发布完整 EPC；EPC 的适用性错误保留声子交付。分点清理不影响根目录文件。
- 旧 PH 只补缺失 EPC，恢复正式动力学矩阵、`dvscf` 和原始扰动模式；单 q 输入内部编号为 1，归集恢复全局编号。
- Tc 由串行原生 `lambda.x` 产生。μ* 从 PH 身份分离，默认三组，每组相对链接并保留独立标准文件。元素权重使用同次 PH XML 的实际质量和位移，核对 GF 逐模收缩；完全简并组还检查 GF 的迹和元素投影算符，不能只按频率配对。
- 两类图保存全部展宽及独立重绘数据，阶段重绘和移动结果重绘均不调用科学程序。原版程序的零贡献数值噪声适配保持原始文件，详情见 [研究](research.md)；不删除模式、不代算谱或 Tc、不修改原生容量。

新增逻辑按电子／归集、原生 Tc 和绘图分属三个模块，复用已有任务、复制、相对链接、发布和重绘组件；扰动编号转换共用一个函数，避免维护第二套 PH 或第 8 步求解。

## 真实 MgB₂ 验证

证据根目录：[本机忽略目录](../../local/0082-implementation/)。实际执行的是示例所指向的 `/home/mayuan/soft/dftflow-external/bin/` 制品；PW／PH 日志确认 QE 7.5、原生提交 `51fdfbd1320d31c6684b7565aa5bc99584241c7c`，没有把 external checkout 的版本当作实际运行版本。SCF 为 4×4×2，PH 为 2×2×1、2 个不可约 q、9 个模式；40／320 Ry，共同电子网格为 8×8×6，实际带数 12。保留配置 NSCF 的 6³ 声明，不执行该独立阶段。PBE 赝势、结构和 KPATH 读取原示例，所有新数据放入隔离目录。MPI 科学程序均为 12 路，OMP／MKL 为 1；`lambda.x` 串行。

| 场景 | 原生与检查结果 | 证据 |
| --- | --- | --- |
| index 新算 | 作业 207、209～211、215；正式 EPC、三组 λ、全部 10 档和两类图通过；调试失败日志保留 | `mgb2-index/` |
| coords 新算 | 作业 214、216、218～220；两个局部 `.1` 归为全局 1、2，q 星权重 1、3；原生文件独立 | `mgb2-coords/` |
| nosplit 新算 | 作业 217、221；同一 PH 调用覆盖完整网格，三组原生输出和图通过 | `mgb2-nosplit/` |
| 正式 save 缺点补算 | 删除分点目录并去掉 q=2 的 EPC；作业 223 仅 q=2 用 `trans=false`，原 PH、`dvscf` 和有效 q=1 EPC 不变 | `mgb2-recovery/verified.json` |
| 历史正式 save 恢复 | 作业 228：没有 init、分点目录或并行状态记录的历史布局，只补 q=2 EPC，不重算共同电子或 PH | `mgb2-legacy-save/verified.json` |
| 清理后独立 λ | 隔离副本删除 q 和 init 后直接运行原生 λ，两份公共表字节一致 | `mgb2-independent/verified.json` |
| μ* 增量 | 作业 225 仅增加 0.2；45 份既有 PH／EPC／原生 Tc 文件的哈希和修改时间不变 | `mgb2-index/mu-verified.json` |
| 归集失败与恢复 | 作业 226：目标目录阻塞导致复制失败，GF q 错配被拒绝；修复后恢复，PH 和有效 EPC 不变，没有重算 PH／EPC | `mgb2-io-recovery-allocated/verified.json` |
| 不相容本征基和容量 | 作业 229：GF／本征基不能配对时拒绝发布，修复后恢复；现有原生 λ 对 102 模式实际报 `wrong # or too many modes`，未扩容 | `mgb2-io-basis-recovery/verified.json`、`native-capacity/verified.json` |
| 适用性 | 作业 227：隔离的显著负频率输入被明确拒绝；PH 交付不变，随后原生 12 路 q2r 成功 | `mgb2-not-applicable/verified.json` |
| 只读重绘 | 重画原位三张 PNG，移动结果目录仍能独立出图；48 份科学／原生 Tc 文件及修改时间不变 | `redraw-verified.json` |

三个默认目录的 `elph_dir -> ../../elph_dir` 均为二级相对链接，没有 `shared/`。相同 EPC 下 `lambda.dat` 和 `alpha2F.dat` 逐字节一致，各 `lambda.out` 的 Tc 对应其输入 μ*。所有 10 档元素 λ 合计对原生直接 λ 的最大误差：index、nosplit 为 1.11×10⁻¹⁶，coords 为 2.22×10⁻¹⁶。CSV 可复算分量、百分比和原生表对应关系。

真实 PNG 已实看，SVG／PDF 保留同组数据。小网格输出仅用于原生接口和工作流验收，不构成网格、声子稳定性或 Tc 收敛结论，不选择代表展宽。

### 实际耗时与验证限制

原生 PW／PH 自报 WALL：index SCF 6.22 s、共同电子 2.04 s、两个 PH 点 35.85／70.92 s；coords 为 5.42 s、3.70 s、61.13／512.87 s；nosplit 为 1.79 s、1.25 s、PH 合计 181.61 s。记录见 `native-timings.json`，包含本轮环境和测试 I/O 竞争的实际影响，不作为性能基准。λ 的脚本耗时另见各阶段任务日志。

本机 `sacct --completion` 读取 `/var/log/slurm/job-completions.log` 被权限拒绝，未修改系统权限。完成证据采用工作流回执、保留的控制器记录、原生退出／`JOB DONE` 和输出语义核对；不虚报完整 accounting 数据。

## 回归验证

- 初始 HEAD `qe_data`：20 通过、0 失败、1 既有忽略。
- 初始 HEAD `three_stage_execution`：127 通过、100 失败、2 既有忽略，原始完整日志保留。
- 首轮完整测试在 `native_interpolation` 停止：10 通过、3 失败、1 忽略。同一测试在初始 HEAD 实际复测，失败名称和数量完全相同。当前改动先逐文件备份，复测后逐字节校验恢复，不切分支或工作树，记录见 `baseline-source-restored.json`。
- 原完整 `full-regression-final.log`：第 4 步所在 `three_stage_execution` 为 125 通过、102 失败、2 忽略，其中 100 项与初始 HEAD 完全同名；另外两项来自夹具频率格式和新增共同电子任务的断言差异。收尾保持负例与复用断言，修复后按两组真实复测，结果见下表。
- 其它失败为 `native_interpolation` 3 项、`nscf_grid_contract` 1 项、`superconductivity_plot` 2 项，均已在初始 HEAD 实际复现。保留 106 项既有失败，不称全套通过；依宿主指令未再次运行全部目标，也未重复基线源码替换。
- 基线恢复时保留 mtime 曾导致 Cargo 误用旧库缓存；该编译失败不计通过。收尾对实际修改的生产 Rust 源码更新时间后顺序复测，没有 clean 全缓存。

### 宿主收尾定向复测

源码 mtime 已更新，Cargo 按当前生产源码重建；未 clean 全缓存。以下命令按顺序执行，日志位于本机证据根目录。

| 命令目标（均带 `--locked -p epwflow`） | 通过 | 失败 | 既有忽略 | 日志 |
| --- | ---: | ---: | ---: | --- |
| `--test qe_data` | 20 | 0 | 1 | `finish-qe_data.log` |
| `--test qe_epc_0082` | 6 | 0 | 0 | `host-cache-tests.log` |
| `--test native_stage_config` | 23 | 0 | 0 | `finish-native_stage_config.log` |
| `--test three_stage_execution phonon_parallel::` | 6 | 0 | 1 | `finish-phonon_parallel.log` |
| `--test three_stage_execution phonon_import_tests::` | 5 | 0 | 0 | `finish-phonon_import.log` |
| `--lib qe_data::tc::tests::` | 2 | 0 | 0 | `finish-tc-unit.log` |

收尾共 62 项通过、0 失败、2 项既有忽略。缺失 `lambda_x` 时即使邻目录存在文件也报对应配置字段；另一个回归实际执行自定义路径的后处理进程，检查含空格 args、不继承 PH 参数且不调用 MPI launcher。夹具显式提供 λ 路径。导入负例按 XML 标签删除模式并断言删除确实发生；并行续算严格断言 PW 合计两次（SCF 与共同电子各一次），同时保留成功 q 和 collect 作业号的复用断言。

宿主独立复测 `qe_data`、`native_stage_config` 和最终 `qe_epc_0082`，合计 49 项通过、1 项既有忽略（`host-tests.log`、`host-cache-tests.log`，专项先 5 项后新增缓存回归，最终按 6 项计，不重复累计）。

真实显式路径补验发现 Tc 已判断程序改变、底层任务仍复用旧输出的问题。现按组仅撤销可安全重建的旧 λ 任务；活动／未知任务拒绝刷新，失败要求显式恢复且保留原记录。启用原生任务上下文的回归验证更换路径、参数、EPC 身份分别重新执行，不变时复用，同时验证上述三类保护。作业 231 使用最终发布命令实际执行自定义路径及含空格参数，原生 `lambda.x` 两份公共表与原结果一致；31 份 PH／EPC 等文件的哈希和修改时间不变。证据为 `mgb2-legacy-save/explicit-lambda-verified.json` 和 `host-explicit-lambda-submit.log`。

据原全量结果与上述两组成功复测，本地仍保留 106 项已在初始 HEAD 对照的既有失败。这里没有再次运行全目标，不能表述为全套测试通过。没有删除、忽略或放宽原有拒绝条件来规避失败。

实际命令：

```bash
bash scripts/build-native.sh test --locked -p epwflow --test qe_data
bash scripts/build-native.sh test --locked -p epwflow --test three_stage_execution
bash scripts/build-native.sh test --locked -p epwflow --test qe_epc_0082
bash scripts/build-native.sh test --locked -p epwflow --test native_stage_config
bash scripts/build-native.sh test --locked -p epwflow --test three_stage_execution phonon_parallel::
bash scripts/build-native.sh test --locked -p epwflow --test three_stage_execution phonon_import_tests::
bash scripts/build-native.sh test --locked -p epwflow --lib qe_data::tc::tests::
bash scripts/build-native.sh test --locked -p epwflow --test native_interpolation
bash scripts/build-native.sh test --locked -p epwflow
CARGO_BUILD_JOBS=2 bash scripts/build-native.sh test --locked -p epwflow --no-fail-fast
bash scripts/build-native.sh build --release --locked -p epwflow --bins -j 6
```

新增自动化覆盖原生文件解析／容量、μ* 配置往返、坐标映射、两个局部 `.1`、实体文件与源删除、复制失败恢复，以及已有声子图错误时仍尝试 EPC 图的公开重绘。进程替身只验证 I/O 协议，不能替代上述真实原生 MgB₂ 证据；没有删除、暂挂或弱化原有测试来掩盖失败。

## FR／SC 对照

| 项目 | 实现与真实依据 |
| --- | --- |
| FR-001 | `qe_config`／配置默认值；三种模式新算原生 `trans=true` 和 `interpolated` |
| FR-002 | `epc::complete` 与独立 Tc 身份；正式 save 缺点补算、μ* 增量 |
| FR-003 | `epc::copy_point`；coords 两份 `.1` 的全局后缀和实体文件 |
| FR-004 | 暂存复制、独立校验和目录发布；真实复制／q 错配恢复与清理后独立 λ |
| FR-005 | `tc::Settings`／串行原生调用；三组默认及 0.2 增量 |
| FR-006 | 二级相对链接和四份独立原生文件；链接与字节一致性检查 |
| FR-007 | 实际质量、本征基、GF 及简并检查；逐档原生直接和与元素分量核对 |
| FR-008 | `epc_plot`／阶段和结果目录路由；全部展宽、CSV、实看及只读重绘 |
| FR-009 | 原生容量预检、输入和结果适用性；显著虚频拒绝与后续 q2r 可用 |
| SC-001 | 三模式完整原生新算及多点 coords 映射通过 |
| SC-002 | q=2 缺点 `trans=false`、复制故障恢复、源目录删除后 λ 通过 |
| SC-003 | 三组标准输出、相对链接、公共表一致和 μ* 增量通过 |
| SC-004 | 全部展宽的元素加和、百分比、两张图和重绘通过 |
| SC-005 | 容量／基底／虚频诊断，PH 交付保留，改 μ* 不重算 PH／EPC |

## 构建与固定命令

`lambda.x` 必须由 `programs.lambda_x` 显式提供，`lambda_args` 独立传递；程序不再推导 `ph.x` 同目录路径。三阶段夹具、Ubuntu 示例与本地实测配置已统一此规则。缺失配置及自定义路径／含空格 args 的回归已执行。

构建成功后覆盖 `bin/epwflow/` 的固定入口，没有创建版本入口或旧命令备份。四个已发布文件均与本次 release 构建 SHA-256 一致，`--help` 退出 0；最终证据见 `host-final-build.log` 和 `host-final-published.json`；此前构建记录保留为调试证据。

| 命令 | SHA-256 |
| --- | --- |
| `epw_phonon` | `9a262e02bb37fdc4c7a2b9c5d60507bd479bfe69f0829a779fd0fbd12417ee47` |
| `epw_wannier` | `354ee9e6cde5e14999eaf5aa3e0bd605c6debd6647b67a3a836f2c0942798307` |
| `epw_superconductivity` | `cb54a3693cc9e3a092689c5b0e6254367942c4a0ed18d7974ddef9a9005da223` |
| `epw_clear` | `306bd2cffbb6d7eae1667a6eedb3f237fdd87aaabf432689d65bcddf91eae652` |

## 改动文件与交付边界

电子准备、投影及归集在 `epwflow/src/qe_data/epc.rs`；原生 Tc 和参数组在 `tc.rs`；图及 CSV 在 `epc_plot.rs`。既有 PH、归集、并行状态、阶段收尾、配置、程序和结果重绘入口只作必要接入。根 README、Ubuntu MgB₂ 说明、0082 产物及 Overview 按已验证事实更新。

106 项既有仓库测试失败已明确单列，不把它们写成通过。原生容量扩展、更大体系、细密网格收敛和第 8 步科学求解改造均不属于本次交付。忽略目录中的科学数据、赝势、测试证据及编译产物不纳入提交；最终 Git 提交由宿主独立验收后完成。

会话 ID：`01a234b5-bdcc-7f72-8cf9-7c57fa4ae0b5`。

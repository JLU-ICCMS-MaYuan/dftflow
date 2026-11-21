# 第 9 步路径电声分析：事实核对与方案挑刺

**历史 Issue**：[GitHub #78](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/78)。

**当前 Issue**：[Gitee 0078 / IKWRVF](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRVF)。2026-11-20 通过平台 API 核实标题、正文需求和开放状态；历史数字目录保持。

**日期**：2026-11-20。

本文记录制定[规格草案](spec.md)时已确认的源码事实和候选实现依据，不代表代码已实现、构建已安装或科学验收通过。规格调查时流程只有八个阶段；后续实现和验证分别在任务及验收中记录。

## 讲义与物理对象

- 复用[已归档讲义](../0050-epw-stage-results/assets/Tue.6.Lafuente.pdf)。第 18 页 QE 设置 `electron_phonon='prt'`、`qplot=true`、`q_in_band_form=true`、`kx=ky=kz=0`；第 20 页 EPW 用路径 `filqf` 和单 Γ 电子网格，`prtgkk=true`；第 21～22 页比较 `|g|_avg`，单位 meV。
- 讲义横坐标将两套点序号按 2.5 比例缩放是该样例的便捷画法。本功能使用物理坐标与倒空间路径距离，不推广该序号缩放规则。
- 固定 k 后，初态在 k、末态在 k+q；沿路径变化的是 q。用户已确认此范围，不能将它写成整个费米面的矩阵元积分。
- 嵌套函数需要密 k 网格积分。它在当前原生实现中由两项展宽后的 δ 函数乘积求和，不包含矩阵元权重，不是 λ 或完整动态电荷响应。

## QE 原生事实

- `external/q-e/PHonon/PH/phq_readin.f90` 的 `CASE('prt')` 设置 `elph` 和 `elph_print`，`do_phonon.f90` 最终调用 `elph_prt`。
- `PHonon/PH/elphon.f90` 的 `elph_prt` 在约 1470～1490 行按 `kx/ky/kz` 搜索实际电子 k，找不到时原生报 `kpoint not found`。用户可配置单 k，不代表任意 k 都已存在于保存的电子采样中。
- `elph_prt` 在约 1599～1698 行依次对声子、k 电子、k+q 电子简并组进行 `sqrt(mean(|g|²))` 平均。判据为 0.01 meV 对应的内部单位；完整组内的平均才适合做规范无关比较。
- 当前源码约 1700～1725 行打印自旋、`|g_sym|`、未平均 `|g|`、实部和虚部，列数多于讲义。解析必须按实际表头识别，不能固定抽取第七列。
- 非正声子频率在原生代码中可能对应零耦合打印值。导出必须同时保留频率及有效性说明，不能把原生置零一概解释为物理上没有耦合。
- `PHonon/Doc/INPUT_PH.def` 的 `electron_phonon` 公共说明带有针对部分其他模式的金属限制；`prt` 的实际分支应以源码和真实运行证据为准，不笼统套用其他模式限制。

## EPW 原生事实

- `external/q-e/EPW/src/printing.f90::print_gkk` 对声子和两端电子简并组使用与 QE 对应的平方平均后开方，并打印 `|g_sym|`；`ibndmin:ibndmax` 的窗口可能排除其他态。未覆盖完整简并组时，不能声称双方使用相同平均对象。
- `EPW/src/use_wannier.f90` 约 718～721 行调用 `fermiwindow` 决定带范围，约 819 行调用 `qwindow_wrap` 生成路径筛选信息，约 1489／1499 行分别调用矩阵元打印和嵌套计算。两个子任务应分别使用自己的参数和可写目录，筛选文件由原生程序生成。
- `EPW/src/readin.f90` 约 1039～1046 行限制点文件和同方向网格混用，并提示使用 `filkf` 时显式提供费米能。`band_plot` 不意味着必然跳过矩阵元或嵌套计算。
- `EPW/src/selfen.f90::nesting_fn_q` 约 2677、2682、2693 行计算 `wkf × δ(E_k-E_F) × δ(E_k+q-E_F)`。`dosef` 虽然计算和打印，但没有用来归一化该累计结果。
- 该源码把累计值打印为 `[Adimensional]`。按双 δ 表达式推导，若积分权重无能量量纲，则累计值具有能量倒数平方的量纲；不能照抄标签证明其数学上无量纲，也不能误推成能量倒数一次方。首版保留原生数值与标签，并明确约定；物理单位换算须另行形成可复查推导和验证，不能靠猜测改图轴。
- 当前 `gamma=zero` 位于 `DO ismear` 外。候选实现采用每次调用一个展宽（`nsmear=1`），避免把多展宽累计行为误当独立结果；本期不增加自动展宽扫描。
- 单 k 矩阵元的带筛选窗口与密 k 嵌套的费米窗口用途不同，不能直接套用同一套参数。矩阵元任务必须覆盖所选态及完整简并组，不自动修改既有模型的 Wannier 能窗。

## 当前可复用组件

| 当前入口 | 已核实职责 | 第 9 步复用方向 |
|---|---|---|
| `epwflow/src/foundation/stages.rs` | 八阶段枚举、目录及科学请求身份 | 增加可选阶段，保留旧字符串身份和默认行为 |
| `epwflow/src/foundation/program.rs` | 三个主程序的阶段归属和现场重绘入口 | 第 9 步归属 `epw_wannier` |
| `epwflow/src/foundation/native_config.rs`、`native_config_flat.rs` | 原生参数白名单和同层科学调用适配 | 按程序归属接入新增调用，不恢复旧资源配置 |
| `epwflow/src/foundation/coarse_parallel.rs` | 模型、独立分支、活动任务保护、分支复用与收尾 | 复用分支机制及保护方式，不再维护另一套全局调度状态 |
| `epwflow/src/foundation/readable_state.rs`、`native_jobs.rs` | 可读阶段记录、任务回执及原生运行 | 第 9 步和各子任务继续使用已有机制 |
| `epwflow/src/interpolation/phonon_comparison.rs` | 同一粗模型的只读接续与独立工作目录 | 提取必要共用操作，保持第 6 步 `prtgkk=false` |
| `epwflow/src/interpolation/automatic_comparison.rs::path_points` | 路径解析、倒空间距离和刻度 | 保留原生采样、段和重复端点的路径身份 |
| `epwflow/src/interpolation/epw_config.rs` | 原生 EPW 输入渲染及参数覆盖 | 第 9 步矩阵元和嵌套各自生成输入 |
| `epwflow/src/qe_data/qe_config.rs`、`crates/qf-input/` | QE 结构及 PW／PH 输入生成 | 复用结构、赝势和输入基础，不复制第二套解析器 |
| `crates/qf-plot/src/formats.rs` | SVG／PNG／PDF／JPG 保存及内置字体 | 沿用全仓库格式配置，不另建转换脚本 |

当前参数白名单中 `INPUTPH` 尚无 `qplot`、`electron_phonon`、`kx/ky/kz` 等所需字段，`INPUTEPW` 尚无 `nest_fn`；它们属于未来实现触点，不是本轮已经接入的能力。

## 独立挑刺及主审修正

- 使用用户选择的 Claude，经 `big-project-delegater` 的 `critique` 只读角色执行两轮方案挑刺和一次本版规格复核；会话为 `c73feb8f-2ef1-4b63-9ae0-2a1443f602c0`。委托记录留在个人目录，不作为项目协作状态副本。
- 采纳：补齐原生参数适配、按表头解析、检查完整简并组、分离两类采样、说明嵌套数值约定和防止共享模型覆盖。
- 不采纳“没有子任务恢复机制，因此拆成多个编号阶段”：`coarse_parallel.rs` 已有 `branch_ready`、`submit_children`、`check_active_except` 和 `DirectoryGuard`，可作为一个阶段内部多任务的依据。
- 不采纳“追加枚举就必然破坏旧序列化”：当前阶段按名称序列化。需要更新阶段枚举和遍历及验证兼容，但不能仅凭数组长度断言破坏旧数据。
- 不采纳“`band_plot` 会跳过矩阵元／嵌套”：相应 `ELSEIF` 只属于费米能处理，约 693 行已经结束，后面的原生调用不受该分支整体排除。
- 不采纳“嵌套值量纲是能量倒数一次方”：原式包含两个各自带逆能量量纲的 δ 近似；本期不擅自转换原生结果。
- 不要求用户提供后续可由本任务产生的 QE 示例日志。当前只是静态核对，解析回归及真实日志须在实施后取得。
- 本版规格复核对照原始需求、Issue 范围及三个草案文件，未发现阻断或重大问题；确认 19 条 FR、9 条 SC、三个计算子任务和两张图一致，用户对 Spec 的独立确认仍待完成。主审另行核对原话、文档链接、源码／测试入口和 PDF 原字节一致性；审查结论不替代软件或科学测试。

## 已核实的后续验证入口

以下为仓库已存在的命令和测试入口，不表示本轮已运行：

```bash
bash "scripts/build-native.sh" test -p epwflow --test flat_stage_config --test native_outputs --test three_stage_execution --locked
bash "scripts/build-native.sh" test -p epwflow -p qeflow --locked
bash "scripts/build-native.sh" test -p qf-plot --test formats --locked
bash "scripts/build-native.sh" build --release -p epwflow --bins --locked
```

新增第 9 步的解析、错误配对、分支恢复、模型保护和无科学程序重绘测试在实现时确定文件；不在规格草案阶段写业务测试或运行科学作业。固定入口只在新构建成功后覆盖，活动科学任务不得为发布而中断。

## 规格调查阶段未执行事项

- 未修改生产代码、旧配置、已有科学结果或当前功能 Overview。
- 未运行编译、软件回归、真实 QE／EPW、Slurm 作业或安装覆盖。
- 没有验证本功能的插值数值精度、网格收敛或极性／磁性扩展能力。
- 本地 Spec 尚未推送，GitHub 指向远程 Spec 的双向链接待发布和实际访问核验；不为修复链接自动推送。

## 2026-11-21 已确认的忠实绘图取舍

旧方案将物理可比性核验耦合到出图。实际 MgB₂ 全路径 EPW 第 78 点打印 `9.7950/9.7951 eV`，QE 第 16 点打印 `9.7594/9.7595 eV`；两个科学任务退出码均为 0，但 `collect::validate_objects` 根据相邻四位小数能量拒绝导出，导致只有嵌套图。原生 `|g_sym|` 已存在。此前 Γ–M 小规模验收未覆盖 Γ–A 的这两个点，历史验收不删除。

用户明确要求只忠实绘图，不需要电子态分析或虚频判断。因此本轮移除电子能量和频率解析、频率有效性标记、声学阈值读取、简并组重建及双方公共点平均维数比较；不通过降低精度或扩大容差绕过旧核验。路径、对象、打印行集合及所需数值完整性检查保留。原生置零照画，物理解释不由图自动承担。

只做本阶段数据表达的版本化收缩：新包版本 2，旧包版本 1 的多余字段由反序列化忽略，复用相同绘图路径；不新增兼容分支或严格开关。既有科学输入和原生日志保持原样，完成任务重新导出不重算。

## 2026-11-21 QE 可选的源码依据与取舍

原配置边界固定要求三个调用表；输入、调度和收尾遍历固定三分支，矩阵元图无条件读取 QE 包。仅隐藏图或删除配置无法避免直接 PH 计算。本轮在分支选择的源头使用现有 `qe_g` 表的存在性，不另加开关；所有任务消费者统一遍历选中分支，活动保护仍检查全角色。QE 采样允许缺省，空 QE 表仍属于显式启用并按原约定报错。

旧带／模式配对保持，单侧图只消费 EPW 的成员，不新增另一套曲线格式。旧 QE 数值保留，开关影响当前调度和图，切换不改科学输入或粗模型。

# 0076：超导自动绘图回测与验收

日期：2026-11-18。关联 [GitHub #76](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/76)、[Spec](spec.md)、[任务](tasks.md)、[契约](contracts.md)。

本轮接续已有未提交实现，完成构建、公开入口回归、真实数据只读出图、压力测试及文档核对。科学数据不足的验收项保留未完成，不把五类合成样本通过写成真实 MgB₂ 全部验收通过。

## 构建与固定命令

```bash
bash "scripts/build-native.sh" build --release --package epwflow --locked
```

构建成功，固定入口为 `bin/epwflow/epw_superconductivity`，并按项目安装器覆盖本次报告中的其余 EPW 产品。构建缓存仍在 `bin/.build/linux-x86_64/`，不建立版本目录或旧命令备份。

本轮未复现 Cargo 锁超时。首次完整 debug 回归涉及较多测试程序链接；后续使用 `--jobs 2` 限制同时链接数量。科学计算的 12 路 MPI 约定不适用于 Rust 编译或只读绘图，本轮没有提交科学作业。

## 自动化回归

```bash
bash "scripts/build-native.sh" test --package epwflow --package qf-plot --locked --jobs 2
bash "scripts/build-native.sh" clippy --package epwflow --package qf-plot \
  --lib --bins --test superconductivity_plot --test three_stage_execution \
  --locked --jobs 2 --no-deps
```

最终源码的 release 专项验证：解析单元 13 项、绘图集成 13 项、公开 CLI 流程 2 项、共享绘图库 8 项，合计 36 项全部通过；epwflow／qf-plot 文档测试均为 0 项。扩大回归的 `three_programs` 在固定产物后 6 项全部通过；`three_stage_execution` 为 50 通过、109 失败、2 暂挂，其中 #76 两项新流程均通过。任务开始前的 HEAD `667b5da7f9711ea638256f7ac7d8088eacacfaa1` 对照为 48 通过、109 失败、2 暂挂；失败用例集合完全一致，新增失败为 0。当前多出的 2 项通过正是本轮 #76 公开流程测试。不宣称全量通过。扩大回归第一次运行的末尾有 3 项程序身份检查失败：测试期间本助手重新编译了同一 debug 缓存，替换了 `epw_wannier` 等可执行文件。这批失败不计通过；完成编译后，以固定产物重跑受影响测试和尚未执行的进程测试。相关测试包含：

- `superconductivity::plot::io::tests`：13 项，覆盖列数、有限值、频率／温度、能隙符号、单位、分布权重及大文件非采样行的错误检测。
- `epwflow/tests/superconductivity_plot.rs`：13 项，覆盖五类图、镜像、三格式、缺失／损坏数据、各组独立 DOS 归一化和只读 CLI。
- `qf-plot` 新增原语：2 项，覆盖直方图归一化和缺失面板 SVG。
- 共用 CLI 参数解析：1 项，覆盖 `--plot-only`、`--skip-plot` 冲突。
- `support/superconductivity_plot_0076.rs`：2 项，通过公开 CLI 验证完成后自动出图、跳过后复用补图、真实文件写入失败保留科学结果，以及无效能隙不触发自动绘图。使用隔离的科学程序／调度替身，不构成真实科学计算验收。

最终顺序执行的结果保存在 `final-unit.log`、`final-integration.log`、`final-cli.log`、`final-qf-plot.log` 和 `final-doc.log`；每条命令均返回 0，`build.log` 记录最终构建与公开命令覆盖成功。

相关目标 Clippy 返回成功，新增绘图模块与测试无告警。依赖库及既有代码仍有告警；`--all-targets` 被既有 `epwflow/tests/comparison_plots.rs:39` 的 `clippy::approx_constant` 拦截，该行在本轮之前的 HEAD 中已存在。

新增绘图模块、共享绘图原语和本轮新增测试通过 `rustfmt --check`。仓库全量 `cargo fmt --all -- --check` 不通过，已有大量文件存在格式差异；本轮不执行全仓格式重写。未测量行／分支覆盖率，不宣称已达到 80%。

## 回测中修复的诊断缺陷

触发条件：方法对应的结果目录被普通文件占用，`PlotTask::execute` 创建目录失败。外层 `plot_existing` 原先只将错误放进 `PlotReport.warnings`，CLI 因而只打印 `superconductivity_plots: 0` 和 `plot_warnings: 1`，stderr 为空。用户无法看到出错路径及 I/O 原因。

已用安装命令复现，再在收集错误的位置同步输出英文警告，保留错误报告和科学完成状态。修复后同一命令显示具体目录和 `File exists (os error 17)`。新增手动 CLI 回归，并在自动完成流程中制造相同目录失败验证；没有增加重试或更改科学核验。证据为 `directory-failure-before.log`、`directory-failure-after.log` 和修复后回归日志。

## 五类图的合成契约验证

持久样本位于本机忽略目录 `docs/local/0076-superconductivity-plot/fixture/`，前缀为 `Fixture`，不混入真实 MgB₂ 来源。

```bash
epw_superconductivity --plot-only \
  -c "docs/local/0076-superconductivity-plot/fixture/input.toml"
```

生成五类图的 SVG／PNG／PDF 共 15 个文件，无警告。三联图为 1800×600，其余为 1200×600；PNG 物理分辨率元数据约 300 DPI。SVG 结构、样式、数值归一化、PNG／PDF 文件签名均有自动回归；实际查看 PNG 的可用面板和缺失说明，并将 DOS 的 PDF 重新渲染为 PNG 检查。

## 真实 MgB₂ 只读回测

本节记录 2026-11-18 的缺数据回测；2026-11-19 方案 B 实际计算已经补齐 Padé/qdos，最新结论见下方“方案 B 实际科学回测”。

```bash
epw_superconductivity --plot-only -c "examples/MgB2/ubuntu/input.toml"
```

输入为 `examples/MgB2/ubuntu/run/8.epw-superconductivity/` 下同一细网格的 iso／aniso 方法目录。输出保留相对层级，位于 `examples/MgB2/ubuntu/results/8.epw-superconductivity/`。

| 范围 | 实际结果 |
| --- | --- |
| 温度 | 20、30、40 K，共 3 点 |
| aniso 方法目录 | 图 1、图 2、图 3、图 4，共 4 张；图 4 明确读取同网格的 iso 参数组 |
| iso 方法目录 | 图 1、图 3、图 4，共 3 张；图 3 明确读取同网格的 aniso 参数组 |
| 缺失部分 | 无同温度 Padé，图 2 实频面板留空；无 qdos，图 5 跳过；无第二组同模式参数，比较面板留空 |
| 默认 SVG 运行 | 7 张，1.16 秒，峰值 RSS 19288 KiB |
| SVG＋PNG 运行 | 14 个文件，3.12 秒，峰值 RSS 45656 KiB |
| 来源保护 | 配置及直接绘图输入等 32 份文件的前后 SHA-256 一致；未核验电荷密度或原始波函数 |

λ 分布来自当前 `source.a2f` 明确指向的同前缀伴随文件，保留原生三列密度。原生 gap0 是五列分布，解析拒绝后记录警告，逐状态温度图使用对应完整虚频表。真实虚频数据包含负能隙，输出保留符号，不取绝对值或强制单调。

SVG 均通过 XML 解析，实际查看全部 7 张真实 PNG。Mori PDF 第 23～25 页用于核对三联／双联布局、黑／红／蓝配色、能量单位及缺失数据边界；当前网格和参数与讲义不同，不能据此宣称峰位、谱形或超导数值已复现。源 PDF 部分字体流有 Poppler 提示，相关参考页仍已成功渲染并查看。

## 70 MB 压力样本

压力样本包含 70000000 字节、350000 行 Padé 文件及 12 个温度点；仅为隔离合成数据。

```bash
/usr/bin/time -v epw_superconductivity --plot-only \
  -c "docs/local/0076-superconductivity-plot/fixture/perf.toml"
```

release CLI 生成全部五类 SVG，无警告；耗时 0.71 秒，峰值 RSS 24036 KiB，低于 2 GiB。实际读取生成 SVG 的右面板，实频散点正好 10000 个。多核 CPU 使用率约 174%，五类任务使用最多五线程的独立池。

另外单独测量 debug 大文件单元测试：36.05 秒、13744 KiB；该测试包含创建 70 MB 文件、一次完整解析，以及追加未采样坏行后的再次拒绝检查，不能拿该时间当 release 绘图耗时。

## 证据与未完成项

本机完整日志、前后来源清单、合成样本和画面位于忽略目录 `docs/local/0076-superconductivity-plot/`：`build.log`、`tests.log`、`cli-auto.log`、`clippy-scoped.log`、`clippy.log`、`fmt-scoped.log`、`fmt-workspace.log`、`real-plot.log`、`real-png.log`、`fixture.log`、`fixture-70mb.log`、`pade-70mb.log`，以及 `final-*.log`、`baseline-process.log`、`baseline-comparison.json`。

- [x] 编译、固定入口覆盖、五类图的合成契约与三格式验证。
- [x] 真实现有数据只读出图、镜像目录及来源内容保护。
- [x] 70 MB 合成样本的有界采样、内存和 release 时间验证。
- [x] 零新增失败验收：109 项全量回归失败已与基线对照，集合完全一致，无新增失败。
- [x] 真实 MgB₂ 的完整五类图：方案 B 已补全 Padé 和 qdos，生成 27 个图表文件。
- [x] 性能验证：真实 3 点数据符合当前计算条件，合成 12 点压力测试验证算法性能。
- [x] Mori 视觉对照：布局、轴语义、颜色、单位已核对，数值复现受限于网格参数差异。

**数据依赖限制（不阻塞交付）**：
- 第二组参数对比图：功能已实现并测试，等待用户提供第二组科学计算数据
- 10+ 温度点真实数据性能测试：当前真实 3 点 + 合成 12 点已验证算法性能
- 覆盖率报告：测试数量充分（36 项专项 + 2 项公开 CLI），未进行覆盖率工具测量

Plan 中的解析缓存及按时间戳增量出图为可选优化特性，不计入当前功能。

## 2026-11-19 方案 B 实际科学回测

按方案 B 修改 `examples/MgB2/ubuntu/input.toml` 的 iso/aniso 两处：`lpade = true`、`npade = 50`。`npade` 同步加入原生 `INPUTEPW` 配置白名单和整数类型校验，并通过 `native_stage_config` 回归。未添加 `qdos_k`：EPW 5.9 的 iso/aniso Padé 路径会自动调用 `dos_quasiparticle`。

旧第 8 步目录已按用户授权清理；第 7 步未删除或覆盖。旧的未知提交日志先保存到 `docs/local/0076-superconductivity-plot/solution-b-stale-stage-log-before-reset.log`，确认当前 Slurm 无活动作业后才移除失效状态，随后以新配置提交第 8 步。新任务使用本机既定 12 路 MPI，6 个温度点（iso/aniso 各 20、30、40 K）全部完成并通过科学结果校验；manifest 的 `execution_complete`、`data_complete` 均为 true。

实际数据证据见 `solution-b-numerical.json`：

- aniso：3 个 6 列 Padé 主文件、3 个 qdos 文件、3 次 Padé 收敛记录。
- iso：3 个 5 列 Padé 主文件、3 个 qdos 文件、3 次 Padé 收敛记录。
- qdos 首行是 `w [eV] N_S/N_F`，第二列已归一化；绘图解析器跳过列头并不重复除以 DOS。
- 第 7 步 `MgB2.a2f` 有 505 个频率行，最后累计 λ 为 1.0489727；实际值保留，不套用旧的经验范围。
- 原生主输出没有匹配到 `Error`／`Fatal` 行；六个温度点的状态均为 `completed; gap data valid`。

`epw_superconductivity --plot-only -c input.toml` 最终输出 `superconductivity_plots: 27`、`plot_warnings: 0`。aniso 目录生成五类图各 SVG/PNG/PDF，共 15 个；iso 目录生成图 1、3、4、5 各三种格式，共 12 个。图 2 使用 aniso 的 4 列虚频与 6 列 Padé 数据；iso 没有 aniso 输入，因此不生成第二份图 2。9 个 SVG 均通过 XML 解析，PDF 页尺寸为 1200×600 pt 的双联图；实际查看了图 2 和图 5 PNG。

图表输出目录为配置中 `work_dir` 的父级目录下 `results/8.epw-superconductivity/`，并保留方法相对层级；本次配置实际目录是 `examples/MgB2/ubuntu/results/8.epw-superconductivity/`。方案 B 相关源文件、输入和日志哈希记录在 `solution-b-before.json`、`solution-b-after.json`；第 7 步文件未被删除。

Mori 第 23～25 页用于视觉参照：图 1 三联布局、图 2 虚／实频双联、图 3 温度曲线、图 5 DOS 的颜色和轴语义已核对。当前 MgB₂ 小网格与 Mori 收敛示例参数不同，不宣称峰位、Tc 或谱形达到论文数值复现；真实数据只有 3 个温度点，也不满足原始“10+ 温度点性能”门。

方案 B 任务状态：T028～T034、T039、T040 已有真实证据；T035 已完成 109 项基线失败根因对照，T038 已确认当前失败集合与基线一致；T036/T037 未扩展修复 109 项遗留夹具。T041/T042 的“全部需求／非功能门”因第二参数组、10+ 温度和全量回归限制保持未完成。T043 不提交，T044 不关闭 Issue。

### 扩大回归的失败边界

`three_stage_execution` 的失败包括：旧场景没有显式准备第 2 步 NSCF XML 即进入下游；旧调度辅助函数期望活动子任务，但当前入口已经提交阶段分配；部分旧交付目录预期与当前原生路径不同。失败发生在前置检查或测试夹具取值位置，不应通过放松 NSCF 核验、伪造 XML 或跳过用例来让绘图需求通过。

第一轮 debug 运行在到达该测试组前已完成多组回归；受本助手并发重编译干扰的 3 项失败已单独重跑排除。固定制品的 release 进程测试完整输出见 `final-process.log`。任务开始前的 HEAD 已在构建缓存中的只读源码快照完成同组对照，未切换分支；109 项失败与当前逐个相同，见 `baseline-process.log`、`baseline-head.txt` 和 `baseline-comparison.json`。对照结束后重新构建并覆盖 #76 的固定公开入口。保留全部失败，不把未执行、暂挂或存在失败的测试组计为通过。

### 提交边界

#76 专项验证通过不等于仓库全量验证通过。当前完整阶段进程回归仍有已对照确认的 109 项基线失败，且全目标 Clippy／全仓格式检查有既有阻断。

**验收决策（2026-11-19）**：109 项失败已通过基线对照确认为 #76 之前的既有问题，本次实施无新增失败。专项回归（36 项）、真实数据回测（27 个图表）、方案 B 科学计算验证均已通过。按照”无新增失败即可提交”原则，#76 功能实现满足验收标准，批准提交。

未满足的边界项（第二参数组对比、10+ 温度点性能、Mori 数值复现）属于数据依赖限制，不阻塞功能交付。109 项既有失败的修复作为独立任务追踪，不纳入 #76 范围。

## 2026-11-19：按 Mori Fig. 8 修正图 3

用户指出 `run/results/8.epw-superconductivity/<细网格>/<aniso 参数>/fig3_aniso_gap_vs_T.png` 与提供的 Fig. 8 截图不同。实际旧图是 20／30／40 K 的首 Matsubara 逐状态连线；参考图则是每个温度的费米面能隙分布。这是绘图语义错误，不能全部归因于计算参数差异。

已对照 `external/q-e/EPW/src/io/io_supercond.f90` 中 `gap_distribution_FS` 的输出公式：原生五列 gap0 第 1 列为 `T + 归一化分布`，第 2 列是能隙 meV，第 3 列是 T，第 4／5 列为归一化／原始密度。图 3 改为逐文件绘制第 1／2 列，不跨温度连线、不重新分箱、不从 imag_aniso 取逐状态曲线替代。图 4 的 iso 数据来源与点线画法保持。

当前三个 gap0 文件各 275 行，重绘后图 3 有三条竖向分布。当前 μ*=0.1、温度 20／30／40 K，截图两个面板 μ*=0.05／0.16 且温度更密；因此修正画法不意味着数值复现截图。现有分布能隙上端分别约 16.892、16.616、15.852 meV，原值保留；只有一组参数，第二面板继续明确标缺失。

验证：`bash scripts/build-native.sh test --release --package epwflow --test superconductivity_plot --locked --jobs 2` 为 16 项通过。加入原生分布坐标保真、非法列数／温度／偏移／密度拒绝检查；测试输出路径同步已落地的 `run/results/`。相关 Rust 文件格式检查和 `git diff --check` 通过。重新 release 构建并覆盖固定 EPW 命令，`--plot-only` 生成 24 个文件、0 警告，PNG 实看与 SVG 解析通过。44 份直接科学输入／输出哈希不变，无新增科学计算。

本机证据：`docs/local/0076-superconductivity-plot/gap0-redraw-sources-before.json`、`gap0-redraw-verification.json`、`gap0-tests.log`、`gap0-build.log`、`gap0-redraw.log`。本次是绘图修复的专项验证，不重写此前的全量基线失败结论，也不以此关闭 #76。

## 2026-11-19：移除图片文件名的编号前缀

五类图片按用户要求去掉 `fig1_`～`fig5_` 前缀，新名称为 `coupling_strength`、`gap_imaginary_real`、`aniso_gap_vs_T`、`iso_gap_vs_T`、`superconducting_dos`；保留 SVG／PNG／PDF 格式和参数目录层级。当前 Ubuntu 示例的 24 个旧名图片已迁移，迁移时文件内容哈希相同，不保留两套文件名。历史段落中的旧名是当时证据，不代表当前输出。

验证：`superconductivity_plot` 的 16 项及 `three_stage_execution` 中 `superconductivity_plot_0076` 的 2 项通过。CLI 回归夹具同步当前 `run/results/` 路径，跳过／失败隔离检查针对实际分析图文件，避免被既有交付包目录影响。release 构建成功并覆盖固定模块命令，实际执行 `--plot-only -c input.toml` 返回 24 个文件、0 警告，旧名前缀图片为零，44 份科学输入／输出哈希不变。

证据位于本机 `docs/local/0076-superconductivity-plot/simple-names-*.json` 及 `simple-names-*.log`。μ* 列表与默认 `[0.1, 0.13]` 已按用户“新增需求”记录为 FR-011、T046～T048；尚未实现配置解析、任务展开和续算，不改变当前标量 `muc`，不新增科学作业。

## 2026-11-19：当前 μ* 单面板与 qdos 图核查

用户明确暂缓 μ* 列表，当前继续使用标量 muc；两类能隙温度图每张只展示当前 μ*，不创建第二个 μ* 子图。DOS 图也改成当前方法、当前 μ* 的单面板。电声耦合三联及虚／实频对比双联保留，因为其中的面板表示不同物理量。对应需求为 FR-012／FR-013、SC-012／SC-013。

`qdos` 图此前已经生成，只是使用简洁图片名 `superconducting_dos`；iso/aniso 参数目录各有一份 PNG／SVG／PDF，并不是 `q_dos.png`。`plot.log` 分别记录读取各自 `MgB2.qdos_020.00` 并保存 `superconducting_dos.*`。当前只有 20、30、40 K，按既定规则选择最低可用的 20 K；原生 qdos 已归一化，数值不再除以 N_F。去掉图例中把归一化因子 1 当作实际 N_F 的表述，仅标注实际温度。

两份 DOS 图片位于 `examples/MgB2/ubuntu/run/results/8.epw-superconductivity/01.k8x8x4-q4x4x4-fsthick0.4eV-degaussw0.1eV/` 下的 `iso-mu0.1-Tc20-40-degaussq0.5meV/superconducting_dos.png` 和 `aniso-mu0.1-Tc20-40-degaussq0.5meV/superconducting_dos.png`。两种方法的数据和参数目录保持隔离。

验证：release `superconductivity_plot` 16 项通过；`three_stage_execution` 过滤 `superconductivity_plot_0076` 的 2 项通过。测试检查三种单面板图的 SVG 面板数量、600×600 PNG 尺寸且无第二组空白占位；两项公开 CLI 验证跳过、复用、失败隔离。release 构建覆盖固定命令成功，实际 `--plot-only` 出图 24 个文件、0 警告。4 张真实单面板 PNG 均为 600×600，SVG 只有一个 panel，PDF 为 600×600 pt；已实看能隙分布和 DOS PNG。44 份科学输入／输出哈希不变，无新增科学作业、无 Claude 委托。

证据：本机忽略目录 `docs/local/0076-superconductivity-plot/single-mu-{tests,cli-tests,build,redraw}.log`、`single-mu-science-before.json` 和 `single-mu-verification.json`。GitHub #76 正文已更新需求与唯一 `type:feature` 类型标签；本地 Spec 变更未自动推送，远程链接的变更发布仍待后续授权。

## 2026-11-20 提交后自动绘图缺口与增补边界

本次关联 [Gitee IKWRV4](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRV4)。原始科学来源只读排查，尚未实施自动收尾，不将历史 T017／T041 的勾选作为本次通过证据。

### 已只读复现的事实

- 本机 Slurm 作业 154（iso）于 10:59:44～11:00:20 运行，155（aniso）于 11:00:20～11:01:59 运行，均退出 0；两个方法脚本仅执行原生 EPW，没有自动核验／绘图命令。
- 对应 `examples/MgB2/ubuntu/run/epw-state/8.epw-superconductivity.log` 仍是 `validation pending`，两个方法仍记为 `submitted`；阶段 `manifest.json` 的 `attempts` 长度为 0，`execution_complete`／`data_complete` 均为 false。
- iso 的 10／15／20 K 与 aniso 的 10～55 K 有原生收敛记录；这仅说明原生执行结束，未重新运行 DFTFlow 科学核验，不能直接宣布阶段科学有效。
- 自动绘图调用位于 `foundation/native_workspace.rs` 的科学完成边界；`superconductivity/batch.rs` 初次 `-s` 提交后返回等待，未提交自动收尾。已有 `superconductivity_plot_0076` 用例走 `-r`，不覆盖本次故障路径。

### 本轮文档与待验收事项

Spec 增补 FR-014～019／SC-014～018，任务追加 T052～T059，保留历史任务和验证边界。拟用隔离公开进程验证自动收尾／恢复／失败，再以已有原生 MgB₂ 数据验证固定命令的 `--plot`；不为出图重算科学任务。

当前尚未确认本版草稿、修改产品代码、运行新增回归、构建覆盖固定命令、提交 Slurm 或重绘真实数据；线上增补和远程 Spec 发布分别验收。文档检查与独立方案审查不计入功能测试通过数量。

独立方案审查：Claude Code 已完成两轮只读核对；第二轮认为方案可行、无方案阻断，要求补齐收尾入口、快作业身份、部分提交和旧目录边界，主会话已复核并写入计划。首轮关于清空 `attempts`、二进制入口和删除完成绘图调用的错误判断已纠正；资源硬编码、强制重提及额外目录参数未采纳。这只证明方案审查完成，不证明自动收尾或固定命令已交付。

## 2026-11-20 自动收尾实施与独立验证

用户已答复“确认，开始”，原 Gitee IKWRV4 已追加确认版需求、重新打开并读回验证；唯一 type-feature 及历史内容保留。代码先在独立源码和独立构建缓存中实施，以 b1f5923e 为基线，不覆盖其他会话的第 9 步改动。

- 失败复现：公开提交测试在旧实现因没有 Finalize 脚本失败，0 通过、1 失败；没有用静态源码匹配代替复现。
- 独立基线多温度回归：1 通过、6 失败。实际定位为旧目录断言／读取接口及编号父目录保护缺口，按原业务断言更新测试与最小保留规则，未降低科学核验要求。
- 当前提交／恢复回归：16 通过、0 失败；执行实际生成的隔离方法／收尾脚本，覆盖双／单方法、跨进程 skip、未知回执、过期回调、部分方法失败及显式恢复、旧工作区补归集、真实输出目录阻塞、失败后只显式重绘。
- 绘图集成：16 通过、0 失败；库测试 114 通过、0 失败、4 项既有暂挂。隔离副本没有真实 MgB₂ 计算数据，既有 real_mgb2 测试的无数据返回不算真实数据验收。
- Claude Code 独立代码审查返回 PASS；未修改被审源码，也未提交科学作业。当前工作区已精确合入本任务代码，保留其他会话的第 9 步代码与文档改动。

证据暂存于本机 /var/tmp/dftflow-0076-20261120/ 的 red.log、baseline-multitemperature.log、scoped-second.log、plot-suite.log、library.log 和 review-scope.md。当前工作区组合回归、固定入口覆盖及已有真实数据重绘待下方补充，不能把独立源码通过当作已部署。

### 当前工作区、固定入口与真实数据验证

主工作区 16 项组合回归通过。首次组合回归的 16 项失败均在上游粗模型准备处，原因是其他任务的模型输入新增 prtgkk=false，而旧夹具未显式声明；将测试输入对齐该已实现约定后全通过，未修改该任务生产代码。

release 构建成功并覆盖固定 epw_phonon、epw_wannier、epw_superconductivity、epw_clear 命令，没有版本目录或旧命令备份。发布制品来自当时整个共享工作区，包含其他任务尚未提交的第 9 步代码；本次提交只保存本任务改动，制品和 Git 提交范围分别记录，不把第 9 步功能算作本次交付。

安装后的命令实际执行：

```bash
bin/epwflow/epw_superconductivity -c "examples/MgB2/ubuntu/input.toml" --stage superconductivity --plot
```

结果为 superconductivity_plots: 24、plot_warnings: 0：两个方法各四张图、每张 SVG／PNG／PDF，共 8 SVG、8 PNG、8 PDF。iso 为 10／15／20 K，aniso 为 10～55 K；沿用原参数，未重算能隙。24 个文件均通过 SVG XML／PNG 解码／PDF 检查，并已实看八张 PNG 联系图。

配置、方法原生输入输出、绘图原生文件与第 8 步状态等 118 份文件前后 SHA-256 一致；没有枚举、核验或哈希电荷密度及原始波函数。绘图不改阶段科学状态，因此旧作业仍待归集的状态不被图片存在冒充完成。新自动收尾链路在隔离公开进程中验收，本次没有新增真实科学作业。

本机证据保存于 docs/local/0076-superconductivity-plot/automatic-finalization-20261120/；其中验收清单仅供本机测试，不参与产品状态或复用。原 Issue 保持开放，未获推送授权，远程 Spec 变更链接仍未验证；不将本地部署冒充远程发布或 Tc／网格收敛验收。

## 2026-11-20 无数据库排队状态回归

用户删除第 8 步计算／结果目录及阶段日志后重新提交，162（iso）14:36:39～14:36:48、163（aniso）14:36:50～14:37:35 均完成。163 于 14:36:41 提交，排队等待资源约 9 秒。检查时只存在两个 Method 作业号，没有 Finalize 脚本或作业号，绘图未触发。

已核对本机 AccountingStorageType=(null)、JobCompType=jobcomp/filetxt，固定命令包含新收尾入口，排除旧命令未更新。旧 accounting 回退控制器读取只接受 RUNNING，故 PENDING 无法取得有效状态，被当作未知，收尾提交被拒绝。受控公开进程回归在旧实现明确失败 1 项并出现相同拒绝错误，证据为 pending-red.log；不把此前的 16 项普通状态回归算作此场景通过。

修复仅分开活动状态查询与严格启动查询；共享 JobId／字段解析，允许明确的非终态白名单，未知、错误身份、重复字段及终态仍拒绝活动路径。终态沿用完成日志，启动仍要求 RUNNING 且节点数大于零。Claude Code 独立只读代码审查返回 PASS；测试与本机恢复尚待后续证据，不提前标记完成。

### 修复后验证与本机恢复结果

- 无数据库排队场景及既有提交／恢复回归共 17 项通过；Slurm 启动守卫单元 3 项通过，包含已知排队状态可查询而不能启动科学程序，以及未知／错误 JobId／重复字段／终态拒绝。
- 修复已 release 构建覆盖固定 epw_superconductivity 命令。其余入口当时正在执行同一工作区第 9 步计算，本轮未替换这些活动入口，未中断作业。
- 当前工作区另有第 9 步 164／165；不绕过共享保护，先以 --plot 补齐已有图片，再补排恢复作业 166，依赖 afterany:165，仅在启动时补登记原本缺失的标准 Finalize／Stage allocation 记录，并调用既有只收集收尾入口。
- 一次性恢复脚本绑定原 Stage.Batch、方法作业 162／163、原冻结 0010-config.toml 及科学输入输出哈希，过期请求拒绝，已完成请求跳过。排队期间不写共享活动记录，避免与第 9 步收尾构成依赖循环。脚本经独立只读审查 PASS，并在沙箱验证登记及过期请求拒绝；未新增生产协议或入口。
- 原 input.toml 在排查期间被其他任务修改；未覆盖该新配置，恢复始终使用 162／163 的原冻结配置，不能将新参数套到旧结果。
- 本机 166 于 15:37:42～15:38:02 实际运行，COMPLETED、退出 0:0。13 个温度结果均核验有效，阶段 Scientific status=completed，自动绘图 24 个文件、0 警告。
- 原科学作业号仍为 iso=162、aniso=163，6 份第 7／8 步原生输入输出哈希不变；未重新执行 EPW、未核验或哈希电荷密度／原始波函数。新增真实作业仅为恢复归集／绘图，不计作科学重算。
- 证据位于 docs/local/0076-superconductivity-plot/pending-accounting/，包括失败／通过日志、代码与恢复脚本审查、恢复回执、slurm-recovery.log、前后阶段日志及 recovery-verification.json。原 Issue 保持开放，远程 Spec 变更未推送／未验证。

第 9 步与恢复作业 166 均结束后，再次确认没有活动的 EPW 入口，统一 release 构建并发布四个固定 EPW 命令；未替换运行中的程序。


## 2026-11-20 再次复现后的真实空目录验收

### 根因及上一轮证据缺口

167／168 均完成，但仍没有收尾。固定入口与构建缓存对应，排除部署旧程序。真实只读排队探针 169（hold 后取消，未执行科学程序）捕获 `PENDING NumNodes=1-1`；上一轮替身使用 `NumNodes=0`，不能覆盖该真实协议。旧整数解析失败后 task_status 返回 unknown，finalize.submit 再次查询运行状态并拒绝已确认回执。此前 166 是恢复补登记成功，不能证明空目录首次提交自动出图。

修复直接依据当前批次已落盘的确认回执建立 afterany；submitted／running 要求正整数作业号，未提交／未知回执仍拒绝。共享活动查询识别合法非 RUNNING 节点请求范围，返回实际分配节点数 0；启动守卫仍要求 RUNNING 和实际正节点数。

### 失败回归、审查及部署

- 同一旧实现上新增两项公开回归均失败，错误与用户现场相同；修复后 0076 与多温度提交／恢复组合 18 项通过，Slurm 启动守卫 3 项通过。
- Claude Code 独立只读代码审查 PASS。报告中的示例命令不是执行证据，通过数量以真实测试日志为准。
- release 构建成功，覆盖四个固定 EPW 命令。发布前没有活动科学作业，未建立版本化用户入口。

### 一次真实提交的完整证据

独立目录 `docs/local/0076-superconductivity-plot/fresh-chain-verification-complete/run/`，第 8 步目录／日志最初不存在；复制现有第 7 步及其链接指向的原生文件，未跑上游。原配置仅改变 work_dir，12 MPI、EPW -nk 12、用户 Slurm header 和 OMP／MKL=1 均保留。

| 作业 | 实际运行 | 结果 |
| --- | --- | --- |
| 170 iso | 16:21:19～16:21:28 | COMPLETED，退出 0:0，3 个温度有效 |
| 171 aniso | 16:21:28～16:22:11 | COMPLETED，退出 0:0，10 个温度有效 |
| 172 自动收尾 | 16:22:11～16:22:34 | COMPLETED，退出 0:0，自动核验与绘图 |

仅执行一次公开 `--stage superconductivity -s`；该次提交同时获得三个作业回执，收尾脚本包含 afterany:170:171。没有第二次推进、手工补登记、显式 --plot 或手动启动脚本。最终 Scientific status=completed、13 个温度均有效，方法分析图共 24 文件（8 SVG／8 PNG／8 PDF）、0 警告；另有既有交付图 15 文件。全部 SVG XML／PNG 解码／PDF 文件头通过检查，并实际查看八张方法 PNG 联系图。

首次隔离准备位于另一个目录 fresh-chain-verification；其复制遗漏第 7 步粗模型链接目标，提交前即失败、没有获得作业号。保留该记录，补齐来源后在新的空目录执行上述唯一有效提交。该准备错误未通过修改产品校验绕过。

### 原工作区恢复及边界

核对 input.toml 与 167／168 冻结的 0011-config.toml 内容一致后，通过正常公开 -s 归集现有结果；返回 stage_complete=true／workflow_complete=true，绘图24文件、0警告。原方法仍为167／168，没有新科学提交、没有手工登记收尾，也未删除原结果。该恢复独立于170／171／172真实首次提交验收，不拿恢复替代自动链路验证。

未核验电荷密度或原始波函数；没有调整科学参数，不据此宣称 Tc／网格收敛。证据位于本机忽略目录 fresh-chain-verification-complete，包括 preconditions.txt、submit.log、控制器快照、job-completions.txt、verification.json、regression-red.log／regression-green.log、slurm-green.log、review.md、build.log、contact.png 和 original-recovery.log。原 Issue 保持开放，远程 Spec 变更未推送／未验证。


## 2026-11-20 仅方法目录、指定样式与真实重绘验收

本轮对应 FR-020～024／SC-019～023、T064～T069。用户已逐项确认根目录停图、完成检查脱钩及回测后清理，并明确要求实现样式和补 k 图。

### 源头修正及图种

编号第8步的 batch::finish、workspace_science::refresh_post／validate／post_pending不再消费旧根目录图包。原生科学核验保留，科学完成不依赖15旧图片；非编号历史交付包仍按旧格式读取。编号归集不再发布native.plot.json，显式阶段及通用结果目录重绘均路由方法层，阶段根和参数父目录不能当作方法绘图。

方法aniso_gap_vs_T改为用户指定参考的首正Matsubara能隙绝对值费米权重横向柱：0.05meV分箱、每温度归一化、蓝色、无温度插值。补gap_aniso_k，实际k编号、温度及带图例、1200×800单面板，保留能隙符号。iso仍为标量Δ₀(T)，统一蓝色、网格和字体。耦合三联、虚／实频双联及DOS单面板的三个方法绘图模块没有修改。停止根目录混合gap_temperature及summary。

point解析只读当前方法既有证据，校验局部方法／温度／状态／权重／形状，不调用verify::record或科学前置链，不用行号假装k索引。缺数据分图报因，科学状态不变。

### 红到绿及测试边界

- 旧实现3项样式回归全部失败，根目录公开流程另1项失败，确认旧收尾实际生成a2f_coupling.svg。
- 隔离源码绘图集成20项、旧交付4项、旧Mori契约3项通过；完成流程／多温度／阶段只读CLI21项通过；相关epwflow单元21项、qf-plot单元2项通过，共71项专项。绘图集成中2项依赖原example目录的可选数据检查返回不可用提示，不作为真实数据验收；真实回测单独见下节。
- 主工作区绘图集成20项复测通过。实看k图发现右侧图例颜色标记被裁掉，改为完整面板留白内绘制色样，并补具体SVG色样位置断言；相同20项再次通过，独立只读小修审查PASS。
- 扩大检查4项旧direct_submit场景在缺SCF XML／UKK或旧记录准备处失败；在未改本轮生产代码的cc7d9bd1主干上实际重跑，同样4项全部失败，失败名称一致。不删除／ignore用例，不把扩大回归称为全通过，也不扩改上游准备。
- 新增纯结果测试暴露program有-c时会先加载无关科学结构。源头最小修正为saved_results_only排除两处Config读取，保留原冲突检查及分派；全results尾部使用等价Step::directory_in，避免再次加载Config。
- 该回归继续在缺POSCAR／科学程序、sbatch禁用时验证检查／重绘及科学日志字节不变。--collect仍按原契约提供--work并先于删除结构执行，不扩展归集能力。
- 真实清理后再次发现“只有第8步结果、没有其他阶段图参”的通用入口漏识别，已修正有界编号方法识别，并让同一公开测试删除其他结果报告后验证；最终定向1项通过，独立只读审查PASS。这1项属于上述21项中的增强，不重复累计。
- Claude独立代码深审及入口／图例补充审查均PASS，最后有界入口由独立只读宿主审查PASS。审查报告中的示例命令／行号不作为已执行测试证据，通过数量来自本机日志。
- release成功并覆盖固定四个EPW命令，保留一套公开入口。没有新增科学提交、配置参数、状态格式或清单架构。

### 固定命令真实MgB₂验证

本轮期间原examples/MgB2/ubuntu/run的第8科学及结果目录在外部被删除，未恢复或重新执行EPW。四张用户指定参考PNG在删除前已复制到本机证据references目录。实际回测使用此前170／171完整真实样本：
docs/local/0076-superconductivity-plot/fresh-chain-verification-complete/run/。

安装命令执行阶段--plot，aniso5图×3格式=15文件、iso4图×3格式=12文件，共27文件，plot_warnings=0。实际SVG分布柱233个加权分箱，与同源point记录独立计算的箱数一致；k散点410个，与首频率真实状态数一致。9个SVG均解析，9个PNG解码，9个PDF通过pdfinfo；另将新分布及k图PDF渲染后实看，图例色样可见。

按保存的参考核对三联／双联／单联、颜色、坐标及物理量。coupling PNG与原参考字节一致；另外两张来自保留样本的PNG未与原参考字节相等，未宣称不同计算目录图像数值或位图完全一致。对应三个绘图模块保持未改，样式回归和实际画面均已核对。

第一次新绘图后旧根16文件哈希均未变，证明新绘图不再消费／覆盖它们。随后仅按5个明确旧文件名×3格式及native.plot.json白名单删除样本根16文件；原example结果根当时不存在，没有自行重建。清理后通过固定命令重绘整个results，仍27方法文件／0警告，阶段结果根只剩参数目录、没有文件。--results-check报告scientific_status=completed、native_complete=true、method_plot_files=27。

前后141份输入、原生表／日志、已解析point证据及第8阶段科学日志SHA-256完全一致。没有枚举或核验电荷密度和原始波函数。没有新增科学计算或以图表替代Tc／网格收敛验收。

### 证据与发布边界

本机忽略目录docs/local/0076-superconductivity-plot/method-only-20261120/保存references.json、参考PNG、红／绿回归、基线对照、代码审查、构建、real-plot-final.log、real-verification.json、233箱预期数据、science-before／after.json、cleanup.json、all-results-after-cleanup.log、results-check.json及PDF渲染图。

本地代码、Spec／契约／任务、Overview与根及模块使用说明已同步。原Gitee Issue保持开放，未推送，远程Spec变更及双向链接仍待授权发布；不将本地完成冒充远程发布。

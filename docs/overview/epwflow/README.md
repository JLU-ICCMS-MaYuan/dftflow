# EPW 工作流

当前版本：编号工作区（schema_version = 2）

最后更新：2026-11-17

[返回项目总览](../README.md)

---

## 目录

- [快速导航](#-快速导航)
- [常用命令](#常用命令)
- [当前入口与验证边界](#当前入口与验证边界)
- [科学输入与输出文件名](#科学输入与输出文件名)
- [公开程序及选项](#公开程序及选项)
- [与 qeflow 的实际复用关系](#与-qeflow-的实际复用关系)
- [常见问题](#常见问题)
- [专题文档](#专题文档)

## 🚀 快速导航

### 新手入门

- [架构总览](architecture.md) ⭐ 必读
- [完整流程图](workflow.md)
- [开算前检查](preflight-and-reuse.md)
- [EPW 参数、运行经验与问题处理记录](epw_experience.md)：按 EPW、QE、Wannier90、DFTFlow 和调度层区分已核实设置与历史问题。
- [MgB₂ Wannier 局域化不收敛：冻结窗口排查与有效对照](epw_experience.md#mgb2-wannier-localization)：20000 步不收敛，降低冻结窗后 67 步收敛的实际输入、证据与操作边界。
- [5 分钟快速开始：MgB₂ Ubuntu 示例](../../../examples/MgB2/ubuntu/readme.md)

### 核心概念

- [阶段配置详解](native-stage-config.md)
- [NSCF 网格生成](nscf-grid.md)
- [超导求解](native-superconductivity.md)
- [超导分析图与格式配置](native-stage-config.md#第-8-步超导分析图)

### 使用手册

- 三个主程序：`epw_phonon`（1～4）／`epw_wannier`（5～6、可选 9）／`epw_superconductivity`（7～8）
- [第 9 步路径矩阵元与嵌套](path-coupling.md)：固定单 k 的 QE／EPW 对比、独立密 k 嵌套及两张图。
- [常用命令模式](#常用命令)
- [历史清理](epw_clear.md)

### 参考手册

- [CLI 完整参考](#公开程序及选项)
- [文件命名规范](#科学输入与输出文件名)
- [与 QE 复用关系](#与-qeflow-的实际复用关系)
- [模块操作手册](usage.md)

### 历史与演进

重要里程碑：[0018 编号工作区](../../specs/0018-epwflow-stage-workspaces/acceptance.md)／[0026 原生提交](../../specs/0026-epw-direct-native-submit/acceptance.md)／[0043 常规对比](../../specs/0043-epw-comparison-max-differences/acceptance.md)／[0050 阶段结果](../../specs/0050-epw-stage-results/acceptance.md)／[0058 移除预算](../../specs/0058-epw-remove-resource-limits/acceptance.md)／[0064 可读日志](../../specs/0064-epw-readable-state-logs/acceptance.md)。
已废弃：`layout.json` 状态入口、独立抽样参考、预算账本；旧布局仅通过显式迁移或导入接续。

---

## 常用命令

在配置目录执行；每步完成并核验后再执行下一条。指定阶段只开展本阶段，缺少直接输入会停止，按提示先运行数据所属阶段。

```bash
# 检查配置与并行参数；不等于科学验收
epw_phonon -c "input.toml" --check --json
# 八阶段按需逐项执行，不要一次连续提交
epw_phonon -c "input.toml" --stage scf -s
epw_phonon -c "input.toml" --stage nscf -s
epw_phonon -c "input.toml" --stage electronic -s
epw_phonon -c "input.toml" --stage phonon -s
epw_wannier -c "input.toml" --stage wannier -s
epw_wannier -c "input.toml" --stage coarse -s
epw_superconductivity -c "input.toml" --stage fine -s
epw_superconductivity -c "input.toml" --stage superconductivity -s
```

第 3 步 `-s` 连续提交独立的能带和 DOS 分支，再提交依赖两者退出的收尾作业；两分支科学产物均通过核验后自动绘图。第 4～6 步一次阶段分配自动完成本阶段科学计算、核验、必要后处理与绘图；第 7 步原生任务结束后仍重复公开命令核验、推进。第 8 步 gap 一次提交所选 iso／aniso 原生多温度作业和依赖其退出的收尾作业；收尾自动收集、科学核验及首次绘图，无需重复命令。tc 保留既有推进策略。

```bash
# 查询；修复失败原因后显式恢复
epw_wannier -c "input.toml" --status --json
epw_wannier -c "input.toml" --stage wannier --resume -s
# 现场重绘与独立结果包重绘，均不补算科学数据
epw_phonon -c "input.toml" --stage scf --plot
epw_phonon -c "input.toml" --stage nscf --plot
epw_phonon -c "input.toml" --stage electronic --plot
epw_phonon -c "input.toml" --stage phonon --plot
epw_wannier -c "input.toml" --stage wannier --plot
epw_wannier -c "input.toml" --stage coarse --plot
epw_superconductivity -c "input.toml" --stage fine --plot
epw_superconductivity -c "input.toml" --stage superconductivity --plot
epw_superconductivity --plot --results "run/results"
# 第 8 步原生数据五类分析图，输出到配置目录下的 results/8.epw-superconductivity
epw_superconductivity --plot-only -c "input.toml"
epw_superconductivity --results-check --results "run/results" --json
```

`--stage scf --resume -s` 会强制重算已退出的 SCF 并覆盖现用结果；检查或复用 SCF 使用普通 `--stage scf -s`，活动／未知作业禁止覆盖。

## 当前入口与验证边界

- 真实验收记录：2026-10-28 曾用发布入口从干净 MgB₂ 小网格完成八阶段，iso／aniso 的 20／30／40 K 六点收敛且数据有效；八日志、作业号、配置备份和图表均核对。见 [0064 验收](../../specs/0064-epw-readable-state-logs/acceptance.md)及[联合验收](../../specs/0050-epw-stage-results/real-chain-validation.md)。这不构成 Tc 或网格收敛验收，也不证明后续源码已经安装或重新科学验收。
- 当前只处理目标阶段的直接文件，不递归核验／自动补算上游，不顺带刷新其他阶段图片。完成与复用依据本阶段参数、原生日志、格式、数值和收敛检查；Slurm 成功退出不能代替科学成功。
- 新科学调用合并 stdout／stderr 到 `.out`；脚本为 `<功能>.sh`，调度日志为 `slurm-<功能>.log`，覆盖写入。作业在目标目录提交，脚本以 `#SBATCH --chdir` 指定目录；环境加载失败显式退出，脚本不自动启用严格 shell 选项。
- 当前任务、失败原因和下一步保存在八份阶段日志，Slurm 作业号另存计算目录同名 `.jobs`；状态查询不提交、不迁移、不补图。提交未知和活动作业必须先核对，禁止重复提交。
- `[slurm].header` 提供完整用户 Slurm 文件头，`programs.launcher` 独立设置 MPI；不恢复 `[resources]`、不自动补资源申请。本机示例为 12 MPI、12 pool，OMP／MKL 为 1；其他机器按实际配置。
- 电荷密度与原始波函数不核验内容、大小、非空、存在性或文件集合，旧记录对应条目忽略；复制／链接及原生读取照常进行，真实 I/O 错误正常报告。结构、赝势、程序、输入、XML、日志、收敛及其他直接产物检查保留。
- 第 8 步 `task="gap"` 执行显式温度列表；`task="tc"` 只执行明确请求的 iso 原生线性化温度列表，要求 `tc_linear=true`，不做自动区间搜索或双初值补算。执行完成、收敛与数据有效分别记录，partial 不冒充完整交付。

<a id="外部原始声子接续0010"></a>

外部 PH 接续使用 `epw_phonon -c "input.toml" --import-phonon "external-phonon/save" -s`：要求已有有效 SCF／NSCF，只核验、转换和归集来源，再完成 q2r／matdyn 与出图，不回退执行 PW／PH；来源只读。详见 [0010 验收](../../specs/0010-epwflow-qe-data/acceptance.md)。

<a id="预算功能已移除"></a>

预算功能已移除：不读写账本、不要求 campaign 身份、不限制全局作业数；旧 `[budget]`、`campaign_id`、`ledger` 字段须迁移，集群限制由 Slurm 管理。

<a id="常规对比与最大差值0043"></a>

常规差值只描述已有共同坐标的能量／频率差，无阈值、RMS 评级或下游放行门；不为配对补算或重采样。第 6 步直接读取第 4 步原生声子频率／DOS，保留双方 ASR、采样与展宽，不另做比较专用 q2r／matdyn。

<a id="第六步粗模型与独立声子插值"></a>

### 第 6 步粗模型与声子色散（0077／0081）

一次 `--stage coarse -s` 协调粗模型、路径重读和收尾。EPW 6.1 用 `interpolate=false` 保存模型，随后只提交 `phonon-band`：电子取 Γ，声子取高对称路径，保留 EPC 计算，`prtgkk=false` 关闭逐点矩阵元打印。epwflow 生成 `qpoints.dat`，EPW 以 `selecqread=false` 自行生成选点文件；模型单份，各任务目录独立。

路径由 `[workflow."6.epw-coarse"].points_per_edge` 控制。第 6 步不再执行独立 `phonon-dos` 插值；旧 `dos_qmesh` 可读取但不驱动科学。旧 DOS 活动作业仍保护共享模型，旧脚本再次启动会提示重新生成，历史文件保留。100 eV 费米窗口用于完整覆盖路径子空间，输出 g(Γ,q) 不代表完整电子网格 EPC 积分。

路径完成即导出 `results/6.epw-coarse/epw_phband.dat`，包含段编号、路径距离、q 坐标和频率（cm⁻¹）；收尾绘制 QE 实线、EPW 虚线的声子色散单图 `phonon.png` 及请求格式，不依赖 QE DOS。原有五张实空间衰减图保留。

`--resume -s` 复用粗模型和成功路径，导出失败只补交付。`--plot` 从原生路径重建单色散，避免重画旧组合图；旧混合结果只按保存点表读取路径部分，不运行科学程序。已有分配内 `-r` 不申请额外资源。文件归属见 [0070](../../specs/0070-epw-workspace-layout/spec.md)，当前变更见 [0081](../../specs/0081-epw-phonon-plot-stages/spec.md)。

### 第 7 步细网格声子 DOS（0081）

第 7 步默认 `mp_mesh_k=true`、`mp_mesh_q=false`，允许显式完整 k 网格，矩阵元交付拒绝 q 约化。一次 `--stage fine -s` 在同一个分配内完成科学执行、核验和 DOS 绘图，`--skip-plot` 随脚本传入；科学核验后自动读取本组 `out/<prefix>.ephmat/freq`，检查 q 网格、3Nat 模式、坐标唯一覆盖、完整长度和有限值；按完整网格等权 Gaussian 统计，保留虚频和零值。原生 phdos 保留，绘图不采用其低频过滤。QE 参考只读第 4 步已有 DOS，保持两侧独立采样，不重算 matdyn 或强制重采样。

每组结果写入 `results/7.epw-fine/<原参数组>/`，包含 `epw_phdos.dat`、`phonon-dos.plot.json` 和请求格式的 `phonon-dos` 图；单位为 cm⁻¹、states/(cm⁻¹)/原胞。自动绘图失败报 `plot_failed` 并保留科学完成，普通推进不重试；修复后显式 `--stage fine --plot` 覆盖全部已有组，各组按保存输入的实际 nqf 解读自身频率。图参支持 `--plot --results` 离线重绘。本项没有修改 QE／EPW 原生源码或程序。

<a id="编号工作区的电子后处理续算"></a>

第 3 步能带分支执行路径 PW → bands.x，DOS 分支执行 dos.x → projwfc.x；两个分支独立提交，实际并发由 Slurm 资源决定。路径 PW 核验后即生成能带范围诊断，诊断失败不阻止 bands.x。两边都成功后才绘制组合图；一边失败保留另一边和本分支已成功的原生子任务，修复后用 `--resume -s` 只补未完成部分。分支状态保存在第 3 步日志的 `Electronic branch` 段，作业号仍在第 3 步 `.jobs`。活动作业或未知提交回执禁止重复提交。已有分配内的 `-r` 顺序执行两个分支，不额外提交或叠加 MPI。参数来自各程序独立 `args`，不自动追加 pencil 或沿用其他程序的 pool。详见[文件接续](preflight-and-reuse.md)。

<a id="实际解纠缠外窗与测试目录"></a>

### 电子双能窗、元素 PDOS 与保留色

第 3／5 步各生成能带＋DOS 组合图：默认 E_F±3 eV 与 QE 路径全部本征值范围；第 5 步保留实际四个 Wannier 窗口标注，QE 实线先绘、EPW 蓝色虚线后绘。显示范围不改变科学输入或差值；第 3 步有 QE 元素 PDOS，第 5 步只比较总 DOS，EPW 元素／轨道投影尚未提供。
两张电子图的 DOS 横轴均参考当前 `[plot]` 能窗内所有 DOS 曲线的最大值，加 10% 留白并向上整理刻度；全能窗图的深能级尖峰不撑宽横轴，截断峰用箭头及实际峰值标注，原始数值不变。详见[组合图显示范围](native-stage-config.md#组合图显示范围)。
第 4 步输出 QE 声子谱＋总量／元素 DOS，第 6 步只输出声子谱＋TDOS 对比及实空间衰减诊断，不生成电子声子四面板总览。各阶段 `plot/` 图片及必要图参发布到 `results/`；完整新版结果目录支持独立重绘，历史包按自身格式兼容。

<a id="三个前置电子阶段的能带范围图0068"></a>

SCF／NSCF 及 electronic 路径完成后还会生成逐带范围诊断，不等待下游；诊断图不放宽正式 Wannier 检查。参见 [0068 验收](../../specs/0068-epw-stage-band-ranges/acceptance.md)。

## 各阶段自动绘图（0072）

第 1／2／5 步在当前阶段分配内完成对应绘图；第 3／6 步独立分支完成后由收尾作业核验和绘图。第 4 步 index／coords 的独立 q 提交路径改由 collect 分配执行声子后处理及绘图。第 1／2 步生成逐带范围图；第 3 步生成范围图和近费米能、全能窗电子组合图，正常 DOS 面板包含元素 PDOS；第 4 步生成声子能带／DOS 组合图；第 5 步只比较电子能带／总 DOS；第 6 步比较声子能带／DOS，并生成实空间衰减图。


### 第 4 步经典 QE EPC、Tc 与元素贡献（0082）

普通第 4 步新算默认使用 `trans=true`、`electron_phonon='interpolated'`。流程先在 `epc-electrons/` 准备一次相容的电子网格和原生 `a2Fsave`，再执行 PH／EPC；这份共同输入不修改第 1／2 步。实际稠密网格、带数和输入会落盘，网格需同时容纳 PH 的 k 和 k+q，不能直接套用另一份 NSCF 的带数。

逐点 `elph_dir/` 实体复制到第 4 步根目录，`coords` 的多个 `.1` 按任务清单改为全局 q 后缀；完整坐标、模式、展宽和同源投影核对通过才发布。缺点时从正式 `save/` 恢复动力学矩阵／响应势，只为缺少可复用 EPC 的点执行 `trans=false`。适用性错误保留 PH 交付，第 6 步仍能直接读取声子数据。外部声子导入维持既有只读导入边界，不隐式提交电子或 PH 补算。

```toml
[stages."4.qe-phonon-index".tc]
mu_star = [0.1, 0.13, 0.16]
```

省略该段采用同样的三组值。必须显式配置 `programs.lambda_x`，缺失时报告对应字段；`lambda_args` 仅用于该程序，不推导同目录路径。程序串行执行，每组 `tc/mu<值>/` 的 `elph_dir -> ../../elph_dir` 为相对链接；各自保留 `lambda.in/out/dat` 与 `alpha2F.dat`，没有 `shared/`。只改 μ* 只增加相应 Tc 后处理，不重算 PH／EPC。

`results/4.qe-phonon-<模式>/` 保存全部展宽的 `tc-vs-smearing`、`lambda-by-element`、`qe-epc.csv` 和重绘数据 `qe-epc.plot.json`。前图展示总 λ、ωlog 和所有请求 μ* 的原生 Tc，后图展示元素 λ 和百分比；不自动选择代表展宽。元素分量来自本次 EPC 的质量加权振动本征基，逐档核对其和与原生直接总 λ。简并基不明确时，需要 GF 的迹和元素投影算符共同证明旋转不影响贡献，否则停止推断。

`epw_phonon --stage phonon --plot` 及 `--plot --results` 只读已有科学数据重绘。原版 `lambda.x` 的显著虚频、非零耦合负 w²、容量不足和无效输出明确报错。只有已被 QE 自身 20 cm⁻¹ 门置为零贡献的数值噪声，才在独立派生输入中把相应负 w² 置零；原始归集文件和模式完整保留，原因写入图参。MgB₂ 小网格可验证执行、归集和输出契约，不代表收敛的 Tc。验收证据见 [0082](../../specs/0082-epw-phonon-epc-tc/acceptance.md)。

### index／coords 独立 q 提交（0075）

编号工作区的 `epw_phonon -s` 对 index／coords 提交 init、各 q 与 collect 独立 Slurm 作业，不在一个分配里顺序执行全部 q。首次由 init 生成并校验真实 dyn0 后自动展开 q 脚本与提交；这些 q 仍以 `afterok` 依赖尚未退出的 init，collect 以 `afterok` 依赖全部 q。因此首次命令返回时可能只显示 init 作业号，后续无需手动推进。单纯运行 `epw_phonon` 只生成驱动模板和状态，不提交或计算。

`4.qe-phonon-{index,coords}/phonon-qpoints.json` 保存每个任务的状态、作业号和 q 元数据。`--status` 及 `--status --json` 可查看；Slurm 取消、超时等明确失败通过调度记录校准。续算只重提 failed q，保留完成 q；仍在等待的 collect 用新 q 作业号更新依赖，作业号保持不变。collect 自身失败且全部 q 完成后可单独重提。

状态缺失／损坏、未知提交回执或冻结批次配置改变时拒绝猜测恢复。nosplit、外部 PH 导入与 `-r` 的同步执行语义保留。2026-11-18 已在本机真实 Slurm 使用原生 MgB₂ 小网格验证 index／coords 独立并行、各取消一个 q 后只重提失败点、collect 原号更新依赖以及后处理／绘图；每个 q 使用 6 路 MPI，成功点输出和作业号不变。这不构成网格收敛或 Tc 验收；首次无 dyn0 的提交时序差异仍待确认，见 [0075 验收](../../specs/0075-phonon-parallel-qpoints/acceptance.md)。

图像位于 `run/results/<编号阶段>/`。当前阶段复用时补齐本阶段缺图，不检查或补画上游图片，不因缺图重跑科学程序。八步均支持 `--stage <阶段> --plot`：立即在本地重新绘制，即使图片已是最新也覆盖；不能搭配 `-s`、`-r` 或 `--resume`。SCF／NSCF 从已有 XML 与当前能窗重绘，第 3 步每次重绘范围诊断及两张电子组合图，旧图参丢失时从已有 XML、DOS／PDOS 重建；近费米和全能窗图的完整数值可互相恢复缺失图参。第 4／6 步优先读取保存图参，缺失时仅解析已有原生输出恢复。第 5 步同时重绘电子组合图及 `diagnostics/` 中已有拟合诊断。第 7 步读取全部已保存细网格参数组的 α²F／耦合分布，输出到 `results/7.epw-fine/<参数目录>/`；第 8 步读取所有已有超导参数组和方法目录。每组绘图独立尝试；部分失败不跳过本步骤其他组，并明确报告失败或缺失数据，不提交任务或补算科学数据。独立目录仍支持 `epw_phonon --plot --results "run/results/1.qe-scf"` 等重绘形式；不指定阶段的 `epw_wannier --plot` 保持第 5 步含义。

显式 `--plot` 的图片范围如下，不改变各绘图器既有输出格式：

| 步骤 | 一次命令覆盖的图片 |
| --- | --- |
| 1 SCF | SCF 逐带能量范围图 |
| 2 NSCF | NSCF 逐带能量范围图 |
| 3 Electronic | 逐带能量范围图、近费米能组合图、全能窗组合图；组合图包含已有元素 PDOS |
| 4 Phonon | QE 声子能带与总量／元素 DOS 组合图 |
| 5 Wannier | 近费米能和全能窗电子比较组合图，以及已有 `diagnostics/` 拟合图与 `wannier-spread` 图 |
| 6 Coarse | 声子比较组合图，以及 H、dynmat、epmate、epmatp 和总览共五张衰减图 |
| 7 Fine | 全部已保存参数组的谱／耦合分布图 |
| 8 Superconductivity | 全部已有参数组和方法目录中的五类超导分析图；缺数据的图或子图明确警告 |

PNG 写入失败与科学计算失败分开记录：已核验科学数据和完成标记保留，绘图／后处理及 Slurm 作业仍可能标记失败并返回非零。修复绘图原因后显式重绘，不把作业失败等同于科学数据丢失，也不把保留数据等同于图片交付完成。验证范围见 [0072 验收](../../specs/0072-stage-auto-plotting/acceptance.md)。

## 科学输入与输出文件名

| 科学调用 | 输入／执行输出 |
| --- | --- |
| SCF／NSCF | `scf.in/out`／`nscf.in/out` |
| QE 电子后处理 | `elebanddata.in/out`、`eletdos.in/out` |
| 第 5～7 步 | `epw_wannier.in/out`、`epw_coarse.in/out`、`epw_fine.in/out` |
| 第 8 步／原生比较 | `epw.in/out`／`epw_compare.in/out` |
| PH／q2r／matdyn | 保留对应调用已有的成对命名，具体见实际科学目录 |

同一次调用输入与执行输出主文件名相同，stdout／stderr 合并到 `.out`；不生成独立 `.err` 或 `.exitcode`，实际退出码和信号进入任务／阶段日志。`.wout`、矩阵元和谱等原生数据保留科学程序规定名称。
旧 `bands.out`、`dos.out`、`epw.out` 只读兼容，已登记任务继续使用原输出。新名存在时优先核验新名，不因新日志失败而回退旧成功日志；不批量改名。见 [0051 Spec](../../specs/0051-matching-log-names/spec.md)。

## 公开程序及选项

默认读取执行目录的 `input.toml`，缺失时兼容 `inputepw.toml`；`-c/--config` 显式指定路径。普通入口只接受版本 2 八阶段原生配置，结构／赝势等相对 TOML 所在目录解析，不能直接混用 qeflow 配置。以下以当前编号入口为准，历史固定快照接口不代表当前默认行为。

| 程序或选项 | 实际行为与限制 |
| --- | --- |
| `epw_phonon --stage scf\|nscf\|electronic\|phonon` | 第 1～4 步，默认 phonon；只运行选定阶段，PH 支持 nosplit／coords／index |
| `epw_wannier --stage wannier\|coarse` | 第 5／6 步，默认 coarse；不执行细网格或 α²F |
| `epw_superconductivity --stage fine\|superconductivity` | 第 7／8 步，默认 superconductivity；矩阵与谱来源按所选路线检查 |
| [epw_clear](epw_clear.md) | 八日志布局无需清理；旧布局默认预览，`--yes` 清空三处历史 |
| 默认调用／`--prepare-only` | 准备当前目标的输入和脚本，不提交、不执行 |
| `-s/--submit`／`-r/--run` | 提交当前任务／阶段分配，或在已有 Slurm 分配内同步运行；gap 按方法分组 |
| `epw_phonon --all` | 仅准备就绪原生脚本和待办信息，不提交；不承诺自动 afterok 八阶段串联 |
| `--check [-w W] [--json]` | 当前编号入口检查配置、输入路径和并行条件；不执行科学程序或证明其运行版本 |
| `--status [-w W] [--refresh] [--json]` | 查询记录及作业状态；编号入口按工作区报告，不补算或出图 |
| `--resume -s/-r` | 修复后恢复当前失败目标，重验并复用相容成功子项；显式 SCF 恢复强制重算 |
| `--migrate-state` | 显式转换旧隐藏状态为八日志，保留现用科学数据；核对旧作业与锁，不提交 |
| `--import-work W`／`--import M` | 显式导入旧工作区科学数据／登记本阶段既有清单，不等同于状态迁移 |
| `--import-phonon SAVE` | 仅 epw_phonon；已有 SCF／NSCF 下接续外部原始 PH，支持检查、准备与恢复 |
| `--export-comparison S --output D` | 仅 epw_wannier；从既有来源导出比较数据，不补缺失科学计算 |
| `--collect -w W` | 后两程序收集已有比较／超导数据，不生成缺失科学输出 |
| `--plot [--results R]` | 无 R 时八步均可按 `--stage` 现场强制重绘，无需分配；带 R 时重绘既有包，可用 `--formats` 选择格式 |
| `--results-check --results R [--json]` | 核查既有结果数据和图；操作成功与科学完整性分开 |
| `--probe -s/-r` | 保留未接入／分配要求的显式报错，不能当作成功的版本探测 |

## 与 qeflow 的实际复用关系

| 能力 | 共用实现与当前范围 |
| --- | --- |
| 结构解析 | 共用 qf-crystal 的 POSCAR 解析，不维护第二套解析器 |
| SCF／NSCF 输入 | 共用 qf-input PW 渲染器，EPW 适配原生阶段配置、显式赝势、prefix 与原子质量 |
| NSCF 网格 | 共用完整均匀 crystal 点表生成器，按实际输入／XML 核对点数、坐标、权重与 FFT；不以 SCF 不可约点数替代完整网格 |
| PH 输入与执行 | 共用 qf-input namelist 与 qeflow 声子库；nosplit／coords／index 按所选模式归集，PH 使用 SCF 独立副本 |
| 完成检查 | 共用 qf-io 原生日志检查；正常结束和数值收敛分别判断，EPW 另查直接响应数据及矩阵格式 |

共用库不表示配置协议相同，也不能用普通 QE 声子成功标记跳过 EPW 响应数据、扰动模式、完整电子态和矩阵元检查。电荷密度／原始波函数的排除边界仍遵循 0067。

## 常见问题

**Q：旧工作区如何迁移？**

A：用 `--migrate-state` 转换旧编号状态；用 `--import-work` 导入旧科学数据。两者作用不同，迁移前须核对活动／未知作业。

**Q：如何判断某阶段是否需要重算？**

A：查看 `epw-state/<编号阶段名>.log` 的 `[Stage]`、`Status`、`Scientific status`、失败原因和下一步，再结合公开命令的实际检查；日志中的完成文字不能单独证明产物有效。

**Q：修改配置后哪些阶段会失效？**

A：目标阶段会自动检测其科学参数变化，并检查直接输入。当前不递归追踪整条上游来源，也不自动重建所有下游；按数据依赖依次执行受影响阶段，单改绘图范围只需重绘。

**Q：如何只重绘图表不重算？**

A：八步均可在所属程序后指定 `-c "input.toml" --stage <阶段> --plot`，例如 `epw_phonon --stage scf --plot`。不需要 `-s`、`-r` 或 `--resume`；已有图片也重新绘制。独立包用 `--plot --results "run/results"`。缺数据会报告，不启动科学补算。

---

**提示**：文档中的“当前／最新”基于 2026-11-17 源码状态；历史验收保留当时语境，不等于当前默认行为。源码、固定安装入口和真实科学验收分别核对。

## chem 的 EPW 6.1 运行头兼容

本地版本同时识别 EPW 5.9／6.0／6.1 的唯一真实运行头，保留非零退出、原生错误和结束计时检查。该识别不代表全部 6.1 科学格式已验收；本机示例见 [chem 说明](../../../examples/MgB2/chem/README.md)。

## 专题文档

- [九步骤输入、执行流程图、文件、续算与绘图](epwflow-nine-steps.md)
- [九步骤 reuse 方案：内容、时机与终端／Slurm 输出](reuse-design.md)：九步已有来源在提交前终端报告，可提前的交接一并完成；区分动态新产物和旧排队记录兼容。
- [绘图使用指南](epwflow-plotting.md)
- [完整操作手册](usage.md)


## 可选声子分组提交（0083）

index／coords 可设置 `[workflow."4.qe-phonon-index"].groups`（coords 使用对应段），按指定组数均分待算 q 点，每组一个作业、组内顺序执行；缺省保持逐 q 独立作业。初始化与第一组共用分配，最后完成组承担归集；支持逐 q 保留完成结果和组失败恢复。见[配置与边界](native-stage-config.md#声子-q-点分组)、[需求与验收](../../specs/0083-phonon-qpoint-groups/spec.md)。

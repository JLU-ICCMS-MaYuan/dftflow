# epwflow 绘图使用指南

本文集中说明 epwflow 八阶段工作流中的图片、数据来源、配置和重绘方法，适用于 `schema_version = 2`、`layout = "numbered"` 的编号工作区。功能与限制按 2026-11-20 的源码核对；本次文档核对不代表重新完成科学计算、网格收敛或 Tc 验收。

项目当前功能的总入口仍为 [EPW 功能总览](README.md)；完整计算操作见[模块手册](usage.md)。本文只整理八阶段绘图用法；包含可选第 9 步的输入、执行流程、文件、续算及两类图说明见[九步骤操作指南](epwflow-nine-steps.md)。

## 目录

- [先区分三种操作](#先区分三种操作)
- [结果位置与格式](#结果位置与格式)
- [各阶段画什么](#各阶段画什么)
- [电子图的能窗与线型](#电子图的能窗与线型)
- [超导五类分析图](#超导五类分析图)
- [重绘已有结果](#重绘已有结果)
- [自动出图与失败处理](#自动出图与失败处理)
- [实现与维护入口](#实现与维护入口)

## 先区分三种操作

**计算后首次出图**：阶段先运行并核验原生程序，取得必要数据后绘图。能带、DOS、PDOS、q2r、matdyn、postw90 和 EPW 路径插值属于科学计算或后处理，可能需要提交作业；不能把这些操作称为纯重绘。

**当前工作区重绘**：显式使用 `--plot`，从已有图参或原生结果更新图片。不会运行科学程序或提交作业，也不会为缺失的能带、DOS 或能隙补算数据；可能更新派生图参、诊断和绘图状态。第 8 步另提供 `--plot-only`。

**结果目录重绘**：使用 `--plot --results`，从结果目录中保存的绘图数据恢复对应图片。可移动的内容取决于该类图实际保存的数据，并非所有分析图都能只凭图片目录恢复。

下文命令均从配置所在目录执行，使用已有完整 `input.toml`；相对 `work_dir` 按配置文件所在目录解释。例子采用 `work_dir = "run"`，所以结果根目录是 `run/results/`；若配置为 `work_dir = "."`，则为 `results/`。

## 结果位置与格式

当前编号工作区将主要图片直接写到 `<work_dir>/results/<阶段名>/`，查看时优先到这里。历史文档中的阶段内 `plot/`、电子比较分离图和 `results/<阶段>/plot/` 路径不能作为当前统一布局。

主要目录如下；第 4 步的后缀随 PH 模式取 `nosplit`、`index` 或 `coords`，第 7／8 步保留各参数组的子目录。

```text
run/results/
├── 1.qe-scf/
├── 2.qe-nscf/
├── 3.qe-electronic/
├── 4.qe-phonon-<模式>/
├── 5.epw-wannier/
├── 6.epw-coarse/
├── 7.epw-fine/<参数组>/
└── 8.epw-superconductivity/<网格>/<方法参数>/
```

第 7／8 步的分析图使用根级格式配置，默认只生成 SVG：

```toml
[plot]
formats = ["svg", "png", "pdf"]
electronic_energy_min_ev = -3.0
electronic_energy_max_ev = 3.0
```

`formats` 支持 `svg`、`png`、`pdf`、`jpg`，`jpeg` 按 JPG 处理；空列表和不支持的格式会报错。修改已有配置时合并到原 `[plot]`，不要重复声明同名表。

该配置尚未统一控制全部 EPW 图片：第 3～6 步电子／声子组合图当前输出 PNG，并保存 `.plot.json`；逐带范围图固定保存 PNG、SVG 和 JSON；实空间衰减图固定生成 PNG、SVG、PDF。设置 `formats = ["svg"]` 不会使这些固定输出改成只生成 SVG。CLI 中的 `--formats` 也不能当作所有阶段图的统一覆盖参数。

## 各阶段画什么

### 第 1 步：SCF 逐带范围

图片为 `results/1.qe-scf/scf-band-ranges.png`，同目录保存 SVG 和 JSON。

从 SCF XML 的已有本征值统计每条带的最低／最高能量，标出跨费米带、可解析的四个 Wannier 窗口、冻结态数范围与 `num_wann`。这是 SCF 采样上的能量范围诊断，不是沿高对称路径的色散图。

### 第 2 步：NSCF 逐带范围

图片为 `results/2.qe-nscf/nscf-band-ranges.png`，同样保存 SVG 和 JSON。

使用 NSCF 完整均匀网格的本征值，帮助检查拟合和冻结窗是否容纳合适数量的态。SCF／NSCF 各用自身费米能；窗口预览不会自动缩窗、增加 Wannier 数或解除冻结态超限。

### 第 3 步：QE 电子能带与 DOS

`results/3.qe-electronic/` 包含：

- `electronic-band-ranges.png`：路径采样上的逐带范围，路径 PW 完成后即可生成，不等待 DOS。
- `electronic.png`：近费米能窗的能带＋DOS 组合图。
- `electronic-from-lowest-to-highest.png`：QE 路径全部能级范围的能带＋DOS 组合图。

组合图左侧是高对称路径能带，右侧是总 DOS 及可用的元素 PDOS，共用 `E − E_F` 纵轴，费米零点取 NSCF。首次出图需要路径 PW／bands、DOS 及投影后处理数据；缺少原生投影时不能把总 DOS 当成元素 PDOS。

### 第 4 步：QE 声子谱与 DOS

图片为 `results/4.qe-phonon-<模式>/phonon.png`。左侧为 q2r／matdyn 的连续声子色散，右侧为总量和元素声子 DOS，共用频率纵轴，单位 cm⁻¹。

元素曲线需要实际原子投影列；缺失或不完整时报告数据问题。该图不以独立直接 PH 点冒充连续路径。当前组合图纵轴从 0 到路径最高频率，负频率仍保留在原始数据中，因此还应读取原始频率判断虚频。

### 第 5 步：QE／Wannier 电子对比

`results/5.epw-wannier/` 同样生成 `electronic.png` 和 `electronic-from-lowest-to-highest.png`，分别显示近费米能窗和 QE 路径全能级范围。

QE 路径参考来自第 3 步，Wannier 曲线来自本次 EPW 内嵌 Wannier90 的原生路径输出；插值 DOS 由独立 postw90 读取同次模型计算。用于比较的 QE 总 DOS 可由第 2 步均匀网格本征值按共同 Gaussian 展宽累计。postw90 后处理不重新拟合模型。

两侧沿同一物理路径保留独立原生采样密度，不为逐点配对重采样或补算。只有已有共同坐标参与差值统计，无共同点时统计可为空，不阻止各自曲线显示。电子 DOS 使用一致的自旋计数，已由原生输出计入的因子不再重复乘二。

已有拟合数据还可生成 `5.epw-wannier/diagnostics/` 下的 `wannier-fit`、`wannier-fit-near-fermi`、`wannier-spread` 诊断。它们用于检查拟合和 spread 历程；未收敛或不完整模型会明确标注，诊断图不发布科学完成结论。

### 第 6 步：声子对比与实空间衰减

`results/6.epw-coarse/phonon.png` 对比 QE 与 EPW 声子色散及总 DOS。QE 使用力常数／matdyn，EPW 使用粗模型的路径和 DOS 求值；两侧保留独立原生采样，纵轴从 0 到两侧路径最高频率。这里只比较总 DOS，不宣称提供 EPW 元素声子投影。

同目录的实空间衰减图片为 `decay-H`、`decay-dynmat`、`decay-epmate`、`decay-epmatp`，以及 2×2 总览 `decay-overview`，每个名称都有 PNG／SVG／PDF。

它们分别读取原生 `decay.H`、`decay.dynmat`、`decay.epmate`、`decay.epmatp`。横轴为距离 Å，纵轴为原生幅值 Ry，采用十进制对数和紫色散点；重复距离逐行保留，零值保留在数据中并注明未绘制。它们供人工判断局域性，没有自动阈值或放行评级。

### 第 7 步：已有细网格谱的耦合图

显式选择 `--stage fine --plot` 时，扫描 `7.epw-fine/` 的已有谱和编号参数组，生成 `results/7.epw-fine/<参数组>/coupling_strength.*`；旧布局的阶段根也可包含谱。

图的三联内容见下文。该入口只消费已有谱和分布，不请求第 8 步能隙或超导态密度，也不代表第 7 步已经具备与第 8 步相同的自动绘图触发机制。

### 第 8 步：超导分析

结果保留网格、iso／aniso 方法和参数目录，例如：

```text
run/results/8.epw-superconductivity/01.grid/aniso-mu0.1-.../
```

每个方法只读取自身目录的能隙和 qdos。当前每个方法参数目录使用一个标量 `muc`；两类温度图和超导 DOS 都只有当前 μ* 的单面板，不创建第二组 μ* 占位图。

## 电子图的能窗与线型

`electronic_energy_min_ev`／`electronic_energy_max_ev` 均相对 `E_F`，独立默认 −3／＋3 eV，必须有限且下界严格小于上界。它们只控制近费米图显示范围和两张电子图的 DOS 横轴参考窗，不修改 Wannier 拟合窗、原生 DOS 采样范围或科学比较范围。

全能窗图取 QE 路径本征值的最低／最高能量，不受近费米显示范围裁剪。两张图的 DOS 横轴共用近费米窗内峰值：先乘 1.10，再向上整理刻度；深能级超出横轴的峰用箭头和真实峰值标注。参考窗内无正 DOS 时提示并回退可见数据；未计算覆盖的能区留空，不补零。

电子对比图先画 QE 实线，后画 EPW 蓝色短虚线；费米线为红色，元素 PDOS 使用区分线型。可解析的 `dis_win_min`、`dis_win_max`、`dis_froz_min`、`dis_froz_max` 以不同颜色虚线标注，重合边界交错显示。实际 Wannier 窗来自本次模型记录，不能拿修改后的配置冒充旧模型已采用的新窗口。

路径横轴显示高对称点符号，G／GAMMA 显示为 Γ；不显示路径数值刻度，拥挤相邻标签会合并布局。断开的路径段分别绘制。常规比较图已移除紫色误差点、连线和图例；实空间衰减图的紫色散点仍保留。最大差值只是当前可配对数据的统计，不是独立质量验收。

## 超导五类分析图

### 电声耦合：`coupling_strength`

三联图依次显示态对耦合分布、费米面耦合分布，以及 α²F(ω)／累计 λ(ω)。数据来自 `.lambda_pairs`、`.lambda_k_pairs`、`.a2f`。

原生文件已是密度分布时直接画密度曲线；样本格式才做加权直方图。缺少 `.a2f` 跳过整张图，缺少某个 λ 分布只留空相应子图。若选中的 `.a2f` 是符号链接，只可补读其目标同前缀的伴随 λ 分布，不搜索其他网格或补算上游。

### 虚频／实频能隙：`gap_imaginary_real`

左图显示 Δ(iω)，右图显示 Re Δ(ω)，频率和能隙以 meV 表示。优先读取可解析的最低温 aniso 虚频数据，否则读取 iso；Padé 必须属于同一方法和同一温度。

缺少虚频能隙时跳过整张图；缺少匹配的 Padé 时保留左图并警告右图缺失，不拿其他温度或方法拼接。

### 各向异性能隙随温度的分布：`aniso_gap_vs_T`

读取原生五列 `imag_aniso_gap0_*` 的第 1／2 列：横坐标是温度加归一化分布偏移，纵坐标是能隙 meV。每个温度画一条原生分布线，表达同一温度下费米面不同位置的能隙分布。

这里的横向宽度不是额外温度采样，也不将完整 `imag_aniso_*` 的逐 k 点数据跨温度连线来替代原生分布。

### 各向同性能隙温度曲线：`iso_gap_vs_T`

读取当前 iso 方法的 `imag_iso_*`，每个温度取首 Matsubara 频率的能隙，按温度排序绘制。只画实际数据，不强迫单调，不补齐缺失温度，也不根据曲线外观宣布精确 Tc。

### 超导态密度：`superconducting_dos`

读取当前方法原生 `qdos_*`，横轴为 ω（meV），纵轴为 `N_S(ω)/N_F`。优先显示 10 K，否则取最低可用温度并在图例标明；缺少有效 qdos 时跳过。

头部为 `w [eV] N_S/N_F` 的原生 qdos 已归一化，不会再次除以 `N_F`。对尚未归一化的兼容数据，从 `epw1.out` 或 `epw.out` 提取 `N_F`；提取失败用 1.0 并警告，此时不能将纵轴当作已确认的物理归一化。绘图命令不会执行 Padé 或生成 qdos；这些文件须由科学计算事先产生。

每个输出方法目录的 `plot.log` 记录实际读取来源、警告和成功保存路径。iso 目录缺少 aniso 分布图、aniso 目录缺少 iso 温度图，都是按自身数据出图的结果，不要求每个方法生成全部五类图。图片名不带历史 `fig1_`～`fig5_` 前缀，也不额外复制成 `q_dos.*`。

## 重绘已有结果

### 按阶段在原位重绘

选择已有数据的阶段执行对应命令；不需要指定新的输出目录。第 1／2 步从 XML 重建范围诊断，第 3 步也会尝试更新其范围图。

```bash
epw_phonon -c "input.toml" --stage scf --plot
epw_phonon -c "input.toml" --stage nscf --plot
epw_phonon -c "input.toml" --stage electronic --plot
epw_phonon -c "input.toml" --stage phonon --plot
epw_wannier -c "input.toml" --stage wannier --plot
epw_wannier -c "input.toml" --stage coarse --plot
epw_superconductivity -c "input.toml" --stage fine --plot
epw_superconductivity -c "input.toml" --stage superconductivity --plot
```

`epw_wannier --plot` 未指定阶段时保留第 5 步含义；普通计算命令未指定阶段则默认到 coarse，二者默认目标不同。为避免混淆，推荐始终写出 `--stage`。

第 3／5 步优先使用已有组合图参，按当前 `[plot]` 的电子显示能窗覆盖原位图片；第 5 步缺少组合图数据时可退回已有 Wannier 诊断。第 6 步尝试更新已有声子比较和衰减图，缺少数据会报告原因，不调用 EPW、q2r 或 matdyn 补算。

只补绘第 8 步还可使用以下入口，它只读取根级路径和格式，不要求科学程序、赝势或完整阶段核验可用：

```bash
epw_superconductivity --plot-only --config "input.toml"
```

该入口允许读取尚未完成工作流核验的现有数据，所以成功出图不能代替阶段科学完成判断。缺失数据时应查看输出数量、警告和 `plot.log`。

### 从结果目录独立重绘

已有 `.plot.json`、`*-band-ranges.json` 或对应可重绘数据时，可指定整个结果根目录或单一阶段；输出覆盖该结果目录内的图片。

```bash
epw_superconductivity --plot --results "run/results"
epw_phonon --plot --results "run/results/1.qe-scf"
epw_wannier --plot --results "run/results/5.epw-wannier"
```

这种操作使用保存的数值和图参，不按当前 TOML 重新生成科学数据，也不把来源绝对路径仍可访问作为范围图／组合图重绘的前提。仅有 PNG／SVG／PDF 不足以恢复图片，复制时应保留相应绘图数据。

第 7／8 步上述耦合与超导五类分析图从原生谱、能隙、qdos 直接读取；通用 `--plot --results` 不等同于重新执行这套分析。需要重绘它们时保留原生方法目录、所选谱及其有效链接，用阶段 `--plot` 或第 8 步 `--plot-only`。非编号历史交付包仍支持自身的 `native.plot.json` 重绘；编号第 8 步不再生成这套根目录旧图或专用 JSON。方法分布和 k 图读取本方法已有 `point-<温度>.json` 的解析能隙、权重和真实 k／带映射，其余图继续读取原生表；缺数据时逐图报因。

结果检查可用于发现目录或旧结果包的问题，但不是科学收敛验收；当前无 `index.json` 的编号结果目录只检查是否存在图片，不逐项保证全部绘图数据完整。

```bash
epw_superconductivity --results-check --results "run/results" --json
```

## 自动出图与失败处理

第 1／2 步核验后生成范围图；第 3 步能带／DOS 分支就绪后收尾绘图；第 4 步在声子归集、q2r／matdyn 后绘图；第 5／6 步在阶段科学核验及后处理就绪后生成比较图。第 6 步存在独立模型、色散、DOS 和收尾任务，不把一次阶段请求等同于只有一个 Slurm 作业。

第 8 步 gap 一次 `-s` 提交所选 iso／aniso 原生任务，并自动安排 `afterany` 收尾。收尾在方法退出后收集原生证据、科学核验和交付，全部方法有效后首次绘制当前请求，不需要再次手动推进。`afterany` 仅唤醒核验，不把失败或取消解释为成功；成功方法保留，恢复仅补未完成计算。旧工作区已结束方法也可只归集，不重算。tc 搜索保持原推进方式。验证边界见 [0076 验收记录](../../specs/0076-epw-superconductivity-plot-suite/acceptance.md)。

新提交的第 8 步收尾直接依据当前批次已落盘的确认作业号建立依赖，不因瞬时状态查询失败漏交收尾；未知提交回执仍禁止重提。控制器排队节点请求范围如 `NumNodes=1-1` 可识别，但不能作为实际运行分配。2026-11-20 本机空第 8 步目录一次提交的 170／171／172 已验证自动科学核验与首次绘图，13 个温度有效、24 个方法图表文件、0 警告，详见上述验收记录。

第 8 步所有图片只写入 `results/8.epw-superconductivity/<细网格>/<方法参数>/`。aniso 输出 `coupling_strength`、`gap_imaginary_real`、`aniso_gap_vs_T`、`gap_aniso_k`、`superconducting_dos`；iso 输出适用的耦合、虚／实频、`iso_gap_vs_T` 和 DOS 四类图。aniso 温度图为首正 Matsubara 能隙绝对值的费米权重分布：0.05 meV 分箱、蓝色横向柱、每温度归一化，无温度插值；k 图用实际编号、温度／带图例和较宽单面板。iso 保留标量 Δ₀(T) 虚线圆点，统一字体／蓝色／网格，不构造 k 分布。科学完成不依赖根目录旧图片，停止根目录 `gap_temperature`、`summary` 等旧图。

显式 `--plot --results` 和 `--results-check --results` 仅读取已有结果，不加载无关的结构／科学程序配置。整个结果目录重绘也包含第 8 步方法图，不重建旧根图、不改写第 8 步科学日志。

关闭本次第 8 步自动分析图可加 `--skip-plot`，选项会传给本轮收尾进程；科学收集与核验仍执行，之后可通过 `--plot` 补图：

```bash
epw_superconductivity -c "input.toml" --stage superconductivity -s --skip-plot
```

图片写入或渲染失败时，科学结果保留，绘图错误单独报告；第 8 步分析图的错误作为警告，不改变科学成功状态。其他阶段可能记录 `Plot failure` 并使派生交付返回失败，普通运行／恢复不会自动重试已记录的绘图失败。修复输出路径或数据问题后显式 `--plot`，并检查实际生成的图片。

若失败来自 postw90、projwfc、q2r、matdyn 或 EPW 路径求值，它仍是科学后处理失败，纯重绘不能补齐。此时按对应阶段的失败恢复流程处理。仅为重画 SCF 范围图不要使用 `--stage scf --resume -s`，该组合会强制重算 SCF。

`--status` 不补图；`--plot` 不与 `-s`、`-r` 或 `--resume` 混用。判断完成时分别核对 Slurm 退出、阶段科学核验、绘图输出三项，不能只凭提交成功、图片存在或命令退出 0 推断科学验收通过。

## 实现与维护入口

后续维护本指南时以实际实现为依据，Spec 和旧 README 的历史路径、文件名及验收状态用于追溯，不能覆盖当前代码事实。

- [公开参数与阶段重绘路由](../../../epwflow/src/foundation/program.rs)、[绘图配置](../../../epwflow/src/foundation/config.rs)：命令、阶段范围和默认值。
- [阶段结果目录与重绘](../../../epwflow/src/foundation/stage_results.rs)、[逐带范围](../../../epwflow/src/foundation/band_ranges.rs)：当前布局、保存数据与检查边界。
- [电子／声子组合图](../../../epwflow/src/foundation/combined_plot.rs)、[QE 阶段绘图](../../../epwflow/src/foundation/workspace_qe_plot.rs)：双能窗、DOS、线型和投影要求。
- [Wannier 诊断](../../../epwflow/src/foundation/wannier_diagnostics.rs)、[实空间衰减图](../../../epwflow/src/delivery/decay.rs)：诊断数据、固定格式与结果含义。
- [超导绘图入口](../../../epwflow/src/superconductivity/plot/mod.rs)及同目录的数据解析和五类图实现：方法隔离、原生列含义、缺失数据行为。

本次整理遵循单一操作指南的维护方式：集中解释绘图，不复制完整阶段配置、算法实现或历史验收过程；相关当前功能继续从 [Overview](README.md) 进入。

## 第 4 步的经典 QE EPC 图（0082）

除原声子图外，第 4 步还输出 `tc-vs-smearing` 和 `lambda-by-element`。前者按实际电子展宽列出原生直接 λ、ωlog 与各 μ* 的 Tc，后者保留每档元素 λ 和百分比。`qe-epc.csv` 和 `qe-epc.plot.json` 支持复算和独立重绘；格式遵循 `[plot].formats` 中的 PNG／SVG／PDF 请求。

`epw_phonon -c "input.toml" --stage phonon --plot` 会重绘这两类图和声子图；`epw_phonon --plot --results "run/results/4.qe-phonon-index"` 可用已保存图参离线重绘。两种入口均不运行 `lambda.x` 或任何 PW／PH。未产生有效 Tc 数据时，需先排查科学后处理，纯重绘不能补算缺失 EPC。

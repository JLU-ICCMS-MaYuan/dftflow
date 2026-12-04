# 按实际调用填写原生参数

外部 TOML 使用 `schema_version = 2`，`stages` 以八个计算目录名为主段。主段直接填写主调用的原生字段，其他调用放在用途子段；程序内部区分 CONTROL、SYSTEM、ELECTRONS 等输入段。三个计算 CLI 及阶段选择方式保持。

历史版本 2 的同层调用段仍可读取并按原格式输出；新旧主段混写、未知用途子段、科学别名以及程序／namelist 额外嵌套均拒绝。`Config::to_stage_toml()` 可导出八主阶段表达，格式变化不进入阶段科学标识。早期程序／namelist 多层文件仍只允许既有受控导入路径，不属于此次兼容范围。

```toml
[stages."1.qe-scf"]
calculation = "scf"
prefix = "MgB2"
ecutwfc = 40.0 # Ry
ecutrho = 320.0 # Ry
conv_thr = 1e-6 # Ry
```

以上是字段位置示例，实际运行需要完整配置。

## 改哪个参数，影响哪个环节

| 主阶段 | 主调用及用途子段 |
| --- | --- |
| `1.qe-scf` | SCF PW；原生字段直接放主段 |
| `2.qe-nscf` | NSCF PW；`K_POINTS=[A,B,C]` 简写网格 |
| `3.qe-electronic` | 主段为能带 PW；`.bands` 为 bands.x，`.dos` 为 dos.x，`.projwfc` 为 projwfc.x |
| `4.qe-phonon-nosplit/index/coords` | 只选实际模式；主段为 PH，`.q` 为 index/coords 逐 q PH，`.q2r/.dispersion/.dos` 为后处理 |
| `5.epw-wannier` | 主段为 EPW；`.wannier90` 为内嵌 Wannier90 参数，`.postw90` 为 DOS 重读 |
| `6.epw-coarse` | 主段生成粗模型；路径与 DOS 两分支由本阶段工作流生成，旧比较子段仅兼容历史调用 |
| `7.epw-fine` | 主段为细网格 EPW；可选 `.spectra.名称` 为完整独立的额外展宽调用 |
| `8.epw-superconductivity` | `.iso/.aniso` 两个独立求解调用，各自填写 temps、muc、nsiter 等 |
| 可选 `9.epw-path-coupling` | `.epw_g/.qe_g/.nesting` 三个独立调用，固定单 k 矩阵元与独立密 k 嵌套；[完整说明](path-coupling.md) |

例如 `[stages."5.epw-wannier".wannier90]` 的 `bands_plot=true` 与 `.postw90` 的 `bands_plot=false` 分别用于能带和 DOS。没有独立的 `5.wannier90` 主阶段。修改 `stages."3.qe-electronic".dos.degauss` 不会改变 `.projwfc` 或主段能带 PW 的展宽。必需一致的前缀、网格、模型维数仍做约束检查，冲突列出双方位置和值，不自动改值。

历史平层调用到用途子段的唯一映射在读取、导出和错误位置转换中复用，内部科学视图、输入生成和复用键不变；同名参数保留各自原生名。完整配置必须包含全部八个主阶段；不支持的子段即使为空也报错。

## 公共参数与阶段网格简写

`[baseparams]` 支持 `ATOMIC_SPECIES`、`prefix`、`ecutwfc`、`ecutrho`、`Emin`、`Emax`、`DeltaE` 及工作流字段 `fermi_source`。按原生调用的参数所有权回填：阶段显式值优先，未填写时才用公共值；非法显式值直接报错。物种可用 `[["Mg",24.305,"Mg.upf"],["B",10.811,"B.upf"]]`，整组取值，保留顺序、质量和文件名。历史卡片正文仍可读取。

`fermi_source = "f2"` 或 `"fine_fixed_electrons"` 仅回填第 5、6、7 步 workflow 的同名字段；阶段显式值优先，各阶段分别取值。公共和阶段都未填写时明确报错，无隐式默认；非法值不回退。序列化保留公共设置和显式覆盖，同一有效来源的全局／阶段表达不改变科学身份。该配置适配沿用现有科学链，不向原生 namelist 注入此字段。

`nk/nq/nkf/nqf` 可在支持对应三个方向字段的阶段或用途子段写成三正整数数组，例如 PH `nq=[2,2,1]`、EPW `nk=[4,4,2]`、`nkf=[8,8,4]`。同一数组不能与自身方向字段混写；所有网格都禁止放进 `[baseparams]`，包括 `K_POINTS`、`dos_kmesh` 和方向字段。SCF／NSCF 的 `K_POINTS` 与 postw90 的 `dos_kmesh` 不改名。

公共字段只用于支持它的调用，不把 QE DOS 的 `Emin/Emax/DeltaE` 注入 postw90 或 Wannier90；相同有效参数的科学标识不依赖表内字段顺序。Ubuntu MgB₂ 当前输入已采用八主阶段及此简写，原科学数值保留。来源定位与数组表达仅作为内存元数据，不参与科学身份或生成独立参数记录。

## EPW 统一开启 use_ws

所有 DFTFlow 生成的 `INPUTEPW` 均显式写入唯一的 `use_ws = .true.`。TOML 可以省略，配置边界会补全；也可在 EPW 的阶段／用途调用段明确填 `use_ws = true`。显式 false、字符串或其他非布尔值立即报错并指出配置字段，不能关闭。不支持把该字段写进 `[baseparams]`。

此约束覆盖第 5 步 Wannier、第 6 步粗模型与路径／DOS 重读、第 7 步全部独立展宽、第 8 步 iso／aniso 和第 9 步 `epw_g`／`nesting`。旧平层、八主阶段表达、序列化往返与既有受控嵌套导入均使用相同有效参数；QE 和独立 Wannier90 输入不注入此字段。`use_ws` 与 Wannier90 的 `use_ws_distance` 不是同一参数。

新默认值不会转换已存在的模型，也不会改写历史输入或日志。原有实际输入一致性检查继续保留；旧粗模型输入没有开启时，不能视为新模型，应按正常阶段命令显式重算。独立重绘使用已有数据，不表示旧计算已应用新参数。

开启该选项后模型体积可能明显增大。提交前按实际模型核对内存和 I/O。实现与验收见 [0080](../../specs/0080-epw-use-ws-required/spec.md)。

## 第 7 步费米面文件

`[stages."7.epw-fine"]` 的原生开关 `fermi_plot` 默认开启。细网格计算将 `<prefix>.fs.frmsf` 和相应能带的 `<prefix>.fs_*.cube` 写入第 7 步的原生运行目录。多展宽时，各调用的文件写入各自的子目录。

可填 `fermi_plot=false` 关闭。独立展宽默认继承主段设定，也可在该展宽调用中覆盖。历史目录中缺少费米面文件时，需运行细网格计算来生成。

## 单位、数组和卡片

QE 的 ecutwfc/ecutrho/degauss/conv_thr 使用 Ry；DOS/PROJWFC 的 Emin/Emax/DeltaE 使用 eV，其 degauss 仍为 Ry。EPW fsthick/degaussw/wscut/gap_edge 为 eV，degaussq 为 meV，eps_acoustic 为 cm⁻¹，temps 为 K。Wannier90 能窗为绝对 eV，conv_tol 为 Å²。单位写在注释，不加字段别名。

amass、temps 等数组保持原生名字，输入生成 Fortran 下标；nstemp 必须与自身 temps 长度一致。ATOMIC_SPECIES 支持卡片正文或上述物种二维数组；SCF 的 K_POINTS 支持三正整数网格或六整数网格与偏移数组，后三项只能为 0/1。旧 SCF 卡片继续读取，automatic 卡片序列化为数组，crystal 卡片保持原类型。NSCF 沿用 0060 三整数网格，由 Rust 展开，EPW 工作流中 SCF 与 NSCF 可使用不同网格维度，两者都使用零位移，完成及复用时核对实际输入和输出，详见 [NSCF 网格与 FFT](nscf-grid.md)。独立 QE 声子工作流的 `[qe_phonon.scf].kpoints` 使用同样的三／六元素数组并允许非零偏移；独立 k_shift 字段明确报错并提示迁移。

## 工作流与自动绑定

用户可编辑的设置单独放在顶层 workflow，例如 `[workflow."5.epw-wannier"]` 保存选窗和输入来源，`[workflow."8.epw-superconductivity"]` 保存 task、mode 和搜索设置。调度文件头使用 `[slurm].header` 多行字符串，程序启动使用 programs；整个 `[resources]` 已移除。MPI 启动参数仅由 launcher 指定，Slurm 分配由用户 header 决定，两者不强制相等。

TOML 无需填写 outdir、pseudo_dir、nat 等自动绑定项或 derived 表。程序内部登记有限规则，按结构、任务目录及核验后的数据生成；手填同一目标仍拒绝双重定义，未配置且未登记的生成参数同样停止。

科学输入不再前置批量参数来源注释，也不再保存 `parameter-map.json` 或展开后的固定配置。每次配置驱动 CLI 比较原文字节，变化后在解析后的 `work_dir/epw-state/` 保存递增的 `NNNN-config.toml`；阶段日志分别指向当前输入版本和本阶段实际计算使用的版本。内部有效配置仅作为解析原文和生成原生输入的内存对象。

快照按最大编号原文字节比较，相同不新增；恢复历史内容仍保存下一编号。原始目录和 SHA-256 随每版写入第 1 步日志的 `配置快照` 小节，重跑 SCF 保留这些记录；读取快照时，结构、赝势、程序和工作区等相对路径仍按原输入目录解析，排队任务继续读取其冻结版本。

原输入旁的旧编号快照会先核验工作区归属、目标内容及旧任务终态，独立写入状态目录、更新日志引用后才移除旧位置文件。冲突、缺来源记录或活动／未知旧任务时保留原文件并明确报错，不覆盖科学输入，不自动重算；迁移中断可重试。细节与验收见 [0064](../../specs/0064-epw-readable-state-logs/acceptance.md)。

八主阶段字段说明见 [0061 契约](../../specs/0061-epw-flat-stage-config/contracts/config.md)与[验收记录](../../specs/0061-epw-flat-stage-config/acceptance.md)。

## 已有真实验证边界

0059 在 2026-10-26 使用当时的多层配置完成 PBE MgB₂ 小网格八阶段重算，iso/aniso 的 20/30/40 K 六点收敛且数据有效。这是历史科学证据，不是本轮配置格式重算；不构成 Tc 或网格收敛验收，见 [0059 验收](../../specs/0059-epw-native-stage-config/acceptance.md)。

## 组合图显示范围

input.toml 的顶层 [plot] 提供 electronic_energy_min_ev 与 electronic_energy_max_ev，独立默认 −3／＋3，单位 eV、相对 E_F。两值必须有限且严格递增，第 3、5 步共用；不参与科学阶段身份，不改变任何原生程序输入或实际拟合窗。

第 3、5 步 plot/ 各生成两张电子组合图；全范围取 QE 路径能带极值。第 4、6 步 plot/ 为 0 到最高路径频率的一张声子组合图。自包含 .plot.json 支持独立重绘。

两张电子组合图的 DOS 横轴都用 `[plot]` 能窗与当前可见能窗交集内所有待绘曲线的最大值，加 10% 留白并向上整理刻度。全范围图仍显示全部 QE 路径能级，深能级尖峰只在图上裁剪，用箭头及真实峰值标注；重叠标记显示最大峰，不修改 DOS 数组、积分或科学来源。参考窗无正 DOS 时注明并回退可见数据，全零时保留有效正刻度；声子范围规则不变。

例如 E_F±3 eV 内最大 DOS 为 4.24，则横轴上限由 4.664 向上整理为 5 states/eV/cell；不受 −42 eV 附近更高峰影响。无需新增 TOML 参数，修改现有能窗后使用 `epw_phonon -c "input.toml" --stage electronic --plot` 或 `epw_wannier -c "input.toml" --plot` 原位重绘。自包含图参保存独立的 DOS 参考窗；旧独立包缺字段时只读同目录近费米图的边界，缺失则默认 ±3 eV。

## 外部程序路径与命令行参数

全部外部程序在一个 `[programs]` 内平铺配置，路径与参数分别使用 `*_x`、`*_args`；不使用 `[programs.pw]` 等子表。每个后处理程序必须有自己的显式路径，不从 pw／ph 目录或 PATH 推导。

```toml
[programs]
launcher = ["mpirun", "-np", "12"]
environment_script = "/path/to/environment.sh"
pw_x = "/path/to/qe/pw.x"
pw_args = []
ph_x = "/path/to/phonon/ph.x"
ph_args = []
epw_x = "/path/to/epw/epw.x"
epw_args = ["-npool", "12"]
bands_x = "/path/to/postprocessing/bands.x"
bands_args = []
dos_x = "/path/to/postprocessing/dos.x"
dos_args = []
projwfc_x = "/path/to/postprocessing/projwfc.x"
projwfc_args = []
q2r_x = "/path/to/phonon/q2r.x"
q2r_args = []
matdyn_x = "/path/to/phonon/matdyn.x"
matdyn_args = []
lambda_x = "/path/to/epc-postprocessing/lambda.x"
lambda_args = []
postw90_x = "/path/to/wannier/postw90.x"
postw90_args = []
```

路径示例须替换为实际安装位置，程序可以分布在不同目录。可选独立程序使用 `wannier90_x`／`wannier90_args` 和 `pw2wannier90_x`／`pw2wannier90_args`；EPW 内嵌 Wannier90 不需要独立可执行文件。未使用的可选程序可不填路径；实际消费时缺少路径会返回对应字段名，有非空 args 而无路径则直接拒绝。所有已配置路径按配置文件所在位置解析并检查可执行性。

空列表或省略 args 表示不追加额外命令行参数；不会生成空占位参数，不继承其他程序 args，也不再自动添加 pencil 的 `-pd .true.`。如需该选项，用户在对应程序的 args 中明确填写。launcher 和计算必需的输入／种子参数仍保留，原生程序并行限制仍适用。

EPW 从 Wannier、粗网格到细网格、超导求解全部禁用多 image；省略 image 或显式 `-nimage 1` 可用，`-ni`／`-nimage`／`-nimages` 多 image 均拒绝。PH image 参数保留自身规则。`-nk`／`-npool`／`-npools` 为 pool 参数别名，只能选择一个填写。当前单 image EPW 仍要求每 pool 一个 MPI 进程。

旧程序子表需要用户改为平铺字段；不自动改写历史配置快照、已生成脚本或计算数据，不保证旧工作区透明续算。源码、回归及安装边界见 [0065 验收](../../specs/0065-slurm-header-launcher/acceptance.md)。

## 第 8 步超导分析图

`epw_superconductivity -c "input.toml" --stage superconductivity --plot` 与兼容的 `--plot-only` 只读取已有科学数据与根级路径／绘图配置，不运行科学程序、不提交作业、不备份或迁移科学配置。根级 `[plot].formats` 控制 SVG／PNG／PDF，默认 `["svg"]`，也接受共享导出器的 JPG。原有电子显示能窗字段继续有效。

第 8 步 gap 的一次 `-s` 自动提交方法作业和收尾；所选方法退出后自动核验，科学有效时绘制当前请求的分析图。第 7 步和 tc 搜索保留原推进方式。`--skip-plot` 会传递给本次收尾进程，不写入配置；之后可显式 `--plot` 补图。首次自动绘图结果单独记录在第 8 步日志的 `Automatic plotting`，失败报因且保留科学完成，普通推进不自动重试。

输入 `<work_dir>/8.epw-superconductivity/<细网格参数>/<方法参数>/` 镜像输出至 `<work_dir>/results/8.epw-superconductivity/<细网格参数>/<方法参数>/`；例如 `work_dir="run"` 对应配置目录下的 `run/results/`。该目录保存 `coupling_strength`、`gap_imaginary_real`、`aniso_gap_vs_T`、`iso_gap_vs_T`、`superconducting_dos` 及 `plot.log`，与既有阶段交付位于同一结果根目录下。

数据缺失时只绘制可用内容：无 a2f 跳过图 1，无 λ 数据留空对应面板；图 2 使用最低可用虚频温度，只叠加本方法同温度 Padé；图 3 读取本方法的原生 gap0 分布，图 4 读取 iso 首 Matsubara 能隙；图 5 读取当前方法的 qdos，原生已归一化文件直接绘制，其余使用该方法费米面 DOS 归一化，优先 10 K，否则明确标注最低可用温度。需要 DOS 而提取失败时用 1.0 并警告。各方法不读取兄弟目录补图。两类能隙温度图及 DOS 图均为当前 μ* 的单面板，不生成第二组参数空白子图；μ* 列表暂不实现。

原生 λ 三列分布保留密度，避免对分箱中心再次做无权直方图。图 3 按 Mori Fig. 8 读取当前 aniso 目录的五列 `imag_aniso_gap0_*`：第 1 列为温度加分布偏移，第 2 列为能隙（meV），每个温度单独绘制蓝色分布线；不跨温度连接 k 点，不重采样或补造温度。图 4 保持读取 iso 自己的 `imag_iso_*` 首 Matsubara 能隙。Padé 五／六列分别取实部能隙第 4／5 列，eV 转 meV；超过 10 MB 流式采样至不超过 10000 点。格式错误、非有限值和温度不一致记录在 `plot.log`，不以经验公式补齐缺失图。

实现与验证边界见 [0076 验收](../../specs/0076-epw-superconductivity-plot-suite/acceptance.md)。

绘图只在当前方法文件缺少 λ 分布、且已选 a2f 是符号链接时，读取该链接目标同前缀的 lambda_pairs／lambda_k_pairs；不搜索其他细网格、不补算上游。实际来源路径写入 plot.log。

第 8 步若要补齐 Mori Fig. 7／9 所需数据，在 iso 和 aniso 两个 `INPUTEPW` 配置中设置 `lpade = true`、`npade = 50`。EPW 5.9 的 Padé 路径会自动调用 `dos_quasiparticle` 生成 `qdos_*`，不添加 `qdos_k`；qdos 第二列已经是 `N_S/N_F`。结果图写入配置目录下的 `run/results/8.epw-superconductivity/`（work_dir=run）。

2026-11-19 方案 B 实跑已验证：iso/aniso 各 20／30／40 K 收敛，生成 Padé 与 qdos；aniso 目录生成五类图三格式共 15 个文件，iso 目录生成可用图共 12 个。此前合成样本与缺数据回测记录仍保留在 0076 验收文档。

## 第 6 步路径与第 7 步 DOS（0081）

第 6 步用 `interpolate=false` 保存粗模型，仅保留 `phonon-band` 重读：电子取 Γ，q 点沿高对称路径。分支从主段获取物理参数，不要求旧 `comparison` 子段。第 6 步只交付色散对比，不再提交独立 `phonon-dos` 科学任务；历史文件保留。

`[workflow."6.epw-coarse"].points_per_edge` 控制路径；旧 `dos_qmesh` 仅兼容读取，不影响新执行。路径使用 `filqf`、`prtgkk=false`、`selecqread=false` 和 100 eV 费米窗口，EPW 自行生成 `selecq.fmt`，物理对象仍是 g(Γ,q)。

第 7 步使用自身 `nkf/nqf`，默认 `mp_mesh_k=true`、`mp_mesh_q=false`；允许显式完整 k 网格，但矩阵元交付要求完整 q 网格，`mp_mesh_q=true` 在执行前报错。两个约化开关不能同时开启；布尔字段不接受字符串或数字。

本组完整原生 `freq` 用于 DOS 绘图，按第 4 步 workflow 的 `phonon_sigma_cm1`（默认 10 cm⁻¹）作 Gaussian 统计，保留负频率和零值。各组保存输入决定自身网格，不用当前配置解释历史组。第 7 步完成科学后自动绘图，显式 `--plot` 只读重绘全部已有组；失败保留科学，普通推进不自动重试。

## 声子 q 点目录与分组

所有 index／coords 分 q 执行路径（`-r`、逐点独立提交、`groups` 分组）统一使用实体 `q/q0001、q/q0002…` 目录。编号来自全局 q 序号，至少四位，不随 q 点总数改变，超过 9999 时不截断；coords 的 QE 内部局部编号仍为 1。

旧清单中明确记录的目录仍可读取。若计算目录内还存在 `01、02…` 或 `qNNNN` 软链接，准备／执行入口会在清理、提交及科学计算前报错；需先规范化为实体目录并同步输入、脚本和状态记录中的路径，再续算。程序不会创建别名链接，也不会悄悄另建目录重算旧点。

index／coords 声子可在对应 workflow 段设置正整数 `groups`：

```toml
[workflow."4.qe-phonon-index"]
groups = 4
```

这是调度参数，不放在原生 PH 的 stages 主段，不写入 INPUTPH，也不改变科学结果身份。nosplit 不接受该设置。未设置时保持逐 q 独立提交行为。

`-s` 将待计算 q 点按原生顺序分成最多 groups 个非空组，大小相差至多 1；例如 28 点／4 组为 7、7、7、7，26 点／4 组为 7、7、6、6。每个组是一个 Slurm 作业，组内顺序计算各 q。指定组数大于待算点数时不生成空组。`-r` 仍表示在调用方已有分配内同步执行，不额外申请多个分组分配。

初始化从真实 dyn0/control 确定点列表，准备全部待算 q 的独立输入后，初始化分配继续执行第一组，另外提交其余组。最后完成的组原子领取归集与后处理，在同一分配内完成；正常首次运行不会在 G 个组之外再占用一个排队的 collect 作业。账号中的其他作业仍占实际配额，groups 不是自动配额探测或无限重试开关。

分组批次建立后，组数和启动设置冻结；组成员生成后不再重排。组内失败只恢复未完成 q；已完成 q 不因组后续失败而重算。收尾失败可单独恢复 collect。明确的配额拒绝保留已接收组并允许问题解决后续算；不明确回执仍停止，避免重复提交。

新程序兼容旧未分组状态；新分组状态不能交给旧程序读取。显式 `--resume` 可核验接续同物理配置、已停止的串行 `-r` 结果；已有未分组独立 q 批次仍沿用原状态，不原地改组数。实现与验收见 [0083](../../specs/0083-phonon-qpoint-groups/spec.md)。

## 第 4 步的 μ* 参数组

普通声子计算同时准备经典 QE EPC，共同电子输入由 `epc-electrons/` 持有。`[stages."4.qe-phonon-<模式>".tc]` 只需填写 `mu_star = [0.1, 0.13, 0.16]`；省略时采用这三项。无需重复填写网格，不能在 `tc` 中放置网格字段。原生程序必须通过 `programs.lambda_x` 显式指定，`lambda_args` 独立配置；缺少路径会报告该字段，不推导同目录程序，也不使用 MPI 启动它。

每组通过 `../../elph_dir` 读取正式归集资料，各自保留四个原生输入／输出文件。修改 μ* 不改变 PH 科学身份；结果的全部展宽出图，不选代表 Tc。具体目录、数值适用性和重绘边界见 [第 4 步当前功能](README.md#第-4-步经典-qe-epctc-与元素贡献0082)。

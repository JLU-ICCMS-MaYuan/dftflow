# 第 9 步接口与数据契约

**历史 Issue**：[GitHub #78](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/78)。本契约细化已确认 [Spec](spec.md)，不是已安装能力的声明。

**当前 Issue**：[Gitee 0078 / IKWRVF](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRVF)。2026-11-20 通过平台 API 核实标题、正文需求和开放状态；历史数字目录保持。

## 公开行为

```bash
epw_wannier -c "input.toml" --stage path-coupling --check
epw_wannier -c "input.toml" --stage path-coupling
epw_wannier -c "input.toml" --stage path-coupling -s
epw_wannier -c "input.toml" --stage path-coupling --resume -s
epw_wannier -c "input.toml" --stage path-coupling --plot
```

只检查／准备不执行科学程序；一次 `-s` 完成各分支及自动出图；恢复只重做失效分支。`--plot` 不提交或计算，只有有效既有数据时出图。原默认阶段和第 1～8 步用法保持。内部工作进程参数不作为新主程序公开。

## 配置

沿用 schema_version=2。可选阶段键为 `9.epw-path-coupling`，内部三调用 `epw_g`、`qe_g`、`nesting`；对应 workflow 独立记录固定 k、三种路径采样和明确比较对象。示例字段语义：

```toml
[workflow."9.epw-path-coupling"]
k = [0.0, 0.0, 0.0] # 晶体倒格坐标；默认 Γ
epw_points_per_edge = 20
qe_points_per_edge = 4
nesting_points_per_edge = 20
fermi_source = "f2"
# 下列带号仅表示字段格式，实际必须明确选定可比对象，不能照抄为 MgB₂ 验收参数。
band_pairs = [{ qe = [4, 4], epw = [4, 4] }]
mode_pairs = [[1, 1], [2, 2], [3, 3]] # 每项依次为 QE、EPW 模式

[stages."9.epw-path-coupling".epw_g]
fsthick = 100.0 # eV，覆盖所选态，不修改既有 Wannier 能窗或原生平均方式

[stages."9.epw-path-coupling".qe_g]
tr2_ph = 1e-16

[stages."9.epw-path-coupling".nesting]
nkf = [12, 12, 12] # 独立电子积分网格；示意值不是收敛结论
fsthick = 0.4 # eV
degaussw = 0.1 # eV，单次调用一个展宽
```

所有坐标、网格、采样和展宽必须有限、合法，比较带号及模式为正整数，不静默接受未知字段。旧配置没有第 9 步时不要求它存在。科学输入保持原生参数名；程序内部控制模型只读、点文件、`prtgkk`、`nest_fn`、原生 q 筛选重建和 `nsmear=1`。第 9 步两 EPW 调用分别渲染，禁止沿用矩阵元单 k 给嵌套积分。

## 目录与接续

```text
run/
├── 1.qe-scf/                     # QE 直接来源，只读消费
├── 6.epw-coarse/                 # 唯一粗模型，只读共享
├── 9.epw-path-coupling/
│   ├── epw-g/                    # 独立输入、合并 out、临时 out 与点文件
│   ├── qe-g/                     # 独立 SCF 副本、PH 路径响应与矩阵元
│   └── epw-nesting/              # 独立密 k、q 路径、原生筛选与日志
├── epw-state/9.epw-path-coupling.log
└── results/9.epw-path-coupling/   # 数值表、两张图与必要重绘数据
```

各分支沿用任务脚本、合并 `.out`、Slurm 日志和 `.jobs`；子任务回执进入同一阶段可读记录，不新增协作状态库或全局调度层。只保留一份粗模型，分支不写共享来源；密度／原始波函数仍实际复制，但不核验存在、集合、大小或内容。

## 数据与图

矩阵元原生解析保存程序／版本、实际 k、q、带号、自旋、模式、原生 `|g_sym|` 及表头定义。识别旧七列与新自旋／复数分量列格式，核对列数，但只转换绘图所需列；不解析、保存或比较电子能量、声子频率、未平均／复数分量，不重建简并组。保留完整打印带窗的行集合，拒绝重复、缺行、错误对象、截断和所需数值非有限。原始 `.out` 原样保留。

双方实际坐标转换到同一物理路径，保留分段与重复端点；输出各自原生采样，严禁序号缩放、补零、插值对齐。叠图 QE 实线先绘、EPW 虚线后绘，图例包含所选对象。所有合法原生耦合值原样绘制，包括零值；不依据电子能量或声子频率过滤、断线或阻止出图，只按物理路径分段。

嵌套保存实际 q、原始累计值、程序版本、原生单位标签、密 k 网格、费米来源、窗口、展宽和归一化说明。DFTFlow 不擅自归一化或转换原生数值。数值表和重绘数据须足够在科学程序不可用时复现两图；不复制大模型进入 results。

## 状态与错误

准备、提交中、未知、运行、科学完成、核验失败和绘图失败使用现有记录设施，三分支分别判断；绘图不能决定科学成功。默认不自动重试失败图，显式 `--plot` 恢复。

失败分支不删除成功分支、上游或未知内容。模型保护覆盖第 6 步重算和第 9 步消费双方；未知回执或活动作业不得被覆盖。错误和帮助使用英文，明确编号阶段和子任务。没有通过所需路径、对象或数值完整性检查时，不能只因 Slurm 退出成功或图片存在就宣称完整交付。

## 结果包版本与兼容

新导出使用 schema_version=2；矩阵元 CSV 为 `point,segment,distance_2pi_alat,q1_crystal,q2_crystal,q3_crystal,ibnd,jbnd,spin,mode,g_sym_meV`，JSON 行为 `ibnd,jbnd,spin,mode,g_sym_mev`。嵌套数值契约不变。读取旧 schema_version=1 时忽略能量、频率、频率状态、复数分量和声学阈值；原生路径、对象与耦合数值仍核验。兼容读取不回写旧科学数据，不声明物理同态、平均空间一致或稳定性。

## QE 调用段作为可选开关

保留上述 `qe_g` 表时启用直接 QE 分支，`qe_points_per_edge` 必填且在 1～100000 内。删除整个 `[stages."9.epw-path-coupling".qe_g]` 表及其字段时关闭该分支，此时 `qe_points_per_edge` 可省略；只删除表头会令 `tr2_ph` 落入前一个表，不能这样关闭。空表仍视为启用，会报告缺少 `tr2_ph`。EPW 与 nesting 表仍必填，不使用额外 `enabled` 参数。

关闭时目录只需 `epw-g` 与 `epw-nesting`，结果只需两份数值包及两图；`matrix-elements` 图中只出现 EPW。已有 `qe-g` 工作目录／数值包保留但不读取、不叠加。`band_pairs` 和 `mode_pairs` 格式不变，单侧图使用 EPW 带号及每对的第二个模式。恢复和重绘沿用当前配置；启用时依旧严格要求 QE 成功，活动／未知旧 QE 回执不能被配置关闭绕过。

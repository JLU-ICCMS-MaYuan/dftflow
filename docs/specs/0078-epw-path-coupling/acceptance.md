# 第 9 步验收记录

**当前 Issue**：[Gitee 0078 / IKWRVF](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRVF)。历史来源为 GitHub #78，数字目录保持。

**日期**：2026-11-20。源码实现、测试、真实科学执行和固定安装入口分别取得证据；本文件不替代平台协作状态。

## 真实 MgB₂ 小规模路径

输入保存在忽略目录 `docs/local/0078-stage9-validation/input-stage9.toml`；原有 `examples/MgB2/ubuntu/input.toml` 未被本任务改写。固定初始 k=Γ，QE 带对 `(7,7)` 对 EPW `(3,3)`，排序模式 8。实际 Wannier 输入排除了 QE 第 1～4 带，Γ 点所选电子和 E2g 声子子空间均为双重简并；选择一条代表曲线，原生平均仍包含完整子空间。

QE 路径为 Γ、M 两端点，EPW 路径及嵌套增加中点 `(0.25,0,0)`。嵌套电子网格 12³，Gaussian 展宽 0.1 eV，`fsthick=100 eV` 为宽能量筛选窗，保证原生执行全部请求 q 点；它不是 Gaussian 展宽，也不是 Wannier 拟合窗。没有自动扫描、插值质量阈值或网格收敛声明。

一次 `epw_wannier -c "docs/local/0078-stage9-validation/input-stage9.toml" --stage path-coupling -s` 提交：

| 作业 | 子任务 | 实际科学程序 | 结果 |
|---|---|---|---|
| 156 | epw-g | EPW 6.1，12 MPI | 3 个 q 点、675 条矩阵元记录，完成并通过核验 |
| 157 | qe-g | QE PHONON 7.5，12 MPI | 2 个 q 点、2592 条记录，原生 `JOB DONE`、响应收敛并通过核验 |
| 158 | epw-nesting | EPW 6.1，12 MPI | 3 个 q 点，实际日志确认均匀 12×12×12 k 网格和 0.100 eV Gaussian 展宽 |
| 159 | finalize | 串行 Rust 收尾 | 三项分别核验，自动完成两图，阶段与绘图均为 completed |

三项科学任务都使用原有 launcher 和 Slurm header，OMP／MKL=1；收尾不是 MPI 科学计算。复用已有 SCF 保存数据、第 2 步 XML 的费米能和第 6 步粗模型，没有调用 PW 重算第 1／2 步、重建粗模型或运行第 7／8 步。PH 内部必要的 k+q 电子态求解属于本次直接路径响应。

## 真实数值与独立核对

| q（晶体坐标） | QE `g_sym`，meV | EPW `g_sym`，meV | 原生嵌套值 |
|---|---:|---:|---:|
| Γ `(0,0,0)` | 332.1137829 | 332.2289825 | 258.808 |
| `(0.25,0,0)` | 未新算参考 | 0.000002707880946 | 37.3414 |
| M `(0.5,0,0)` | 182.0402474 | 167.7855014 | 53.8582 |

不为中点补算或重采样 QE 数据，也不把端点连线当成中点参考。排序模式号不等于已经做了沿整条路径的本征矢分支跟踪；中点数据原样保留，不能凭图判断整个模型已收敛。

Γ 点 EPW 对应 8 个原始模长的独立 RMS 为 332.2289824627048 meV，与原生平均值相差约 3.73e-8 meV。QE 同样 8 项的 RMS 为 332.11378292298843 meV，与原生值在打印精度内一致。这些检查使用真实原生日志／导出数值，不是替身的物理参考。

实际 QE 日志为无自旋列的现代十列格式，EPW 为十列；两者原始模长、平均模长、实部和虚部分别按表头读取。保留现代十一列及旧七列协议回归。QE 的 M 打印为笛卡尔 `(0.5,0.2886751,0)`，EPW 为晶体 `(0.5,0,0)`；两边核验同一物理点。

嵌套数值保留 EPW 原生结果与 `[Adimensional]` 标签，不做归一化或单位换算；图轴明确为原始值。不能仅凭原生标签推断数学无量纲。

## 科学数据与图

结果在 `examples/MgB2/ubuntu/run/results/9.epw-path-coupling/`：三份 CSV、三份轻量 JSON、两份图数据及两图各 SVG／PNG／PDF，共 14 个文件。没有复制大模型到结果目录。

明确选定的 SCF／NSCF XML、模型晶格、粗模型科学日志、Wannier 窗口元数据核对未改写，EPC 模型时间戳未变化；密度和原始波函数没有进行存在性、大小、内容、哈希或集合核验。科学调用与来源证据保存在 `docs/local/0078-stage9-validation/`。这里不声称对免核验载荷做过完整性证明。

两张 PNG 已实际查看，第一版发现纵轴标题与科学计数刻度遮挡，随后只调整 SVG 左边距；固定入口安装后的重绘已复核通过，科学数值不重算。

## 软件回归与基线边界

主审先加入失败回归，复现 `f2` 不兼容、QE 缺少 `fildvscf`、六方晶格坐标混用和把代表曲线误当成截断平均组四项问题，修复后 12 个单元和 9 个公开 CLI 回归通过。随后增加后续 q 的 k 不一致、非立方积分网格、首分支已终止但其他读者仍活动等证明回归，纳入最终检查。

旧 `three_stage_execution` 基线实跑为 75 通过、106 失败、2 跳过；106 个失败名与最初候选代码旧用例逐项相同。`native_interpolation` 的 3 项和 `nscf_grid_contract` 的 1 项失败也在独立未改代码基线逐名复现；这些失败不算通过。

整包检查又发现 17 项受影响进程回归：原因是候选给粗模型输入额外写了默认 `prtgkk=false`，与原有严格输入核对不一致。已在输入产生处移除这一无关设置，保留原核验及第 6 步分支默认关闭打印；针对性复测连同 11 项第 9 步 CLI 共 28 项全部通过，实际命令与日志在本地验收目录，不通过忽略字段或降低断言放行。

主工作区 `superconductivity_plot` 中两个依赖本地真实旧资料的用例因所需文件缺失失败；无该本地目录的隔离工作区会提前返回，因此不能把隔离目标返回成功当作这两个真实资料检查已经通过。它们不作为第 9 步科学验收依据，也没有为它们伪造旧计算文件。

最终第 9 步单元目标 13 项通过；受影响的 17 项旧进程回归与 11 项第 9 步 CLI 合计 28 项全部通过；共享绘图格式目标 8 项通过。全量命令、具体结果、失败名及比较日志均保存在忽略目录，不宣称整仓库全绿。

## 独立审查

Codex 执行器和 Claude 只读审查均经用户指定的 Delegater 调用。主审逐项回读初报：活动角色检查实际循环全部角色、固定 k 实际逐表验证、密 k 网格只在单 k 分支删除，三项初报为误读而非修复；离线重绘不能改成再次要求上游模型。增加相应证明回归，保留已存在的正确逻辑。

质量覆盖意见成立：第 9 步 QE 调用不再允许单独覆盖 `amass`，沿用 SCF 质量。其余有关临时目录、空曲线、前缀的初报已有对应保护，未添加猜测性警告或任意能量阈值。Claude 续接回读当前源码后为 PASS；其没有运行测试或科学程序，不能替代上述实际验证。

## 固定入口与发布

实现提交为 `65787846`。`bash "scripts/build-native.sh" build --release -p epwflow --bins --locked` 成功，覆盖 `bin/epwflow/` 的 `epw_phonon`、`epw_wannier`、`epw_superconductivity` 和 `epw_clear`；没有创建版本目录、编译版本记录或旧命令备份。

已安装 `epw_wannier` 对本次真实验证配置的 `--check`、重复 `-s` 复用和 `--plot` 均返回 0；科学日志内容与 `.jobs` 回执完全不变，没有新增科学执行。重绘后两张 PNG 已实际查看，纵轴标题与数值刻度不再遮挡；SVG／PNG／PDF 均保留。

完整高对称路径配置最初准备在忽略目录 `docs/local/0078-stage9-validation/input-full-path.toml`，沿用原八阶段科学设置，通过固定入口 `--check`，没有提交完整路径计算。随后按用户要求将第 9 步设置合并到 `examples/MgB2/ubuntu/input.toml`，删除独立附加段文件，使用统一完整输入；原有第 1～8 步科学参数保持不变。合并后的完整输入也通过已安装入口的 `--check`；TOML 参数对比、README 命令语法和相关本地链接检查通过，未新增科学作业。

Gitee 已关联 IKWRVF；未推送源代码，Issue 指向远程 Spec 的实际访问核验仍未完成，不关闭平台 Issue。原软件历史失败及依赖本地资料的失败不算通过，不能把本次局部和真实验证表述为整仓库全绿。

## 2026-11-21：忠实绘图范围调整与完整路径复用验证

本节对应用户已确认的 FR-003／004／014、SC-001～003／005／006 和 T018～T021，替代早期将电子态简并组、打印精度和声子频率作为绘图门槛的实现约定；前文 2026-11-20 的小规模科学验收保留历史事实。

### 先失败与修复

新增两个解析回归，在旧实现上分别以 `invalid native number not-read` 和 `printed electronic energies cannot resolve the selected degenerate group` 失败；新增公开 CLI 回归也在旧实现上因读取不需要的能量列失败。修复后，解析只转换带号、自旋、模式及原生 `|g_sym|`，不转换能量、频率或未使用复数分量，不重建简并组、不比较双方平均空间、不按频率删点或断线。原生零值照画，曲线只按物理路径分段。

新包版本 2 只导出绘图需要的矩阵元字段；旧版本 1 的额外字段自动忽略。回归实际覆盖负频／零频／近零频率下的零与非零耦合点、旧包中的旧频率状态与阈值、不同电子能量／平均空间，以及科学程序、结构、路径和模型离线后的重绘。旧核验失败但科学完成的分支可重新核验并清除过期 Failure，不重新提交科学任务。

### 本轮软件验证

```bash
bash "scripts/build-native.sh" test --release -p epwflow --test path_coupling --test native_outputs --test flat_stage_config --locked --jobs 6
bash "scripts/build-native.sh" test --release -p epwflow --test three_stage_execution path_coupling_0078 --locked --jobs 6
bash "scripts/build-native.sh" build --release -p epwflow --bins --locked --jobs 6
```

- 配置 7 项、原生输出 12 项、第 9 步解析 15 项：共 34 通过、1 既有跳过。跳过项为要求 `EPWFLOW_REAL_FINE_CONFIG` 的 EPW 6.1 细网格读取，不计为通过。
- 第 9 步公开 CLI／分支／重绘回归 13 项全部通过，包括旧能量核验失败的完成分支重新导出且科学调用／提交次数不增加。
- release 构建成功，覆盖固定 `bin/epwflow/` 四个命令，四个已安装命令 `--help` 返回 0。没有创建版本目录、旧命令备份或修改原生 QE／EPW。
- 本轮只运行上述关联回归，不重跑前文已记录存在历史失败的整仓库测试，不宣称整仓库全绿。

### 已有真实完整路径的导出与出图

使用 `examples/MgB2/ubuntu/input.toml` 和此前已完成的三个科学分支，运行已安装入口：

```bash
bin/epwflow/epw_wannier -c "examples/MgB2/ubuntu/input.toml" --stage path-coupling -s
bin/epwflow/epw_wannier -c "examples/MgB2/ubuntu/input.toml" --stage path-coupling --plot
```

第一次调用仅复用并重新核验导出；本地验证进程另设拒绝 `sbatch` 的 PATH 守卫，未发生提交尝试。第二次只从保存包重绘。未执行新的 PW／PH／EPW 科学计算，也未改原生输入、模型、窗口、展宽、带对或模式。

| 分支 | q 点 | 原生数值核对 | 曲线点 |
| --- | ---: | --- | ---: |
| qe-g | 39 | 50544 条矩阵元的 JSON／CSV 值逐条与原生日志一致 | 39 |
| epw-g | 183 | 41175 条矩阵元的 JSON／CSV 值逐条与原生日志一致 | 183 |
| epw-nesting | 183 | 全部原生嵌套值一致 | 183 |

矩阵元图 QE `(7,7)` 实线先绘、EPW `(3,3)` 虚线后绘，均为模式 8，双方各自全部路径点保留；完整打印表中的 91719 条耦合值没有重算、重采样或修改。真实所选曲线没有原生零值，零值保留由端到端回归单独覆盖，不将不存在的零点计为真实样本。

两图均生成 SVG／PNG／PDF。实际查看了矩阵元 PNG 和 PDF 渲染，原生采样及两侧曲线均存在；原路径不连续段之间保留分段。明确选择的 21 份原生输入／输出、点文件、上游状态与 `.jobs` 回执 SHA-256 前后一致；没有读取或核验电荷密度和原始波函数。阶段主状态和三个科学分支均为 completed，原失败 Slurm 收尾作业的历史回执保留，不冒充其原作业重新成功。

原始执行日志、验证脚本、逐点核对摘要及 PDF 渲染留在忽略目录 `docs/local/0078-native-plot-20261121/`，核心摘要为 `verification.json`、`unit-tests.log`、`stage9-tests.log`、`build-install.log`、`installed-existing-data.log`、`installed-redraw.log`。结果仍在 `examples/MgB2/ubuntu/run/results/9.epw-path-coupling/`，不把计算数据加入 Git。

### 文档与发布边界

已更新既有 Gitee 0078 的需求、异常边界和验收，回读确认正文一致并保留唯一 `type-feature`；Spec、Plan、研究、契约、任务、核对表、使用说明、Overview 及现有流程图同步。当前实现删除不需要的解析与核验，复用原有绘图／恢复链，不新增物理判断开关或第二套计算流程，符合 KISS／YAGNI；新旧包共享读取和绘图路径，避免重复维护。

上述验证只证明原生数值的忠实导出和绘制，不证明物理同态、平均空间一致或网格收敛。仅自动提交本任务文件，不推送；Gitee 远程 Spec 发布访问核验仍未完成，因此 Issue 保持开放。

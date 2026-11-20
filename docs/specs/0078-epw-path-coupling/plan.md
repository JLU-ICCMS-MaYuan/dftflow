# 实施计划：第 9 步路径电声分析

**历史 Issue**：[GitHub #78](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/78)。

**当前 Issue**：[Gitee 0078 / IKWRVF](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRVF)。2026-11-20 通过平台 API 核实标题、正文需求和开放状态；历史数字目录保持。

**基线**：[已确认规格](spec.md)、[研究](research.md)、[契约](contracts.md)。用户已答复“确认，开始实施”。

## 外部变化与实现范围

在 `epw_wannier` 增加可选 `--stage path-coupling`。一次提交协调 `epw-g`、`qe-g`、`epw-nesting` 和必要收尾，分别恢复有效子任务，交付两张图及原生数值表。默认阶段仍为 coarse；旧八阶段配置无需增加第 9 步。

配置继续使用原生科学名称，新增可选 `[stages."9.epw-path-coupling"]` 的三个调用子段和对应 workflow；具体字段见契约。矩阵元固定可配置单 k，嵌套另用显式密 k 网格。一个编号目录内部包含三个子目录，不拆成新的多个编号阶段。

## 现成组件与职责

- 阶段注册、默认目标、路径及状态：扩展 `foundation/{stages,program,layout,readable_state,workspace}.rs`，检查全部枚举匹配与阶段遍历；没有第 9 步配置时不能让旧工作区查询或键计算失败。
- 配置：复用 `foundation/native_config*.rs` 的读取、往返和原生字段校验，在第 9 步边界解码可选调用，不让其参数污染第 6～8 步。
- 科学模块：新增 `epwflow/src/path_coupling/`，按输入、原生表解析、结果选择、绘图和分支执行划分小文件，不复制 QE 结构或路径解析器。
- EPW：复用粗模型直接接续和 `EpwConfig` 渲染；只读链接模型，每分支独立 out、点文件和原生 q 筛选。`selecq.fmt` 由 EPW 生成，DFTFlow 不手写。
- QE：从 SCF 保存数据准备独立副本，使用共享 PH 输入与运行器；验证所选 k 在实际可用电子采样内，路径 q 坐标按倒格转换，直接执行 PH。缺少可用 k 明确停止，不能改为 Γ 或先重算上游。
- 分支调度：复用第 6 步的回执、目录保护、原生进程和 Slurm 提交方式。分支可独立提交；收尾等待已提交任务退出并分别核验，失败保留成功分支。
- 绘图：复用 `qf-plot` 的格式、字体和保存设施。使用独立轻量图数据表达矩阵元与嵌套曲线，不强塞进电子 DOS 组合图契约。

## 物理与失败边界

原生表头识别新旧 QE／EPW 列。保存完整被打印带／模式表再选取用户声明的对应对象，验证完整简并组，模长为原生平方平均后开方；日志精度不足以消除组歧义时报告不可比较，不靠近邻能量自动宣称同态。不设插值质量阈值。

嵌套每次原生调用一个展宽，保留原生值、版本及标签，不改称归一化响应或猜测单位。全部请求点须有可核验结果；筛除或缺点不能补零。虚频和近零模式记录状态并断开无效比较曲线。

工作区活动检查必须在第 6 步覆盖与第 9 步读取两个方向生效，覆盖提交中、未知和运行态。只验证当前任务的直接数据；不新增历史指纹、大矩阵哈希或密度／波函数检查。科学失败、核验失败和绘图失败分别记录，不自动重试图。

## 执行隔离

主工作区已有 `examples/MgB2/ubuntu/input.toml` 的用户改动，不暂存、提交或覆盖。写模式执行器放入仓库同级的临时 detached worktree，不创建或切换分支。只把本 Feature 的差异引回 master；测试构建缓存隔离，科学来源保持只读。执行器不提交、不推送、不启动真实科学任务或覆盖公开安装，最终由主会话核验、构建和提交。

## 测试节奏与验收

执行器全部改动完成后运行一次关联快测，不在编码中反复跑全量测试。新增测试覆盖日志列、缺点与截断、错误对象／简并组、单 k 与密 k 分离、分支恢复、共享模型保护及无科学程序重绘。关联命令：

```bash
bash "scripts/build-native.sh" test -p epwflow --test flat_stage_config --test native_outputs --test three_stage_execution --locked
```

新增独立测试目标随实现纳入一次关联检查。局部失败最多三轮针对性修复，不能删除、忽略或放宽测试。最终统一运行：

```bash
bash "scripts/build-native.sh" test -p epwflow -p qeflow --locked
bash "scripts/build-native.sh" test -p qf-plot --test formats --locked
bash "scripts/build-native.sh" build --release -p epwflow --bins --locked
```

主会话独立复测新增快测、审查代码和测试是否越界，再做小规模真实 MgB₂ 路径验证及图像实看。真实任务按本机 12 MPI、OMP／MKL=1 运行，明确输入和实际调用；不以替身测试或图片相近证明科学精度。构建成功覆盖固定入口，活动科学任务不得为发布被中断。

## 文档与关闭

逐项记录 [Tasks](tasks.md) 证据并执行收敛。实现后用 Overview Skill 更新当前功能说明，补根 README、模块手册和独立第 9 步 MgB₂ 使用说明，不能改动用户现有 TOML。当前平台为 Gitee，历史 GitHub #78 链接和数字目录保留；本功能迁移链接为 [Gitee 0078](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRVF)，Spec 远程链接保持未发布说明，不自动推送。科学、文档、迁移或远程链接关闭门未通过时，不宣称平台事项已经关闭。

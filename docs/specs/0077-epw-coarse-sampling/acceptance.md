# 第 6 步验收记录

## 本地实现与安装

实现提交：`3dfcccff`（本地，未推送）。固定命令对应已验证的 Rust 源码；真实运行输入保留了用户未提交的能窗和第 4 步 DOS 设置，不能将这些机器参数描述为已经纳入 Git。

GitHub Issue：[#77](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/77)，父级 #7，唯一类型 type:feature。代码和文档已按用户最终确认的双子目录方案实现，固定入口已重新编译覆盖。未推送分支，远程 Spec 链接待发布及验证，Issue 保持打开。

生产代码只调整 DFTFlow；本机 EPW 6.1 继续使用既有已修复的原生程序，没有在本 Feature 修改 QE／EPW 上游。第 7／8 步程序逻辑未改，本机示例细网格按用户明确答复改为 k=12³、q=6³。能窗和第 4 步 DOS 网格的用户既有未提交修改保留。

## 真实 MgB₂ 结果

| 作业 | 任务 | 原生结果 |
|---|---|---|
| 134 | 粗模型 | EPW 6.1、12 MPI、单线程，interpolate=false；正常结束，原生墙钟 3m12.59s，没有进入密细网格 |
| 138 | phonon-band | epwread=true，仅 Γ 电子点；183 个路径 q 点，12 MPI，退出 0 |
| 139 | phonon-dos | epwread=true，仅 Γ 电子点；12³=1728 个均匀 q 点，12 MPI，退出 0 |
| 140 | 收尾 | afterany:138:139；核验并交付数据、组合图和衰减图，退出 0 |

138 与 139 在 22:33:15、22:33:16 分别提交，没有相互依赖。本机仅 12 个可分配 CPU、各任务申请 12 CPU，因此由 Slurm 排队执行；没有降为 6 MPI 或超配。跨进程替身回归以双向进入屏障证明两个 worker 不持整工作区锁。

根模型完成后，两个重读分支均没有“irreducible q point #”粗网格计算段。共享矩阵 SHA-256 在重读前后相同；上游第 1～5 步 Stage 块完全相同，未重算 QE SCF／NSCF／PH 或 Wannier。

## 独立数据与 EPC

- epw_phband.dat：183 条 q 点记录，每条含段编号、距离、3 个 q 坐标和 9 个频率；与原生 meV 输出按现有常数换算后一致，误差低于原生输出精度。
- epw_phdos.dat：501 个频率采样；仅使用 1728 个均匀 q 点的 9 个振动模式。数值积分为每原胞 8.99999999994552 个振动态。
- 路径原生日志有 183 个 EPC 表、41175 条有限矩阵元记录；均匀网格有 1728 个 EPC 表、388800 条记录。两者均存在非零耦合，不是只有表头或伪零填充。
- 最大原生 |g| 分别约 478.1333、456.3422 meV；这里只是 g(Γ,q)，不构成完整电子网格 EPC、λ 或超导验收。
- 子目录各有独立 out，只以 ../../out/MgB2.epmatwp 指向同一模型；元数据和 .ukk 通过相对链接读取。

## 绘图与恢复

声子 PNG、衰减 PNG／SVG 和 PDF 已做视觉核验，保留 QE 原生采样与 EPW 原生采样、QE 实线和 EPW 虚线。旧衰减 PDF 在系统字体回退中丢字，现复用既有内置 DejaVu 转换器；重绘后标题、刻度和轴文字完整，不改变科学数据。

重复公开 -s 与显式 --plot 后，科学日志内容／时间戳和阶段作业回执不变，没有新增科学作业。缺失独立数据重建、点表篡改拒绝、脚本准备不删除旧结果、单分支失败恢复、部分提交及导出失败保留科学结果均由进程回归覆盖。

第 7 步既有“只读粗模型”读取契约回归通过，两个真实 EPW 6.1 重读任务也已使用同一原生模型读取分支。未启动第 7／8 步科学计算，不将本次结果作为其完整验收或网格收敛结论。

## 测试与限制

- 第 77 项独立进程回归：12 通过，0 失败，涵盖精简输入删除旧 comparison 别名的真实边界。
- 最终库测试：111 通过，4 项既有 ignored；ignored 不计为通过。
- 第 73 项电子并行回归：11 通过。
- 前六阶段自动出图清点：1 通过；PDF 字体修复后再次通过。
- 扩大的 coarse 检查：11 通过、7 失败。7 个同名同因失败与已保存的 667b5da7 基线原始日志逐项一致，主要是旧夹具缺失前置 SCF／NSCF，另有旧驱动失败断言；本轮没有修复或跳过这些测试，也没有声称全套测试通过。
- 本次没有执行独立网格收敛、完整 λ／α²F、Tc 或科学误差门验收。

## 2026-11-20 日志输出要求变更

用户补充要求粗网格插值继续计算电声耦合矩阵元，但不关心逐点矩阵元表格，因此两个重读分支使用 `prtgkk = .false.`。固定入口已重建，#77 的 12 项进程回归确认两个分支输入均为 `.false.`，并继续生成独立声子结果；EPW 电声耦合计算未关闭。

## 2026-11-20 `selecq.fmt` 原生生产职责变更

用户要求 `selecq.fmt` 由 EPW 原生程序产生，不再由 epwflow 预先写入。EPW 6.1 源码审计确认：`selecqread = .true.` 且文件缺失时直接报错；`selecqread = .false.` 时，EPW 从 `filqf` 加载实际 q 点，根据 `fsthick` 选择并写出 `selecq.fmt`。

当前实现已将两个分支输入改为 `selecqread = .false.`，`write_points()` 只生成 `kpoints.dat` 和 `qpoints.dat`，不再生成 `selecq.fmt`。收尾阶段仍核对 EPW 生成的文件数量、完整网格数和编号，以拒绝 q 点缺失或点序错误。

对应回归要求：分支启动前不存在 `selecq.fmt`；原生替身执行后生成该文件；实际输入同时保留 `filqf = 'qpoints.dat'`、`fsthick = 100.0` 和 `prtgkk = .false.`。该行为由 `coarse_0077_model_then_independent_restarts_and_separate_exports` 进程回归覆盖。

固定入口 `/home/mayuan/code/dftflow/bin/epwflow/epw_wannier` 已重新发布；`epw_wannier -c examples/MgB2/ubuntu/input.toml --stage coarse --check` 返回 `operation_status: ok` 与 `workflow_status: configured`。验证命令如下：

- `cargo test --release -p epwflow --test three_stage_execution coarse_0077_ --locked -j 2`：12 通过；
- `cargo test --release -p epwflow --lib --locked -j 2`：111 通过、4 项既有 ignored；
- `cargo test --release -p epwflow --test interpolation --test qe_data --locked -j 2`：28 通过、1 项既有 ignored；
- 固定入口配置检查通过；`git diff --check` 通过。

为补足原生证据，在 `/var/tmp/dftflow-epw-native-selecq-uvqWX5` 隔离复制 `phonon-band` 模型，删除旧 `selecq.fmt`，保留 `qpoints.dat`，将输入改为 `selecqread = .false.`，使用 EPW 6.1、12 MPI、`-nk 12` 实际运行。EPW 日志报告 `Using q-mesh file: qpoints.dat`、`We only need to compute 183 q-points`，并在无预置文件的情况下写出新的 `selecq.fmt`（第一、二行为 183，编号从 1 到 183），生成 `phband.freq`，退出码为 0，原生墙钟约 1.46 s。共享 `MgB2.epmatwp` 与原目录旧 `selecq.fmt` 未被修改。

## 本地证据

docs/local/0077-coarse-parallel/ 保存进程与库日志、原始提交记录、共享矩阵和上游不变性证明、重复调用证明，以及 7 项基线错误的逐项比对。运行实体和正式数据位于 examples/MgB2/ubuntu/run/。不把计算数据、赝势、编译制品或临时验收记录加入 Git。

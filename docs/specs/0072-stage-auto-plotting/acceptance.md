# 各阶段自动绘图验收记录

## 当前结论

2026-11-17 自动绘图功能复测通过；远程发布／关闭门待完成。按用户后续指令，B02 改为第 5 步电子对比、第 6 步声子对比及衰减；B03 改为仅补当前阶段图片。不能将旧边界下的失败直接记成已修复，测试已按新边界重新断言。

## 本轮新增发现与修复

真实 SCF 初次作业 17 正常结束，但公开 `--stage scf -s` 只提交原生 PW 脚本，科学完成及图片仍待后续 CLI 推进。初始隔离测试的辅助器反复推进掩盖了这一遗漏。

已修改 `program::dispatch` 的准备／提交分派，将 SCF、NSCF 与 Electronic～Coarse 一起交给阶段分配入口。新探针检查真实生成脚本必须含 `--allocated-stage`、阶段分配状态必须为 submitted，再执行一次脚本，不能通过辅助器多次推进凑成成功。

加强断言随后检出前两步阶段脚本与原生任务的 `scf.sh`／`nscf.sh` 同名覆盖。已将前两步阶段脚本改为 `stage-scf.sh`／`stage-nscf.sh`，原生文件名保持原样；测试同时检查阶段脚本内容和持续写入的 Slurm 日志 inode 不变。作业 18 在此中间版本完成 SCF 并自动绘图，但因脚本覆盖问题不作为最终交付验收，另建新目录验证。作业 17 的原始目录保留；最终真实验收另建目录。

## 第 6 步真实格式兼容修复

作业 25 的粗网格原生 EPW 成功结束，科学完成标记有效，衰减图生成；声子对比绘图因将 `crystal.fmt` 倒格矩阵固定读作第五行而失败。实际 EPW 的列表定向矩阵输出分成三行。

已按原生格式的前四个标量、九个实格值、九个倒格值读取数值前缀，不依赖换行，保持原坐标顺序。单测覆盖打包／分行等价、截断和非有限数拒绝；六阶段集成替身改为分行输出。实际解析矩阵与 QE XML 最大差 `3.9968028886505635e-15`。

作业 26 用 `--resume -s` 复用作业 25 的粗网格，执行缺失的声子比较并生成图；SCF、NSCF、Wannier 和粗网格科学输入／日志 SHA-256 均与恢复前一致，未重算这些已完成科学任务。恢复验证的是故障后的派生交付，并不声称作业 25 首次全通过。首次图像检查对衰减单图设置了过高的尺寸下限，已按原生尺寸完成解码核验，未修改图片样式或重复提交科学作业。

## 验证证据

完整作业结算另见 `all-real-job-completions.log`：17～26 的 10 个调试／验收作业合计 318 节点秒；其中 25 为绘图失败，其余 completed。最终工作区 20～26 共 265 节点秒。

本地完整日志位于 `docs/local/0072-stage-auto-plotting/retest/`，原始科学数据位于 `test_auto/MgB2/local_run/`，均不随 Git 提交。

- 初始调整边界后的临时探针：`probes.log`，7 通过、0 失败；临时目标已移除。
- 探针落入现有夹具后的首次运行：`permanent-tests.log`，7 通过、0 失败。该版尚未严格检查 SCF／NSCF 分配脚本，不能替代最终复测。
- 最终加强版：`final-tests.log`，7 通过、0 失败、0 忽略。`crystal-unit.log` 的格式解析单测通过；`wrapped-integration.log` 的原生分行矩阵六阶段集成 1 通过、0 失败。
- 构建与固定入口：`release-final.log`、`published-verification.json`，以最终构建核对为准。
- 真实六阶段：`real-progress.log`、`real-results.json`、逐阶段提交及 `scontrol` 日志，以实际完成记录为准。本机数据库记账关闭，直接保存控制器作业终态、退出码、12 CPU 分配证据；不修改系统记账设置。

## 需求与探针对应

| 要求 | 证据及判据 |
| --- | --- |
| FR-001／002、SC-001 | 当前阶段范围图 PNG 解码、尺寸、300 DPI；SCF／NSCF 分配脚本直接运行阶段 CLI |
| FR-003／004、SC-002／003 | 六阶段清单与真实电子／声子组合图；PDOS 部分失败仍保留范围及能带／总 DOS 图 |
| FR-005／006、SC-004 | Wannier 两个电子能窗的组合图；Coarse 声子组合图与衰减图，不要求两步各自完整四类 |
| FR-007、SC-005 | Electronic／Phonon PNG 目标置为目录触发真实写入失败，核对科学完成标记为 completed；绘图／作业非零单独保留 |
| FR-008、SC-005 | 只有 SCF 范围报告的目录，通过公开 `--plot --results` 恢复 PNG |
| FR-009、SC-006 | SCF／NSCF 当前缺图重建时科学调用计数不增加；NSCF 不补上游 SCF 图 |

## 真实六阶段结果

最终目录：`test_auto/MgB2/local_run/0072-stage-auto-plotting-20261117-03/`。

| 阶段 | 作业 | 最终结果 | PNG 数量 |
| --- | --- | --- | --- |
| SCF | 20 | completed、退出 0；10 次迭代收敛，自动出图 | 1 |
| NSCF | 21 | completed、退出 0；完整均匀网格，自动出图 | 1 |
| Electronic | 22 | completed、退出 0；图参含 Mg、B 元素 PDOS | 3 |
| Phonon（index） | 23 | completed、退出 0；同作业内 PH、后处理及绘图 | 1 |
| Wannier | 24 | completed、退出 0；近费米能与全能窗电子对比 | 2 |
| Coarse | 25 → 26 | 25 科学计算成功但绘图失败；26 复用恢复后 completed、退出 0 | 6 |

共 14 张 PNG 全部解码；已实际查看正常电子 PDOS、电子对比及声子对比图，QE 实线与 EPW 虚线、能窗和坐标可见。小网格图中存在比较差异，未将图像产出视作插值精度或收敛验收。

## 真实计算边界

新目录使用当前 Ubuntu MgB₂ 小网格输入，原有物理参数保留；所有支持 MPI 的科学调用使用 12 路，OMP／MKL 线程为 1。输入、结构、赝势路径改为明确绝对路径；不覆盖已有示例或历史计算。科学计算、核验与出图逐阶段等待后再推进。

本轮只验收自动绘图和流程，不宣称网格收敛、Tc、完整超导计算或全部三种 PH 模式的真实验收。原始电荷密度／波函数不进行哈希、大小、存在性或文件集合核验。

## 原有回归与失败状态边界

前一轮较宽回归执行部分为 160 通过、1 失败、9 忽略，并在 `native_interpolation::fine_rechecks_actual_windows_in_hash_consistent_legacy_coarse_manifest` 的既有测试取空值处停止。本轮专项结果不改写该记录，不称为全套回归通过；未做旧提交对照，不将其归因于 0072。

B01 修复保住科学完成标记。PNG 失败时派生后处理仍可返回非零，Slurm 作业可能 failed；不把科学 completed 与整份作业成功混为一谈。用户修复绘图目标后应显式重绘。

## 文档与关闭条件

父级 Spec、三程序契约、根 README、Overview、当前 Spec／Plan／Tasks／Quickstart 一并回写。Issue 状态以 GitHub 为准。

- [x] 最终专项探针通过。
- [x] 新目录真实六阶段完成，Coarse 恢复经过及证据单独记录。
- [x] 最终 release 与公开固定入口逐字节一致，四个帮助入口通过。
- [x] 本次提交只包含当前修复、探针和验收回填；另一路已用 `83e2866d` 保存此前文档及用户输入／赝势改动，本次不重写该提交。
- [ ] Issue 与远程 Spec 双向链接有效及远程 Documentation Impact 完成；原生父子关系已核对为 #8 → #72。

远程 Spec 发布需要 Git 推送授权；本轮用户授权包括复测、文档、安装、真实验证与关闭 Issue，未单独授权 `git push`。未满足远程链接门前保持 Issue 开放，不为关闭擅自推送。

## 2026-11-19：八阶段 `--plot` 现场重绘修复

用户补充原话：

> 我刚刚在处理这问题的时候，这 8 步的 CLI 并不是每个步骤都配置了 --plot，我希望当指定了--plot，就能重新绘制图片。不需要提交任务也可以绘制。

公共入口之前只放行第 3 步和默认第 5 步的现场绘图；其他阶段被拒绝。SCF／NSCF 的自动绘图另有缓存，即使接入旧生成函数也可能跳过最新图片。修复在分派处统一选择八阶段绘图器，并为范围图提供显式强制重绘路径；不通过科学恢复或原生后处理调度补算数据。

- 新增 `epwflow/tests/support/stage_plot_cli.rs` 三项公开进程回归，修改前均复现入口拒绝；修改后均通过。六阶段已有图片时间戳均更新，科学调用、原生后处理及提交记录不变；第 7／8 步仅用已有最小数据即可重绘并覆盖图片；八阶段缺数据及与提交／运行／续算混用均被拒绝。
- 原有 0072 七项、旧第 3／5 步现场重绘一项、0076 自动绘图两项回归均通过，合计另十项。
- 第 7 步只调用现有谱与耦合分布绘图器，图保存在当前细网格参数组对应的 `results/7.epw-fine/` 子目录。第 8 步复用已有原生超导绘图器，保留 `--plot-only`。本轮不改变自动计算完成后的绘图时机或科学参数。
- SCF／NSCF 使用已有 XML 和当前能窗；第 3／5 步使用保存的电子曲线，第 4／6 步使用保存的图参。缺少这些数据时报告原因，不执行 QE、EPW、Wannier90 或 `sbatch`，不修补上游图片。

复查命令：

```bash
bash "scripts/build-native.sh" test --release -p epwflow --locked --jobs 2 \
  --test three_stage_execution stage_plot_cli -- --nocapture --test-threads=1
bash "scripts/build-native.sh" test --release -p epwflow --locked --jobs 2 \
  --test three_stage_execution stage_auto_plotting_0072 -- --nocapture --test-threads=1
```

原始日志保存在忽略目录 `docs/local/0072-stage-plot-cli/`；本轮为本地修复，不操作线上 Issue 或推送，历史真实科学验收结论保留。

最终验证与安装：

- 库测试 109 项通过、4 项既有忽略；超导绘图集成 16 项、三程序 CLI 6 项通过。加上上述 13 项，相关检查共 144 项通过、4 项忽略；未运行全仓库回归，不将忽略项计为通过。
- `bash "scripts/build-native.sh" build --release --package epwflow --locked --jobs 2` 成功，覆盖四个固定 EPW 入口；公开程序与 release 制品 SHA-256 一致，四个 `--help` 均成功。
- 在 `examples/MgB2/ubuntu/` 使用安装后的 `epw_phonon -c "input.toml" --stage scf/nscf/electronic --plot` 分别执行三次，全部成功。SCF、NSCF、Electronic 范围图与两张电子组合图共 5 张 PNG 的修改时间均更新且解码通过；9 份科学日志／XML 和 3 份作业记录的内容与修改时间完全不变。证据为 `docs/local/0072-stage-plot-cli/ubuntu-redraw.json`。
- 本轮没有提交真实科学作业；第 4～8 步此次新增重绘路径由隔离进程回归验证，不宣称它们在本轮完成了新的真实科学计算。

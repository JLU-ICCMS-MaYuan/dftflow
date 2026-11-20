# 验收记录

Issue：[0079 / IKWUSH](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWUSH)。

## 实现前复现

detached 基线 ee71717f 上新增公开 CLI／Slurm 替身时序回归，结果 0 通过、4 失败、0 忽略、202 筛除。NSCF、coarse 和 path-coupling 在 sbatch 时缺少静态输入，PH 终端缺来源报告。完整日志位于 docs/local/0079-reuse-before-submit/red-before-implementation.log。

```bash
bash "scripts/build-native.sh" test -p epwflow --test three_stage_execution reuse_0079_ --locked
```

## 实现结果与原文核对

| 已确认要求 | 实现与实证 |
| --- | --- |
| 静态来源在终端报告，实际复制／链接前移 | 假 sbatch 接收调用时检查真实文件与链接；NSCF、PH、电子、Wannier、coarse、fine、超导和路径分支回归通过 |
| worker 不删除或重复交接输入 | 打开 inode 保留与可写元数据哨兵同时验证，排除只隐藏消息但仍复制的实现 |
| 真正动态接续仍在生成后进行 | PH 实际 q 和新 coarse 模型分支在输入产生后、对应子任务提交前准备，不提前冒充产物存在 |
| 来源完整、去重 | 覆盖 SCF 整树复制、QE 比较参考、晶格、f2 费米能、外部显式谱和选定细网格参数组 |
| 已完成分支、准备失败、未知回执 | 只补失败分支，保留有效结果；失败分支不提交，未知回执保护准备副本和共享来源 |
| 原生参数、核验边界、调度保持 | 无新依赖或公开参数；保留原始载荷不核验和真实 I/O 错误，Slurm header／launcher 未修改 |
| 仅准备、-r、--plot | 不隐式补算；保留终端标准输出，图表重绘不启动科学程序 |

## 独立审查与追加兼容修复

通过 big-project-delegater 使用 Claude Code CLI 只读深审。主会话补查后指出两个旧排队记录入口无条件消费的问题；独立复审确认 Must Fix，未将初次 PASS 当作最终验收。

新增两条 legacy_queued 回归，保留合法的旧配置、作业号和批次，移除准备标记与尚未准备的 out，实际复现 0 通过、2 失败。修复为按已有记录中的 Inputs prepared 条件消费；PH 实际交接完成后才登记该字段，旧 init/q 保留原有清理与电子准备，第 9 步保留原有分支准备。

修复后新增组实际 16 通过、0 失败；主会话再单独复测两条旧队列用例和 PH 并行组，通过。追加 q 分支也逐 q 移除准备标记和 out，验证旧 q 准备路径，未只测 init。聚焦复审结论 PASS，回话 3653d3cf-e43f-4df4-b1cf-09cc4cb84b0e；完整报告保留在 docs/local/0079-reuse-before-submit/review-legacy-pass.md。

## 回归计数

以下各筛选组的用例互不重叠，重复复测不重复计数；均为临时目录、真实文件 I/O 和 Slurm／科学程序替身，不是实际 QE／EPW 科学收敛验收。

| 测试目标／筛选 | 通过 | 失败 | 忽略 |
| --- | ---: | ---: | ---: |
| three_stage_execution / reuse_0079_ | 16 | 0 | 0 |
| three_stage_execution / reuse_0052_ | 17 | 0 | 0 |
| three_stage_execution / path_coupling_0078 | 11 | 0 | 0 |
| three_stage_execution / coarse_parallel_0077 | 12 | 0 | 0 |
| three_stage_execution / phonon_parallel | 6 | 0 | 1 |
| three_stage_execution / electronic_parallel_0073 | 11 | 0 | 0 |
| slurm_log_filenames | 8 | 0 | 0 |
| 合计 | 81 | 0 | 1 |

忽略项是原有显式真实 Slurm 用例，本次没有执行。日志保存在 docs/local/0079-reuse-before-submit/，命令为 plan.md 的筛选组及新增 electronic_parallel_0073 组。

两处旧路径测试因“提前拒绝不匹配 QE 来源”的时序变化，改为断言提交端错误并继续验证 EPW 科学输出，保留原始坐标与成功分支断言。电子路径采样变化还修复提前归档后旧 native 任务未退役的问题，对应原有 11 项分支回归通过，没有放宽科学检查。

## 回填与安装

23 个代码和测试文件已通过补丁回填本地 master，逐文件字节与已测隔离版本一致；主工作区已有的 epw_experience.md 等无关修改不纳入本功能。没有创建或切换分支，也未推送。

固定入口构建成功，实际命令：

```bash
bash "scripts/build-native.sh" build --release -p epwflow --bins --locked -j 2
```

release 构建耗时 1 分 21 秒，按既有发布机制覆盖 bin/epwflow/ 下 epw_phonon、epw_wannier、epw_superconductivity、epw_clear 四个固定命令。四个入口 --help 均退出 0，且 SHA-256 与本轮 release 制品逐项相同。构建日志和比对结果保留在 docs/local/0079-reuse-before-submit/release-build.log、installed-entries.json；没有版本副本、旧命令备份或全局环境修改。

文档机械检查覆盖 12 份文档、24 个相对链接、导航、代码块和空白，git diff --check 通过。编译与验收检查前确认无活动 Slurm 科学作业，本次没有启动实际科学程序。


## 远程发布与关闭边界

Issue 已创建并重新读取核验正文及唯一 type-feature 标签。Spec 仅本地，远程文档链接待发布后验证；本次不推送、不关闭 Issue。Overview 已按实现回写；固定入口安装与本地文档检查均已完成，远程发布门仍独立保留。

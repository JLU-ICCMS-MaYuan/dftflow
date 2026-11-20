# 实施计划

Issue：[0079 / IKWUSH](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWUSH)。依据 [已确认规格](spec.md)。

## 实施契约

复用现有 reuse_files 的选择、格式、实际复制和相对链接；在配置、活动任务和身份检查之后执行必要清理与静态交接，交接成功后才能提交。子作业消费本次准备状态，不再次归档、删除或复制静态输入。准备状态依托既有阶段日志、批次与配置关联，不新增科学清单或文件指纹。

已有来源报告进入提交端标准输出；按实际分支聚合去重，外部谱显示实际路径。分离 fermi 等读取函数的打印副作用，比较和绘图只报告本次实际读取来源。隐藏任务入口仅抑制已经在提交端报告的静态来源，不整体屏蔽标准输出或错误；动态新产物仍在生成后接续。

PH 初次 q 目录随 init 产生；新粗模型生成后才准备其重读分支。不能为了前置报告创建猜测的 q 点，或把旧模型当新模型。第 7、8 步已有提前交接直接复用。

## 允许修改与隔离

- epwflow/src/foundation/ 的 reuse_files、workspace、native_workspace、workspace_science、workspace_electronic、workspace_pdos、electronic_parallel、coarse_parallel、readable_state、native_jobs：准备与消费、报告、已有锁和回执。
- epwflow/src/qe_data/ 的 save、nscf、phonon、phonon_parallel：静态电子来源与动态 q 接续。
- epwflow/src/interpolation/ 的 coarse、fine、restart、phonon_comparison：模型交接和比较参考。
- epwflow/src/superconductivity/ 的 source、attempt、batch、linear，以及 path_coupling/ 的 scheduler、inputs、collect：方法和分支交接、显式谱、费米能。
- 可新增一个局部复用准备模块并在 foundation/mod.rs 注册；不得扩成通用调度器。
- tests/three_stage_execution.rs、相关 tests/support 与 slurm_log_filenames.rs：进程和文件时序回归。
- docs/specs/0079-epw-reuse-before-submit/ 和 docs/overview/epwflow/ 的 reuse-design、preflight-and-reuse、README：规格与实现后回写。

在同级 detached worktree 实现，不创建或切换分支；不修改主工作区已有 epw_experience.md。执行器不提交、不推送、不发布命令、不触碰真实计算或用户输入。测试缓存必须与主源码隔离，避免旧基线和修改版本同时构建替换同一制品。

## 验证节奏

先新增能复现未提前交接与后台重复报告的失败回归，再实现并由同一用例转绿。编码中可 check，不反复全量测试；完成后一次运行新增回归及受影响分支组，失败针对原因修复。不删除、忽略或放宽旧断言。

```bash
bash "scripts/build-native.sh" test -p epwflow --test three_stage_execution reuse_0079_ --locked
bash "scripts/build-native.sh" test -p epwflow --test three_stage_execution reuse_0052_ --locked
bash "scripts/build-native.sh" test -p epwflow --test three_stage_execution path_coupling_0078 --locked
bash "scripts/build-native.sh" test -p epwflow --test three_stage_execution coarse_parallel_0077 --locked
bash "scripts/build-native.sh" test -p epwflow --test three_stage_execution phonon_parallel --locked
bash "scripts/build-native.sh" test -p epwflow --test slurm_log_filenames --locked
```

最终独立审查代码与测试，主会话验证新增快测；发现旧失败需在独立基线确认。构建发布由主会话执行，成功后覆盖固定入口，不保留版本副本；不打断活动科学任务。

```bash
bash "scripts/build-native.sh" build --release -p epwflow --bins --locked
```

不将替身测试称为真实 QE／EPW 科学验收。记录文档、回归、安装与远程链接边界，不自动关闭 Issue。

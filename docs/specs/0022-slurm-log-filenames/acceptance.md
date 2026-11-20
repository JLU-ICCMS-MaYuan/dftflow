# 0022：简短 Slurm 日志文件名的设计与验收

> **当前协作入口（2026-11-20）**：[Gitee Issue IKWRS4](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRS4)。协作状态以 Gitee 为准；下文的 GitHub 入口及旧的本地未发布说明保留历史语境。本目录保留历史编号，Gitee 远程设计文件链接待代码发布后核验。

## 需求与边界

需求及用户实施授权见 [GitHub Issue #22](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/22)。自动生成的日志指令只写文件名，日志留在相应脚本目录；保留各入口的命名、作业号占位符、资源、科学参数、依赖、预算和恢复保护。用户自定义 Slurm header 不改写。

2026-10-20 的 `540dd04` 仅建立需求记录，当时没有修改生成器。2026-10-21 本次实施修改生成与提交代码，不能将原文档提交当作此前已经实现的依据。

## 实现

| 路径 | 日志文件名 | 目录控制 |
| --- | --- | --- |
| EPW 编号阶段及电子子目录 | `slurm-%j.out`、`slurm-%j.err` | `#SBATCH --chdir` 固定各脚本目录 |
| EPW 三程序的旧生成入口 | `<阶段>.%j.out`、`<阶段>.%j.err` | 固定 `epw-state/generated/`；正文仍回计算工作目录 |
| EPW 旧工作流内部尝试 | `%j.out`、`%j.err` | 固定 `epw-state/slurm/`；删除 `sbatch` 命令中覆盖日志的绝对路径参数 |
| EPW 通用阶段后端 | `slurm-%j.out`、`slurm-%j.err` | 固定脚本目录，正文显式回原科学工作目录 |
| Wannier90 默认 init／post 脚本 | 保留 `slurm.out`、`slurm.err` | 默认 header 增加固定目录；正文使用生成时确定的实际目录 |

EPW 共用 `foundation/slurm.rs::log_directives()`，集中生成文件名和目录声明，避免不同入口分别拼接日志绝对路径。Wannier90 的 init／post 共用默认 header 选择函数；用户提供的 header 保持原样。其他 flow 的 header 来自用户配置，没有发现另一处程序自动拼接长日志路径的生成代码，因此不擅自重写用户配置。

目录使用现有的引号处理，覆盖空格和单引号。Slurm 在脚本正文执行前打开日志，单靠正文 `cd` 无法保证日志位置；默认工作目录来自提交进程，可通过 `--chdir` 设置。依据为 [Slurm 官方 sbatch 文档](https://slurm.schedmd.com/sbatch.html)。Wannier90 正文也不再把 `$0` 的 spool 目录误当成计算目录。

## 验证

新增 `epwflow/tests/slurm_log_filenames.rs` 和隔离调度替身 `fixtures/sbatch_log_paths.py`。替身解析脚本指令及命令行参数，展开 `%j` 并在解析得到的目录写标准输出与标准错误，不执行科学程序。

专项回归覆盖以下六项：

1. 编号阶段及两个电子子目录：从 `/` 提交，日志文件与脚本共目录，生成脚本通过 `bash -n`。
2. 三程序总脚本：生成幂等、总脚本依赖提交、从其他目录直接提交，冻结脚本哈希不变。
3. 公开提交入口：短文件名、日志目录与排队任务防重。
4. 旧工作流内部提交：不再通过命令行把日志覆盖成长路径。
5. 通用阶段后端：日志目录与科学工作目录分开，实际执行无科学副作用的 `pwd` 核对正文工作目录。
6. Wannier90 默认 init／post：保留短文件名、跨目录日志定位、spool 副本执行目录，以及自定义 header 原样保留。

测试目录名包含空格和单引号。当前工作树专项回归 **6 通过、0 失败、0 暂挂**；已提交代码加本次补丁的独立副本中，以下检查合计 **61 通过、0 失败、1 项既有真实数据用例未执行**：

| 检查 | 通过 | 未执行 |
| --- | ---: | ---: |
| EPW 库单元测试 | 20 | 0 |
| 0022 日志专项回归 | 6 | 0 |
| 三程序生成、身份及提交回执 | 6 | 0 |
| 三阶段执行、失败恢复、防重及来源保护 | 18 | 1 |
| qf-runner 单元测试 | 8 | 0 |
| Wannier90 窗口及脚本失败传播回归 | 3 | 0 |

未执行项是既有 `numbered_real_legacy_pw_is_read_only`，需要显式提供本机真实配置；不计为通过。以上证明生成与提交契约及相关恢复保护，不替代真实 Slurm 集群执行或科学验收。真实示例目录中核对的 57 份 `submit.sh` 保持原指纹。

实际构建使用 `scripts/build-native.sh`、本机已有的离线依赖及独立临时编译目录。可用标准依赖环境复现：

```bash
bash scripts/build-native.sh test --locked -p epwflow --test slurm_log_filenames
```

## 生效范围

- 本次修改源代码与回归测试，构建产物位于独立临时目录；没有覆盖仓库 `bin/` 或 `current/bin` 的已有程序。
- 已冻结的历史脚本、回执、作业身份和科学来源保持原样。用户指出的 `examples/MgB2/sugon-amd/run/epwflow/6.epw-coarse/submit.sh` 不手工改写，避免使登记哈希失效；使用包含本修复的程序生成新尝试后采用新格式。
- 已登记的旧生成脚本仍按原有幂等与身份保护返回；需要新格式时使用新工作目录或公开恢复入口生成新尝试，不批量修改旧脚本及其哈希。
- 本轮没有提交真实科学作业、切换安装、推送或操作线上 Issue。没有真实 Slurm 新作业日志作为本次验收证据。

## 文档影响与原则

项目 Overview、EPW Overview、Wannier90 Overview 及 EPW 使用说明记录新生成行为、目录规则和历史脚本边界。根 README 的命令入口不变，无需改写。

本次采用现有引号函数和两处小型共用函数，集中处理日志目录与默认 header；没有引入新配置、迁移器或第二套提交机制，符合 KISS、DRY 和 YAGNI。日志生成、科学工作目录和任务状态继续各自负责，不修改科学完成判据。

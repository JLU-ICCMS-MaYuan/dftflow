# 分 q 点目录统一验收（2026-12-02）

用户原要求：“我希望同一都用`q0001、q0002、q0003…`方式命名分 q 点的目录。”

## 实现

- `qf-phonon::directories::q_directory_name` 是新目录的唯一命名函数，`epwflow` 和 `qeflow` 共用。顺序 `-r`、逐 q 独立作业与 `groups` 分组均生成实体 `qNNNN` 目录。
- 目录使用全局序号，至少四位，不随 q 点总数改变，超过 9999 不截断。coords 的 QE 内部局部序号仍为 1，不改变科学输入含义。
- 移除并行路径二次改名和顺序转分组时创建软链接的逻辑；已完成原生响应经过原有核验后直接复用。
- 历史清单的显式目录仍可读取及合并。旧数字目录或目录软链接在准备／执行前拒绝，需规范化目录及关联记录后续算；不自动删除、搬移或重算旧结果。
- 状态发现同时识别新命名与历史数字目录。

## 回归与安装

曙光 login02 定向测试共 **85 项通过，3 项既有跳过**。各项结果：

- `qf-phonon`：6 通过，0 跳过，0 项基线失败。
- `qf-state`：6 通过，0 跳过，0 项基线失败。
- `qeflow`：9 通过，0 跳过，0 项基线失败。
- `qe-data`：20 通过，1 跳过，0 项基线失败。
- `epw-phonon`：30 通过，1 跳过，21 项基线失败。
- `epw-unit`：14 通过，1 跳过，0 项基线失败。

扩大执行 `three_stage_execution` 的 `phonon` 筛选时，发现 21 项旧链路用例失败，主要因夹具没有准备前置 SCF／NSCF 数据。对这 21 项逐一改用尚未替换的旧安装程序执行，均复现失败；对照记录在 `all-failures-baseline.json` 和 `baseline-*.log`，代表性相同 SCF 错误在 `nosplit-baseline.json`。对照结束已还原私有构建缓存中的测试入口并核对哈希。这些基线失败保留报告，不计入通过数，也未修改无关生产逻辑。

覆盖顺序 index／coords 实体目录、独立／分组脚本、串行转分组不重算、失败恢复、并发归集、超过 99 点的命名稳定性、旧映射合并与旧目录提前拒绝。首次编译发现一个测试模块引用路径错误，已修复；以上结果来自修复后的定向回归。

独立只读审查通过；另独立执行目录保护快测 1 项通过，不重复计入上方总数。已执行 `scripts/build-native.sh build --release -p epwflow -p qeflow --locked -j 4`，发布到固定模块入口。login01 上新安装的 `epw_phonon --status --json` 和 `qe_phonon_split_index --help` 均退出 0，确认兼容运行库可用。

原始测试、构建与安装核验记录在曙光 `docs/local/q-directory-names/`。

## MgB₂ 现有计算

`examples/MgB2/sugon-amd/quantum-geometry-method-i-pseudodojo-pbe-pdos/run/4.qe-phonon-index/q` 已有 28 个实体 `q0001–q0028` 目录，无目录软链接。28 点及 collect 全部完成；作业 1594531、1594532、1594533、1594534 均为 COMPLETED、退出 0:0。本次源码修改与安装前后 28 份 ph.out 哈希一致，没有重新提交科学计算。

此前目录实物规范化及原结果保留的记录在算例 `provenance/q-directory-normalization-20261202/receipt.json`；这补充了 0083 原验收时采用软链接接续的历史记录。本次不声称后续第 5–8 步完成或物理收敛。

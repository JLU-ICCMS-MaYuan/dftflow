# 实施计划：第 4 步电声耦合与 Tc

**Issue**：[0082 / IKZKGO](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKZKGO)。
**规格**：[spec.md](spec.md)。本计划已按本轮授权实施，结果与验证边界见 [验收记录](acceptance.md)。

## 技术上下文与质量门

工作流用 Rust 编排 QE 的 Fortran 程序。复用 `epwflow/src/qe_data/phonon.rs` 的声子输入和逐点执行、`phonon_parallel.rs` 的分点和归集任务、`collect_ph.rs` 的全局 q 映射，以及 `epwflow/src/foundation/workspace_science.rs` 的第 4 步收尾。Slurm 头与启动器沿用现有布局。声子与 EPC 走科学程序既有任务入口，`lambda.x` 按串行标准输入协议启动。电荷密度和原始波函数沿用 0067 的复制和核验边界。

| 阶段 | 设计与验证 |
| --- | --- |
| 电子前置 | 在 PH 分点前检查相容且覆盖 k、k+q 的稠密电子网格，并为同一批次准备 QE 原生 `a2Fsave`。需要生成时记录真实电子输入及网格。验证共同依赖只准备一次。（FR-001、FR-002） |
| 声子与 EPC | 新算和旧算分别用已确认的 `trans` 值。现有三种模式共用验证。续算以前序产物为只读来源，从分点原目录或正式归集数据准备原生目录。核对元素权重和 λ 来自同次原生对角化的模式基。（FR-001～FR-002、FR-007） |
| 归集 | 从实际任务清单映射局部和全局 q。用暂存目录复制文件，逐个核对源与目标，再发布完整清单。清理以归集提交成功为条件。既有有效 PH 收尾和本项 EPC 补齐分别记录，避免改 μ* 使 PH 失效。（FR-003～FR-004、SC-001～SC-002） |
| Tc 和投影 | 在独立 μ* 目录执行原生工具，按 [契约](contracts/stage4.md) 校验其真实输出。逐模贡献与同档直接求和对照；将曲线数据交给现有结果发布和重绘流程。（FR-005～FR-009、SC-003～SC-005） |
| 验收与发布 | 先用 QE Al 样例验输出约定，再在真实 MgB₂ 正常入口验证新算和断点续算。做编号冲突、归集失败和目录删除回归。随后执行 `cargo test -p epwflow`，按仓库规则编译并更新固定命令，回写文档与验收证据。 |

科学身份和文件依赖见 [数据模型](data-model.md)，原生程序边界见 [研究](research.md)，任务及证据入口见 [任务](tasks.md) 和 [验收步骤](quickstart.md)。

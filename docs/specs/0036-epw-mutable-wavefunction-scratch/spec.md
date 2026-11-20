# 需求规格

> **当前协作入口（2026-11-20）**：[Gitee Issue IKWRSK](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRSK)。协作状态以 Gitee 为准；下文的 GitHub 入口及旧的本地未发布说明保留历史语境。本目录保留历史编号，Gitee 远程设计文件链接待代码发布后核验。

原文见 [GitHub Issue #36](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/36)。

- FR-001：原生 coarse 输入本身必须先通过冻结身份核验；只有其中 prefix、outdir=./out 所对应的 out/prefix.wfc正整数 工作副本可在执行后改变，初始身份仍保留。
- FR-002：原始 F2、portable SAVE、响应、变换、物理参数与其余输入保持严格；复制过程验证完整集合和哈希，失败工作区按已有协议归档后重建，不就地信任修改后的副本。
- FR-003：成功结果仍验证退出、原生记录、矩阵与最终输出哈希；不通过放宽物理质量门或删改历史解决。

SC-001：工作副本改变后允许恢复；异前缀／目录、portable 波函数、PH 响应与原生输入被改仍拒绝。公开重试模拟旧输入清单并证明科学输入损坏停止。

SC-002：规范构建安装后公开粗网格不再误报原生工作副本改变，原始 QE／PH 与独立参考不变，实际科学质量和预算如实记录，文档与范围提交完成。

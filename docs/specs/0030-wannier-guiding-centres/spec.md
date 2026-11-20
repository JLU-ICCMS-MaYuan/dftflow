# 需求规格

> **当前协作入口（2026-11-20）**：[Gitee Issue IKWRSC](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRSC)。协作状态以 Gitee 为准；下文的 GitHub 入口及旧的本地未发布说明保留历史语境。本目录保留历史编号，Gitee 远程设计文件链接待代码发布后核验。

原始需求与数值证据见 [GitHub Issue #30](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/30)。本项是已授权 debug 中的最小参数衔接，不需要新增材料选择或物理参数决策。

- FR-001：可选 bool wannier.guiding_centres；缺省序列化省略，旧配置与科学键保持；true/false 都须明确传递，其他类型拒绝。
- FR-002：独立 W90 片段及 EPW 拟合 wdata 采用同一配置，重读／细网格不重新拟合；原生日志必须报告匹配的中心相位引导值，不能仅凭输入字符串放行。
- FR-003：只使 Wannier 及其下游失效；SCF、NSCF、PH 与电子参考保持复用。脚本冻结、活动任务保护和预算不变。
- FR-004：本例显式启用 true，使用公开命令实际运行；保留原 5 函数、能窗、投影、网格、1e-8 Å² 容差与质量门。

SC-001：缺省兼容、真／假透传、缺失／相反日志拒绝、TOML 往返与分支键回归通过。
SC-002：规范构建安装、实际公开 Wannier 收敛和后处理核验通过；仅诊断探针不算完整第 5 步通过。
SC-003：源数据哈希不变，预算结算，文档与范围提交完整，剩余科学阻断如实披露。

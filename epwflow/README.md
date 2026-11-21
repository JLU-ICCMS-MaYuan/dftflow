# epwflow

模块文档集中维护在 [功能目录](../docs/overview/epwflow/README.md)。

原本页的完整内容已移至[专题手册](../docs/overview/epwflow/usage.md)；本目录保留源码和文档入口。

第 8 步指定温度能隙支持一次提交后自动核验和绘图，或用 `--stage superconductivity --plot` 仅重绘已有数据，详见[自动出图与失败处理](../docs/overview/epwflow/epwflow-plotting.md#自动出图与失败处理)。

可选第 9 步路径矩阵元对比与嵌套由 `epw_wannier --stage path-coupling` 执行，省略 `qe_g` 调用段可仅计算 EPW 矩阵元和 nesting，配置后增加 QE 对比；矩阵元按配置的带对／模式忠实绘制原生 `|g_sym|`，不解析电子能量或声子频率进行筛选；配置、重绘及真实验证边界见[路径电声分析](../docs/overview/epwflow/path-coupling.md)。

第 8 步图片仅保存在 `run/results/8.epw-superconductivity/<细网格>/<方法参数>/`：aniso 五类、iso 四类。aniso 温度图采用费米权重横向柱分布，并提供实际 k 编号的 `gap_aniso_k`；不再生成阶段结果根目录的旧图及 `native.plot.json`。科学完成与绘图状态分别报告，方法证据缺失时具体报因。

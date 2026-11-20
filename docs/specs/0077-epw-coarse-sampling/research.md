# 研究与设计取舍

- 讲义 `Tue.6.Lafuente.pdf` 第 7、10–12、20 页提供建立模型、原生重读及 Γ 点 EPC 打印的依据；物理参数不能跨材料照搬。
- 本机 EPW 6.1 `epw.f90` 在 `build_wannier` 后用 `interpolate` 决定是否进入细插值；`epwread && !epbread` 跳过原波函数初始化及粗矩阵计算。
- `wannier.f90` 的重读分支调用 `epw_read`；本机 `etf_mem=0` 以 `MPI_MODE_RDONLY` 读取大矩阵。子目录可共享同一模型，但临时目录必须各自独立。
- 2026-11-20 的后续要求明确区分“计算”和“打印”：第 6 步仍计算目标 q 的 EPC 以获得声子结果，但两个重读分支使用 `prtgkk = .false.`，不把逐点 `|g|` 表格作为交付或验收依据。
- `plot_band` 按 `filqf` 原序写出频率，不区分点用途。两分支使每个文件只有一种采样，避免混合点切分。
- 原生 `write_phdos` 的上层入口与 Eliashberg／谱函数相关；本功能不为触发它开启额外物理计算，继续使用 DFTFlow 已有频率统计。
- 采用用户最后确认的三次原生调用：一次模型生成、两个独立重读，而非先前单次调用或纯声子自定义分支。
- 复用电子独立分支的 Slurm 与状态机制。第 6 步模型就绪后提交子任务，再以 afterany 唤醒收尾，避免模型失败导致永久 afterok 等待及本机 12 CPU 的资源死锁。
- EPW 6.1 源码审计：`readin.f90` 将 `selecqread` 默认设为 `.FALSE.`；`bzgrid.f90:qwindow_wrap` 在文件存在且为 `.TRUE.` 时只读取，在文件缺失且为 `.TRUE.` 时调用 `errore`，没有自动回退；仅 `qwindow(.FALSE., ...)` 分支扫描已由 `filqf` 加载的 q 点与 `fsthick`，并在 `qwindow` 末尾写出 `selecq.fmt`。
- EPW 的 `loadqmesh_serial/para` 会直接读取 `filqf` 文件中的 q 坐标和权重，因此第 6 步仍可由 epwflow 生成路径或 DOS 的 `qpoints.dat`，同时把 `selecq.fmt` 的生产责任交给 EPW。当前分支的 `fsthick=100.0` 只作为宽窗口配置，完整覆盖仍由运行后的原生文件和日志验证。


## 真实精简输入暴露的旧假设

真实输入已经删除第 6 步的细网格和旧比较段。旧模板仍自动插入 nkf/nqf，导致科学参数归属校验拒绝；改为只在该段实际声明时生成旧模板网格。两个新分支改从第 6 步主段生成基础输入，再覆盖本分支拥有的重读和采样控制，不再依赖 `comparison`。回归显式删除旧 `6.epw-comparison` 别名，避免完整旧夹具掩盖问题。

视觉核验发现旧衰减 PDF 的系统字体回退丢失标题和刻度；改为复用现有 `qf_plot::svg_to_pdf` 内置字体转换器。PNG、SVG、文件名、科学数据和布局不变；只重绘验证，不重做科学计算。

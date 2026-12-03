# 本地验收记录

日期：2026-09-22；Issue：0003（Gitee：[IKHQNI](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKHQNI)）。

## 自动化测试

- TDD 红灯：新增测试在实现前为 6 failed / 2 passed，原因是联合图函数及产物不存在。
- 实现后：`test_phonon_combined_plot.py` + `test_qe_phonon.py` 共 **54 passed**。
- 独立只读代码审查未发现阻断问题，并复跑上述测试得到 **54 passed**。
- 最初从调用方目录运行旧回归时，有一项导入边界测试因 cwd 非仓库根而失败；改为仓库根运行后通过，没有为此更改产品代码或旧测试。

测试覆盖真实 CLI、JPEG 解码、共享轴、正负频范围并集、数值、标签、右轴隐藏刻度、历史产物、旧状态、输入哈希、缺文件以及保存失败时释放图对象。

## 额外环境检查的边界

额外运行 `test_qeflow.py` 为 9 failed / 12 passed / 1 skipped；失败涉及环境中没有安装 `qe_scf/qe_nscf/qe_eband/qe_eledos` 命令、缺少 vaspkit/QE 和依赖的实际计算产物。
在从基线 `5c372119eb69141714c1014706724fa05c68b500` 导出的干净源码中复跑，同样为 9 failed / 12 passed / 1 skipped，失败项目一致。
因此不把广义运行环境或 QE 实算验收报告为完成；这些是改动前已有的环境限制，不作为本次绘图功能的新增回归。

## 交付边界

仅生产绘图模块发生代码改动；未新增命令、依赖、输入格式或工作流状态字段。
Spec、使用说明、绘图总览和项目 skill 同步完成。
不自动推送代码；Gitee Issue 保留开放并注明本地完成、远端代码未发布，避免出现链接已发布的误解。

# 验收记录

## 已交付行为

第 6 步只新提交粗模型、声子路径和收尾，交付独立 QE／EPW 声子色散；不再创建或等待新的 DOS 插值。旧 DOS 作业仍保护模型，退役脚本启动前拒绝，历史数据保留。旧组合图缓存不再用于当前重绘。

第 7 步复用既有整阶段分配机制，一次提交完成 EPW、核验、科学完成记录和 DOS 绘图。各组读取自己的保存输入和完整原生 freq，核对数量、模数、坐标覆盖、长度和有限性；保留虚频和零值，按均匀网格等权 Gaussian 统计。QE 参考只读第 4 步原生 DOS，无额外 QE／EPW 科学计算。

## 回归与基线

最终命令：`bash scripts/build-native.sh test --release --locked -p epwflow -j 2 --no-fail-fast`。

- 全量已执行：497 项通过、106 项失败、17 项既有忽略；不是全量全绿。
- 基线为任务开始前 HEAD `a53b3998bc486837dab86c17e11d43f23a4c7b3a` 的隔离源码副本，复用构建缓存但不更改主工作区；对失败所在的四个测试目标实际运行同样回归。真实数据测试另指向同一 MgB₂ 来源，排除忽略目录缺失造成的假通过。
- 106 个失败名称与基线完全一致，新增失败为零；原始日志和机器可读逐项清单保存在本机忽略目录 `docs/local/0081-epw-stage-phonon-plots/` 的 `full-tests-verified.log`、`baseline-tests.log`、`baseline-real-tests.log`、`baseline-comparison-final.json`。
- 基线失败包括：100 项旧阶段进程测试（缺前置 SCF／NSCF、旧隐式全链／平铺目录约定等），3 项旧非编号比较替身的 selecqread 断言，1 项把合法不同 SCF 网格当非法的测试，以及 2 项硬编码旧本地 MgB₂ 目录的绘图测试。本项不修改这些历史断言、不加 ignored，也不把它们计作通过。
- 本次直接相关 22 项通过：14 项粗模型／路径／退役任务回归，3 项完整频率和多组 DOS／离线图参回归，3 项 mesh 开关配置回归，以及 2 项整阶段自动绘图及失败恢复进程回归。

失败先行证据：`coarse-before.log` 复现旧实现仍提交 DOS；`fine-before.log` 复现缺少完整频率绘图接口；配置基线缺少 mp_mesh_q 支持。实施期间发现并修复默认 SVG 未保留内部 PNG、新图类型结果包分发、自动重试判断、提交前重复准备、测试 helper 阶段分发等问题；最终复测结果以本节数据为准。

## 关键端到端验收

- 第 6 步在缺少 QE DOS 时仍完成色散；不提交新 DOS，不清理旧输出；旧活动及未知回执继续阻止覆盖模型。
- 第 7 步先生成脚本再提交可用，原生失败后 --resume 保持同组恢复，上游科学调用数不增加。
- 单次 fine -s 只有一个阶段分配，完成科学后即执行绘图；--skip-plot 传入 worker。
- 图像写入失败时科学状态仍为 completed；普通续算不自动重试。显式 --plot 修复后不重复科学或自动绘图。
- 不同保存 nqf 的组分别重绘；损坏／截断／非有限／重复和网格外坐标拒绝；自包含图参可独立生成 PNG／SVG／PDF。

## 真实 MgB₂ 数据回测

隔离目录为本机忽略的 `docs/local/0081-epw-stage-phonon-plots/real/`。使用现有 use_ws=true 模型，在原版 EPW 6.1 上以 12 MPI、-nk 12、OMP/MKL=1 进行一次 183 点路径重读（约 4.21 秒墙钟），没有重跑 SCF／NSCF／PH，也没有修改原生源码或程序。

细网格 DOS 直接只读现有 MgB₂ 12³ k／6³ q 的完整原生 freq；QE DOS 保持第 4 步已有 8³ 独立采样。新 EPW DOS 积分为 9.0 states/原胞，不按结果曲线重新归一化。实际查看了声子色散单图和独立 DOS 对比 PNG，并检查 SVG／PDF 产物及自包含图参离线重绘。两侧谱形差异保留，不宣称当前网格收敛。

7 份实际消费的旧原始输入、日志、频率／谱文件 SHA-256 在回测前后相同；不对密度或波函数进行任何核验。正式旧第 6、7 步目录没有被改写。

## 编译和固定 CLI

`bash scripts/build-native.sh build --release --locked -p epwflow --bins -j 2` 成功，覆盖固定 `bin/epwflow/` 的 epw_phonon、epw_wannier、epw_superconductivity、epw_clear。四个安装文件均与本次 release 制品 SHA-256 一致，四项 --help 启动检查通过；本机 MgB₂ 的 coarse 和 fine --check 通过。构建未创建版本入口或旧命令备份。

`external/q-e` 仍为 `34246ba0af9741aa90a06e4dcc7b80f26a5760c9` 且工作树干净。固定原生 epw.x SHA-256 为 `6692bb80e72f5e4325f80d9255ddd211c3dace42a6e5b38335476848bc7bc77f`，与本轮开始一致。

## 审查、文档与发布边界

独立只读代码审查最终 PASS，前述准备与恢复、结果包新图类型、禁止隐式重试问题均已修复并有回归。新增本地文档链接检查通过；旧 Overview 中一条外部主机数据路径仍不可用，本次没有将其当作新有效证据。

复用原生频率解析、Gaussian 求和、统一图形导出、阶段状态及已有调度机制，未新增第二套插值或对称性算法，符合 KISS／DRY／YAGNI；科学完成与绘图职责分开，绘图失败不破坏科学数据。

本次实现与相关验证完成；全仓 106 项基线失败仍是已知限制。远程提交及双向链接实际核验在推送完成后追加，不以本地文件存在冒充远程发布。

## 远程发布核验

实现提交 `81579dcd69a59aec55960d74d3072849c04c944f` 已推送 Gitee origin/master；git ls-remote 实际返回同一提交。2026-11-24T23:14:00+08:00，使用 mayuan_JLUPHY 的已认证 Gitee contents API 读取 [远程 Spec](https://gitee.com/mayuan_JLUPHY/dftflow/blob/master/docs/specs/0081-epw-phonon-plot-stages/spec.md)，base64 解码后与本地逐字节一致，且含当前 Issue IKXQX7 反向链接。原始核验记录在本机 remote-spec-verification.json。

T001～T005 的本地实现、验证、固定 CLI 和实现提交发布已完成；本段及任务勾选随本次文档收尾提交同步远程。全量既有 106 项失败的限制不因发布而消失，不标记为测试全绿。

Gitee Issue IKXQX7 正文已回写实际远程 Spec、计划、任务和验收 URL，并重新读取确认正文完整、唯一 type-feature 标签正确；双向链接核验完成。Issue 保持开放，明确披露全量既有失败，不把它们标记为本次通过。

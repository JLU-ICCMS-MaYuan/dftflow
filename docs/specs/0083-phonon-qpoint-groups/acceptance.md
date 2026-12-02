# 0083 验收记录

## 代码与回归

实现和构建均在 sugon-amd；不纳入原有 SiP₂ 文件与外部子模块改动。

| 范围 | 结果 |
| --- | --- |
| 分组进程回归 | 13 项通过：组数、配额、输入先准备、未知回执、失败恢复、迁移重入、组并发及收尾幂等 |
| 状态／并发单元回归 | 3 项通过：唯一收尾领取、过期观察隔离、连接丢失区别于明确拒绝 |
| 原逐 q 并行回归 | 6 项通过、1 项既有专用 Slurm 用例 ignored，不计通过 |
| native_stage_config | 23 项通过 |
| flat_stage_config | 7 项通过 |
| 合计 | 52 项通过、1 项既有暂挂 |

使用 `bash scripts/build-native.sh test -p epwflow ... --locked -j 4`；较重进程测试以 `-- --test-threads=1` 控制独立算例并发，用例内部的双进程组并发与状态并发另有显式断言。首次并行运行曾有一个后处理进程异常退出且无明确 stderr，未认定根因；受控测试线程下同一路径及随后真实完整流程均通过，未修改科学结果或放宽验收。

完整命令及原始日志留 `docs/local/0083-phonon-groups/test-*.log`。新增测试使用现有隔离科学 I/O 和 Slurm 协议替身，不操作用户实际数据。真机验证如下单列，不将模拟通过当科学验收。

## 构建与独立审查

- login01 的 glibc 2.17 不适合现有构建缓存，编译／回归在 glibc 2.28 的 login02 执行。
- 最终命令：`PATH="$PATH:$HOME/.local/bin" bash scripts/build-native.sh build --release -p epwflow --locked -j 4`。复用已安装 patchelf 和既有运行库打包脚本，没有安装系统依赖或修改全局环境。
- 四个公开 epwflow 产品已发布，安装器启动检查通过，login01 实际配置检查与提交通过。
- 独立审查 PASS，另行复核 3 项缓存单元快测通过。重点检查默认兼容、回执、并发领取、锁恢复、旧作业观察和串行迁移；审查没有修改源码。

## 原生 MgB₂ 四组闭环

独立验证目录：`test_auto/MgB2/local_run/0083-groups-20261202`。采用 PseudoDojo PBE、80 Ry，SCF 6³，PH 3×3×2、groups=4；这是分组功能验证，不是正式 6³ 网格收敛或论文数值复现。

- SCF 作业 1594355 完成，退出 0:0。
- 原生初始化给出 6 个不可约 q，分成 2／2／1／1。
- 四组作业为 **1594392、1594401、1594402、1594403**，全部 COMPLETED、0:0。
- init 与第一组共用 1594392；最后归集与第四组共用 1594403；整个声子批次只有 4 个独立分配，没有第五个收尾作业。
- 逐点输入 start_q=last_q 与全局编号一致；6 份原生 ph.out 均 JOB DONE。所有 q 完成状态及 q2r／matdyn 原生输出核验通过。
- 声子色散与元素 DOS 图生成，已下载并实际查看 PNG。图存在不代表网格收敛或 λ/Tc 验收。
- 独立并发回归强制两个组同时进入 PH 并断言只归集一次；真机的实际同时运行数量仍受集群优先级与空闲节点限制。
- 四组分配时间分别为 3分47秒、6分25秒、1分45秒、2分10秒，共 847 节点秒；SCF 另用 24 秒。
- 验证回执：`docs/local/0083-phonon-groups/real-smoke-verification.json`。

## 正式 6³ 算例接续

- 旧串行作业 1593735 在迁移前明确停止，7 个科学完成 q 点保留。
- 通过公开 `epw_phonon -c input.toml --stage phonon --resume -s`，原生核验并复用这 7 点，220 份原响应文件 SHA-256 前后不变。
- 剩余 21 点分为 **6／5／5／5** 四组，作业 **1594531、1594532、1594533、1594534** 已提交。每组仍单节点 48 MPI，时限配置为 4 小时。
- 原目录与响应保留，已完成点采用工作区内链接复用；未完成旧现场没有删除。
- 正式 6³ 任务仍在排队／运行，不能把它或后续第 5–8 步写成已经完成。
- 接续回执：`docs/local/0083-phonon-groups/real-main-group-submit.json`。

## 提交与发布

功能提交 a9d47af47b27dadc91165afa36ce4c55932b6e00 已推送至 Gitee origin/master 和 GitHub github/master，两个远端返回同一提交。

以已登录 Gitee CLI 身份核验 [远程 Spec](https://gitee.com/mayuan_JLUPHY/dftflow/blob/master/docs/specs/0083-phonon-qpoint-groups/spec.md)，返回正确 Markdown 文件，blob SHA 为 9b03362a228297d781dce5c2c5ffa02c65b11fff，正文包含 Issue IKZTO8 的反向链接。核验时间：2026-12-02T19:01:51.461114+08:00。证据在 docs/local/0083-phonon-groups/link-verification.json。

## 目录命名统一补充

2026-12-02 后续按用户要求统一所有分 q 执行路径的实体 `qNNNN` 目录；源码、回归、安装与正式 28 点完成状态见 [分 q 点目录统一验收](q-directory-unification.md)。以上原始分组验收保留当时的操作与状态。

# 功能规格：EPW 统一强制开启 use_ws

**Issue**：[0080 / IKXQKQ](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKXQKQ)

**创建日期**：2026-11-24

**实施依据**：用户已明确要求“新建一个 issue 和 spec，然后落地代码。完成重新编译。然后 git push 到远程。”本次直接执行该完整授权，不虚构单独的草案确认。

## 原始需求记录

**`use_ws=.true.` 明显改善了 SiP₂ 的 Γ–X 声子谱。** 粗模型作业 `1529594` 和 Γ–X 插值作业 `1529599` 都正常结束。我用原始频率重新核对了 101 个 q 点的坐标，并在每个点对 72 个频率排序后比较。 [计算日志 (line 116)](/data/home/mayuan/code/dftflow/examples/SiP2/test/use-ws/path/epw.out:116) · [对照数据](/Volumes/edisk/4.my_coorperation/2026.3_SiP2_Gouhuiyang/workspace4AI/SiP2/use-ws-review/comparison.json)

| 与 QE `asr='crystal'` 比较 | `use_ws=false` | `use_ws=true`   |
| ----------------------- | -------------- | --------------- |
| Γ–X 全部频率的均方根差           | 3.300 cm⁻¹     | **0.344 cm⁻¹**  |
| `q=(0.22,0,0)` 的第三低频率   | 65.384 cm⁻¹    | **39.835 cm⁻¹** |
| 上述频率与 QE 的差值幅度          | 25.546 cm⁻¹    | **0.003 cm⁻¹**  |



**衰减图上的远距离大点需要按插值实际使用的矩阵元判断。** 我追到了 `25.70 Å` 处的一个例子：原始 `decay.H` 显示最大值为 `1.030 Ry`，恰好等于 `R=0` 的值。但这个最大值对应的轨道对在 `wigner.fmt` 中标为零权重，插值时被剔除。只看该晶格向量上有非零权重的元素，最大值在进一步除以简并度之前已降到 `0.171 Ry`。因此，原生衰减图上的这个峰会夸大实际使用的远距离项。电声矩阵尾部还需按同样的权重规则单独检查。 [原生衰减对照图](/Volumes/edisk/4.my_coorperation/2026.3_SiP2_Gouhuiyang/workspace4AI/SiP2/use-ws-review/decay-use-ws.png) · [EPW 衰减输出源码 (line 217)](/data/home/mayuan/soft/qe-7.4.1-amd-oneAPI2024/EPW/src/bloch2wannier.f90:217)

我建议**复用新粗模型，先补完整高对称路径和同网格的声子态密度对照**。目前验证覆盖 Γ–X，已经足以解释先前最明显的偏差。新 `epmatwp` 从 **39.24 GiB** 增到 **252.43 GiB**，后续提交前要按新文件体积核对内存和 I/O。本次完成的是结果核查，正式模型与作业沿用原有设置。



所以我建议：&#x628A;**`use_ws=.true.`设为默认的参数，在 epw 的计算过程中，一定要开启这个参数。**



新建一个 issue 和 spec，然后落地代码。完成重新编译。然后 git push 到远程。

## 附件与推断来源

原文中的日志、JSON、源码及 PNG 是其他主机的本地链接，本机未取得文件；表格数值为用户提供的核查结果，不记为本轮科学复测。没有新增上传图片。

```yaml
images:
  - id: IMG-001
    upload_order: 1
    original_name: decay-use-ws.png
    locator: /Volumes/edisk/4.my_coorperation/2026.3_SiP2_Gouhuiyang/workspace4AI/SiP2/use-ws-review/decay-use-ws.png
    status: unavailable
    user_context: 原生衰减对照图
    related: [US1]
    sha256: null
    media_type: image/png
    dimensions_px: null
    verification: 2026-11-24，本机无该外部主机文件，未声称归档或读取。
```

AI 实施解释：将“一定要开启”落实为省略时自动开启、显式关闭时报错；只改变 DFTFlow 生成的 EPW 输入，不宣称所有材料插值均已收敛。

## 背景与目标

消除对 EPW 原生关闭默认值的依赖，让所有阶段显式使用原子／轨道对相关的 Wigner–Seitz 插值选择。

## 用户场景与验收

### US1：省略参数也保持开启（P1）

用户直接使用原有配置运行，生成的每个 EPW 输入均显式包含一条 `use_ws = .true.`。优先级理由：用户要求所有 EPW 计算必须开启。

独立验收：用现有配置生成 Wannier、粗模型、比较重读、细矩阵、超导输入，以及第 9 步两类输入，解析并检查实际 namelist。

### US2：明确关闭会被阻止（P1）

用户显式填 `true` 可正常使用；填 `false`、字符串、数字等值时在科学执行前收到指向实际配置字段的英文错误。

独立验收：平层、八阶段、独立展宽、第 9 步均覆盖，配置往返后仍开启。

### 边界与异常

- EPW `use_ws` 与 Wannier90 `use_ws_distance` 为不同参数；本次只约束前者。
- 不改写旧输入、日志或模型；旧模型不能仅因新默认值被认定为已开启，既有实际输入一致性核验继续生效。
- 不从该开关推断科学收敛；不自动调整 Slurm、MPI、内存或 I/O。

## 功能需求

- **FR-001**：所有生成的 EPW 输入必须且只能显式写一条 `use_ws = .true.`。
- **FR-002**：省略字段自动补全，显式 true 接受，false 与非布尔值拒绝并报告配置位置。
- **FR-003**：覆盖第 5～8 步、比较重读、独立展宽及第 9 步；适配平层、八阶段及既有受控导入，往返保持相同有效参数。
- **FR-004**：更新当前说明，完成合理回归、固定入口重新编译发布、Git 提交和向 Gitee master 推送。

## 成功标准

- **SC-001**：代表性生产输入生成测试全部包含唯一 true；QE 输入不增加此字段。
- **SC-002**：显式关闭与类型错误的配置全部在调用原生程序之前失败；省略与显式 true 的有效参数相同。
- **SC-003**：相关回归通过，安装入口可启动，Gitee master 包含对应源码和 Spec。

## 假设与依赖

沿用 EPW 已支持的 use_ws 参数及现有输入生成／实际输入一致性检查。不新增依赖、存储或算法；0061 配置框架、0077 比较分支和 0078 第 9 步均已存在。

## 待确认决策与澄清记录

无高影响未决项；用户已授权创建、实现、编译和推送，不另记未经发生的草案确认。

## 范围外事项

SiP₂ 新科学作业、完整路径和 DOS 数值验收、加权衰减重绘、旧模型迁移及科学收敛证明。252.43 GiB 是用户报告的该材料模型体积，不作为通用资源值。

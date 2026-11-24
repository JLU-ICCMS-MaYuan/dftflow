# 验收记录

## 验收范围

本轮验证 DFTFlow 参数与程序交付；没有提交 SiP₂ 或其他新科学计算，不宣称完成完整路径／DOS 或科学收敛验收。用户外部链接的图片与数值原件本机未取得，不作为本轮测试产物。

## 代码与回归证据

2026-11-24，配置边界补全 INPUTEPW.use_ws=true；显式 false／非布尔值在解析或原生编辑时拒绝。公共输入应用、历史无配置超导模板及第 9 步白名单均已覆盖。

共 **170 项通过、5 项既有忽略、0 项最终失败**：

| 验证 | 结果 | 证据与命令 |
| --- | --- | --- |
| 新参数契约 | 6 通过 | `--test use_ws`；覆盖平层／八阶段、序列化、独立展宽、第 9 步、关闭拒绝、原生编辑与实际生成输入 |
| 既有配置和程序参数 | 45 通过、1 忽略 | `--test native_stage_config --test common_stage_config --test flat_stage_config --test path_coupling_optional_config --test program_paths` |
| Wannier／粗／细输入 | 1 通过 | `--test interpolation epw_config_renders_and_requires_energy_reference` |
| 超导实际输入 | 1 通过 | `--test superconductivity native_attempt_runs_one_temperature_keeps_failure_and_refuses_repeat`；覆盖无配置快照的 iso／aniso 输入 |
| 粗模型与路径／DOS 分支 | 1 通过 | `--test three_stage_execution coarse_0077_model_then_independent_restarts_and_separate_exports`；实际生成的 model／band／DOS 输入都含 true |
| 第 9 步公开入口 | 1 通过 | `--test three_stage_execution path_0078_public_single_submit_completes_three_tasks_and_redraws_offline`；两类 EPW 输入都含 true |
| EPW 库回归 | 115 通过、4 忽略 | `--lib`；既有显式真实数据输入型忽略用例未计通过 |

上述命令均以 `bash scripts/build-native.sh test --release --locked -p epwflow` 为前缀。隔离替身验证的是程序和输入契约，不是 EPW 科学求解。最终回归前发现并修复第 9 步独立白名单遗漏；新增测试断言的一处变量作用域错误已修复并重跑通过。未把初始失败算作通过。

原始日志留在本机忽略目录 `docs/local/0080-epw-use-ws/`。Spec 原文与用户原始需求比对、相对链接和 `git diff --check` 均通过。

## 编译与固定入口

`bash scripts/build-native.sh build --release --locked -p epwflow --bins` 成功，已覆盖 `bin/epwflow/` 下 epw_phonon、epw_wannier、epw_superconductivity、epw_clear 四个固定入口；没有创建版本目录或旧命令备份。

四个安装文件均与本次 release 制品 SHA-256 一致，四个 `--help` 均退出 0。安装后的 epw_wannier 对隔离的 use_ws=false 配置执行 `--check`，在配置边界退出非零并指出 `8.epw-aniso.use_ws`，未启动原生程序。哈希、退出码及错误全文见本机 `docs/local/0080-epw-use-ws/installed-checks.json`。

## 远程发布

源码提交 `022238d7e22946e333c0a978969e7849c3d4a01d` 已推送 Gitee `origin/master`，推送前远程与本地基线一致，没有合并或强推。

2026-11-24T21:05:11+08:00，以 mayuan_JLUPHY 身份使用已认证 Gitee contents API 读取 master 的 Spec，base64 解码后与本地 6225 字节完全相同，确认包含当前 Issue IKXQKQ 反向链接；公开 [Spec 页面](https://gitee.com/mayuan_JLUPHY/dftflow/blob/master/docs/specs/0080-epw-use-ws-required/spec.md) 返回 HTTP 200，并核对页面为该文件。Issue 正文已回写上述 URL，重新读取响应确认正文与唯一 type-feature 标签正确。双向链接核验完成；API／HTML 响应副本保存于本机忽略证据目录。

## 收敛结果与边界

FR-001～003、SC-001～002 和两项用户故事已由上述回归覆盖；FR-004／SC-003 的编译安装、远程源码提交及双向链接也已核验，T001～T005 全部完成。未新增算法、依赖、配置副本或资源估算。单一配置约束复用既有生成链，符合 KISS、DRY 和单一职责；不扩展科学计算与存储机制，符合 YAGNI。

旧粗模型保留原始输入；既有 collect_coarse 实际输入一致性比较包含 use_ws，新版不会把关闭模型自动改为开启。本次没有对旧计算目录进行迁移或重算。

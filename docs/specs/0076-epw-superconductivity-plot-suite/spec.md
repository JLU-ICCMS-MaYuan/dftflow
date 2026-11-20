# 0076：EPW 超导计算自动绘图套件

> **当前协作入口（2026-11-20）**：[Gitee Issue IKWRV4](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRV4)。协作状态以 Gitee 为准；下文的 GitHub 入口及旧的本地未发布说明保留历史语境。本目录保留历史编号，Gitee 远程设计文件链接待代码发布后核验。

**关联 Issue**: [#76](https://github.com/JLU-ICCMS-MaYuan/dftflow/issues/76)  
**状态**: 2026-11-20 自动收尾及公开重绘已实现并完成专项验证；历史科学与性能限制见验收记录
**创建时间**: 2026-11-18  
**最后更新**: 2026-11-20

## 1. 目标

为 EPW 超导计算工作流提供自动绘图功能，在 Tc 求解完成后生成五类对标 Mori Tutorial (Phys. Rev. B 87, 024505) 的物理分析图表，并按照原始计算目录结构镜像输出到 `results/8.epw-superconductivity/`。

## 2. 背景

### 2.1 当前状态

- EPW 超导计算已完成 Tc 求解流程（Issue #61, #75）
- 计算输出包含丰富的物理数据文件（λ 分布、能隙、态密度等）
- 用户需手动使用 gnuplot 或 Python 绘图
- 缺乏标准化的可视化输出

### 2.2 参考论文

Mori Tutorial: [Phys. Rev. B 87, 024505 (2013)](https://journals.aps.org/prb/abstract/10.1103/PhysRevB.87.024505)  
PDF 位置: `examples/MgB2/Wed.9.Mori.pdf`

论文给出了 EPW 超导计算的五类标准图表：
- Fig. 6: 电声耦合强度三联图
- Fig. 7: 虚频/实频能隙对比
- Fig. 8: 各向异性能隙温度演化（MgB₂）
- Fig. 2: 各向同性能隙温度演化（Pb）
- Fig. 9: 超导态密度

## 3. 需求定义

### 3.1 功能需求

#### FR-001: 自动触发绘图
- **描述**: `epw_superconductivity` CLI 完成 Tc 求解后自动绘图
- **触发条件**: `manifest.json` 中 `complete: true`
- **输出位置**: `results/8.epw-superconductivity/<相对路径>`

#### FR-002: 手动绘图模式
- **描述**: 提供 `--plot-only` 参数跳过计算直接绘图
- **用例**: 用户调整绘图参数或补绘缺失图表
- **行为**: 读取已有数据文件，不触发 EPW 计算

#### FR-003: 图 1 - 电声耦合三联图
- **数据源**:
  - 左图: `MgB2.lambda_pairs` (列 1:2)
  - 中图: `MgB2.lambda_k_pairs`
  - 右图: `MgB2.a2f` (列 1:2 为 α²F, 列 1:12 为累计 λ)
- **布局**: 水平三联图，共享 X 轴类型（能量/频率）
- **样式**:
  - 左/中: 黑色直方图（bin size 自适应）
  - 右: 双 Y 轴，黑线（α²F）+ 红线（λ）

#### FR-004: 图 2 - 虚频/实频能隙
- **数据源**:
  - 左图: `MgB2.imag_aniso_XXX.XX` (列 1:4)
  - 右图: `MgB2.pade_aniso_XXX.XX` (列 1:5)
- **布局**: 水平双联图
- **样式**:
  - 左: 黑色密集散点（无连线）
  - 右: 灰色半透明散点（采样后绘制，避免百万点）
- **性能约束**: 右图文件 ~70MB，需采样（如每 100 点取 1 点）

#### FR-005: 图 3 - 各向异性能隙温度演化
- **数据源**: 跨温度的 `MgB2.imag_aniso_gap0_XXX.XX` 文件
- **布局**: 单面板，只展示当前参数目录的 μ*。
- **样式**: 蓝色分布线，每个温度使用当前 aniso 目录原生 gap0 分布，不跨温度连接 k 点。
- **X 轴**: Temperature (K)，**Y 轴**: Δ_{nk}(T) (meV)

#### FR-006: 图 4 - 各向同性能隙温度演化
- **数据源**: `MgB2.imag_iso_XXX.XX` 提取前导能隙
- **布局**: 单面板，只读取当前 iso 参数目录。
- **样式**: 蓝色点 + 虚线连接
- **X 轴**: Temperature (K)，**Y 轴**: Δ₀ (meV)

#### FR-007: 图 5 - 超导态密度
- **数据源**: 
  - `MgB2.qdos_XX` 列 2
  - `epw1.out` 中的费米面 DOS（归一化因子）
- **布局**: 单面板，读取当前方法当前 μ* 的 qdos；优先 10 K，否则使用最低可用温度并标注。
- **样式**: 黑色实线
- **X 轴**: ω (meV)，**Y 轴**: N_S(ω)/N_F
- **归一化**: qdos 第 2 列 / epw1.out 中的 DOS 值

#### FR-008: 多格式输出
- **支持格式**: SVG（默认）、PNG、PDF
- **配置**: 根级 `[plot].formats = ["svg", "png"]`（复用现有声子配置）
- **命名规则**:
  - `coupling_strength.svg`
  - `gap_imaginary_real.svg`
  - `aniso_gap_vs_T.svg`
  - `iso_gap_vs_T.svg`
  - `superconducting_dos.svg`

#### FR-009: 目录层级镜像
- **输入**: `8.epw-superconductivity/01.k8x8x4-q4x4x4-.../aniso-mu0.1-.../`
- **输出**: `results/8.epw-superconductivity/01.k8x8x4-q4x4x4-.../aniso-mu0.1-.../`
- **行为**: 保持相对路径一致，自动创建中间目录

### 3.2 非功能需求

#### NFR-001: 性能
- **目标**: MgB₂ 完整数据集（10+ 温度点）绘图 < 30 秒
- **约束**: 70MB 实频文件不触发 OOM（< 2GB 内存峰值）
- **策略**: 
  - 流式解析大文件
  - 采样策略：每 N 点取 1 点（N 根据文件大小自适应）
  - 并行绘图：五类图表独立，使用 `rayon`

#### NFR-002: 容错性
- **缺失文件**: 跳过对应图表，记录警告，不中断整体流程
- **损坏数据**: 检查列数、温度标签一致性，拒绝明显错误的文件
- **部分温度**: 温度演化图容许不连续温度点

#### NFR-003: 可维护性
- **模块化**: 五类图表独立模块，便于后续扩展
- **测试**: 使用 `examples/MgB2/ubuntu/run` 真实数据编写集成测试
- **文档**: 更新 `epwflow/README.md` 和 `native-stage-config.md`

## 4. 架构设计

### 4.1 模块结构

```
epwflow/src/superconductivity/
├── plot/
│   ├── mod.rs              # 公共接口：PlotTask, PlotConfig
│   ├── coupling.rs         # FR-003: 电声耦合三联图
│   ├── gap_frequency.rs    # FR-004: 虚频/实频能隙
│   ├── gap_temperature.rs  # FR-005, FR-006: 能隙温度演化
│   ├── dos.rs              # FR-007: 超导态密度
│   └── io.rs               # 数据文件解析器
└── ...

crates/qf-plot/src/
├── superconductivity.rs    # 底层绘图原语（复用 phonon 样式）
└── ...
```

### 4.2 数据结构

```rust
// epwflow/src/superconductivity/plot/mod.rs

pub struct PlotTask {
    pub work_dir: PathBuf,
    pub result_dir: PathBuf,
    pub formats: Vec<PlotFormat>,
    pub data_files: DataFiles,
}

pub struct DataFiles {
    pub lambda_pairs: Option<PathBuf>,
    pub lambda_k_pairs: Option<PathBuf>,
    pub a2f: Option<PathBuf>,
    pub imag_aniso: Vec<(f64, PathBuf)>,  // (temperature_K, path)
    pub pade_aniso: Vec<(f64, PathBuf)>,
    pub imag_iso: Vec<(f64, PathBuf)>,
    pub qdos: Vec<(f64, PathBuf)>,
    pub epw1_out: Option<PathBuf>,
}

pub enum PlotFormat {
    Svg,
    Png,
    Pdf,
}

// epwflow/src/superconductivity/plot/io.rs

pub struct CouplingData {
    pub lambda_pairs: Vec<f64>,
    pub lambda_k: Vec<f64>,
    pub a2f_omega_mev: Vec<f64>,
    pub a2f_values: Vec<f64>,
    pub lambda_cumulative: Vec<f64>,
}

pub struct GapData {
    pub temperature_k: f64,
    pub frequencies_mev: Vec<f64>,
    pub gaps_mev: Vec<Vec<f64>>,  // [freq][state]
}

pub struct DosData {
    pub temperature_k: f64,
    pub omega_mev: Vec<f64>,
    pub dos_normalized: Vec<f64>,
    pub fermi_dos: f64,
}
```

### 4.3 数据流

```
┌─────────────────────┐
│ epw_superconductivity│
│ CLI 主流程           │
└──────────┬──────────┘
           │ Tc 求解完成
           ▼
┌─────────────────────┐
│ plot::scan_data()   │
│ 扫描 manifest.json  │
│ 识别已完成 attempt  │
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│ plot::io::parse_*() │
│ 解析 MgB2.* 文件    │
│ 转换为 Rust 结构体  │
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│ rayon::par_iter()   │
│ 并行绘制五类图表    │
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│ qf_plot::render()   │
│ 生成 SVG/PNG/PDF    │
└──────────┬──────────┘
           │
           ▼
┌─────────────────────┐
│ 写入 results/ 镜像  │
│ 保持相对路径一致    │
└─────────────────────┘
```

### 4.4 CLI 集成

```rust
// epwflow/src/bin/epw_superconductivity.rs

#[derive(Parser)]
struct Args {
    // ... 现有参数 ...
    
    /// 仅绘图，不执行 Tc 求解
    #[arg(long)]
    plot_only: bool,
    
    /// 跳过绘图（即使 Tc 求解完成）
    #[arg(long)]
    skip_plot: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    
    if args.plot_only {
        // 直接读取已有数据绘图
        plot::execute_plot_only(&args.config)?;
        return Ok(());
    }
    
    // ... 现有 Tc 求解逻辑 ...
    
    if !args.skip_plot && manifest.complete {
        plot::auto_plot(&manifest, &args.config)?;
    }
    
    Ok(())
}
```

## 5. 实施细节

### 5.1 大文件采样策略

```rust
// epwflow/src/superconductivity/plot/io.rs

const LARGE_FILE_THRESHOLD: u64 = 10 * 1024 * 1024; // 10 MB
const TARGET_POINTS: usize = 10_000;

fn parse_pade_aniso(path: &Path) -> Result<GapData> {
    let metadata = fs::metadata(path)?;
    let file_size = metadata.len();
    
    if file_size > LARGE_FILE_THRESHOLD {
        // 采样模式：估算总行数，计算采样步长
        let estimated_lines = file_size / 50; // 假设每行 ~50 字节
        let sample_step = (estimated_lines / TARGET_POINTS as u64).max(1);
        
        parse_with_sampling(path, sample_step as usize)
    } else {
        parse_all_lines(path)
    }
}
```

### 5.2 费米面 DOS 提取

```rust
// epwflow/src/superconductivity/plot/io.rs

fn extract_fermi_dos(epw1_out: &Path) -> Result<f64> {
    let content = fs::read_to_string(epw1_out)?;
    
    // 匹配多种格式
    let patterns = [
        r"DOS\(states/spin/eV/Unit Cell\) = \s*([\d.]+)",
        r"Fermi level \(eV\) = \s*[\d.]+\s+DOS = \s*([\d.]+)",
    ];
    
    for pattern in &patterns {
        if let Some(caps) = Regex::new(pattern)?.captures(&content) {
            return Ok(caps[1].parse()?);
        }
    }
    
    // 默认值 + 警告
    eprintln!("Warning: Could not extract Fermi DOS, using default 1.0");
    Ok(1.0)
}
```

### 5.3 绘图样式配置

```rust
// crates/qf-plot/src/superconductivity.rs

pub struct ScStyle {
    pub line_width: f64,
    pub point_size: f64,
    pub colors: ScColors,
}

pub struct ScColors {
    pub primary: RGB,       // 黑色 #000000
    pub secondary: RGB,     // 红色 #DC143C（累计 λ）
    pub aniso_gap: RGB,     // 蓝色 #1E90FF（温度演化）
    pub real_gap_alpha: f64, // 实频能隙透明度 0.3
}

impl Default for ScStyle {
    fn default() -> Self {
        Self {
            line_width: 1.0,  // 复用电子能带宽度
            point_size: 2.0,
            colors: ScColors {
                primary: RGB::new(0, 0, 0),
                secondary: RGB::new(220, 20, 60),
                aniso_gap: RGB::new(30, 144, 255),
                real_gap_alpha: 0.3,
            },
        }
    }
}
```

## 6. 测试策略

### 6.1 单元测试

```rust
// epwflow/src/superconductivity/plot/io.rs

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_parse_lambda_pairs() {
        let path = Path::new("test_data/MgB2.lambda_pairs");
        let data = parse_lambda_pairs(path).unwrap();
        assert!(data.len() > 0);
        assert!(data.iter().all(|x| x.is_finite()));
    }
    
    #[test]
    fn test_parse_large_pade_file() {
        // 测试 70MB 文件采样
        let path = Path::new("examples/MgB2/ubuntu/run/.../MgB2.pade_aniso_020.00");
        let data = parse_pade_aniso(path).unwrap();
        assert!(data.gaps_mev.len() <= TARGET_POINTS);
    }
    
    #[test]
    fn test_fermi_dos_extraction() {
        let path = Path::new("test_data/epw1.out");
        let dos = extract_fermi_dos(path).unwrap();
        assert!(dos > 0.0 && dos < 100.0); // 合理范围
    }
}
```

### 6.2 集成测试

```rust
// epwflow/tests/superconductivity_plot.rs

#[test]
fn test_full_plot_pipeline() {
    let work_dir = PathBuf::from("examples/MgB2/ubuntu/run/8.epw-superconductivity/01.k8x8x4-q4x4x4-fsthick0.4eV-degaussw0.1eV/aniso-mu0.1-Tc20-40-degaussq0.5meV");
    let result_dir = PathBuf::from("/tmp/test_plot_output");
    
    let task = PlotTask::from_work_dir(&work_dir, result_dir.clone()).unwrap();
    task.execute().unwrap();
    
    // 检查五类图表是否生成
    assert!(result_dir.join("coupling_strength.svg").exists());
    assert!(result_dir.join("gap_imaginary_real.svg").exists());
    assert!(result_dir.join("aniso_gap_vs_T.svg").exists());
    assert!(result_dir.join("iso_gap_vs_T.svg").exists());
    assert!(result_dir.join("superconducting_dos.svg").exists());
}

#[test]
fn test_plot_only_mode() {
    // 测试 --plot-only 不触发计算
    let output = Command::new("epw_superconductivity")
        .arg("--plot-only")
        .arg("--config").arg("examples/MgB2/ubuntu/input.toml")
        .output()
        .unwrap();
    
    assert!(output.status.success());
    // 验证没有新的 Slurm 作业提交
}
```

### 6.3 视觉回归测试

```bash
# 手动验收步骤
cd examples/MgB2/ubuntu
epw_superconductivity --plot-only --config input.toml

# 对比生成的图表与 Wed.9.Mori.pdf 中的参考图
evince results/8.epw-superconductivity/*/*.svg &
evince Wed.9.Mori.pdf &
```

## 7. 文档更新

### 7.1 README.md

```markdown
## 超导计算自动绘图

EPW 超导计算完成后会自动生成五类物理分析图：

1. **电声耦合三联图**: λ 分布、费米面 λ_k、Eliashberg 谱
2. **虚频/实频能隙**: Δ(iω) 和 Δ(ω) 对比
3. **各向异性能隙温度演化**: 多 k 点的 Δ_nk(T)
4. **各向同性能隙温度演化**: Δ₀(T) 曲线
5. **超导态密度**: N_S(ω)/N_F 归一化谱

图表输出到 `results/8.epw-superconductivity/` 并保持原始目录层级。

### 手动绘图

跳过计算直接绘图（用于调整参数或补绘）：

```bash
epw_superconductivity --plot-only --config input.toml
```

### 配置格式

在根级配置图片格式（默认 SVG）：

```toml
[plot]
formats = ["svg", "png"]  # 同时输出 SVG 和 PNG
```
```

### 7.2 native-stage-config.md

在 "Tc 求解" 章节后新增：

```markdown
## 自动绘图

完成 Tc 求解后，系统自动生成对标 Mori Tutorial (Phys. Rev. B 87, 024505) 的五类图表：

- `coupling_strength`: 电声耦合分析（三联图）
- `gap_imaginary_real`: 虚频/实频能隙对比
- `aniso_gap_vs_T`: 各向异性能隙温度演化
- `iso_gap_vs_T`: 各向同性能隙温度演化（如有 iso 计算）
- `superconducting_dos`: 超导态密度

图表自动镜像到 `results/8.epw-superconductivity/`，保持与计算输出相同的目录层级。

若需要跳过绘图（如调试 Tc 求解），使用 `--skip-plot` 参数。
```

## 8. 风险与缓解

| 风险 | 影响 | 概率 | 缓解措施 |
|------|------|------|----------|
| 70MB 实频文件 OOM | 高 | 中 | 采样策略 + 流式解析 |
| epw1.out 格式变化 | 中 | 低 | 多版本正则 + 默认值 |
| 温度点缺失 | 低 | 中 | 容错跳过 + 警告提示 |
| 绘图时间过长 | 中 | 低 | 并行绘图 + 性能测试 |
| 论文图表不匹配 | 高 | 低 | 视觉回归 + 用户反馈 |

## 9. 验收标准

### 9.1 功能完整性

- [ ] 五类图表全部绘制成功（使用 MgB₂ ubuntu 真实数据）
- [ ] 目录层级与 `8.epw-superconductivity` 完全一致
- [ ] 支持 `--plot-only` 跳过计算
- [ ] 支持 `--skip-plot` 禁用绘图
- [ ] 支持 SVG/PNG/PDF 多格式输出

### 9.2 数据准确性

- [ ] 图 1 与 Mori Fig. 6 视觉对照吻合（λ 峰值位置、α²F 形状）
- [ ] 图 2 虚频能隙单调递减
- [ ] 图 3-4 温度演化曲线单调性符合物理预期（温度升高能隙减小）
- [ ] 图 5 超导态密度归一化正确（N_F 读取准确）

### 9.3 性能要求

- [ ] MgB₂ ubuntu 全数据（10+ 温度点）绘图 < 30 秒
- [ ] 70MB 实频文件不触发 OOM（内存峰值 < 2GB）
- [ ] 五类图表并行绘制（CPU 多核利用）

### 9.4 鲁棒性

- [ ] 缺失 `lambda_pairs` 时跳过图 1 左图，不中断流程
- [ ] 缺失 `epw1.out` 时使用默认 N_F=1.0 并警告
- [ ] 仅有部分温度点时正常绘制图 3-4

### 9.5 代码质量

- [ ] 通过所有单元测试（数据解析、采样逻辑）
- [ ] 通过集成测试（完整绘图流程）
- [ ] 代码审查无阻塞问题
- [ ] 文档更新完整（README + native-stage-config）

## 10. 时间线

| 阶段 | 任务 | 预计时间 | 负责人 |
|------|------|----------|--------|
| Phase 1 | 数据解析模块 + 单元测试 | 2 天 | GPT |
| Phase 2 | 核心绘图实现（五类图） | 3 天 | GPT |
| Phase 3 | CLI 集成 + 目录镜像 | 1 天 | GPT |
| Phase 4 | 集成测试 + 文档 | 1 天 | GPT |
| 验收 | 视觉回归 + 性能测试 | 1 天 | Claude |

**总计**: 约 7-8 天

## 11. 参考资料

### 11.1 外部资源

- 论文: [Phys. Rev. B 87, 024505 (2013)](https://journals.aps.org/prb/abstract/10.1103/PhysRevB.87.024505)
- Tutorial PDF: `examples/MgB2/Wed.9.Mori.pdf`
- EPW 官方文档: [EPW v5.9](https://docs.epw-code.org/)

### 11.2 内部代码

- 现有绘图模块: `crates/qf-plot/src/electronic.rs`（能带对比）
- 声子绘图: `epwflow/src/delivery/native_plot.rs`
- 格式配置: `crates/qf-plot/src/formats.rs`
- 超导求解: `epwflow/src/superconductivity/`

### 11.3 测试数据

- MgB₂ 完整数据集: `examples/MgB2/ubuntu/run/8.epw-superconductivity/`
- 包含文件:
  - `MgB2.lambda_pairs`
  - `MgB2.lambda_k_pairs`
  - `MgB2.a2f`
  - `MgB2.imag_aniso_*.00`
  - `MgB2.pade_aniso_*.00` (~70MB)
  - `MgB2.qdos_*`
  - `epw1.out`

## 12. 后续扩展

### 短期（不在本 Spec 范围）

- 可选组合图 `summary_all.svg`（五图合并）
- 支持用户自定义颜色主题
- 各向异性能隙的 3D 费米面投影

### 长期

- 交互式 HTML 版本（使用 plotly.js）
- 与 Jupyter Notebook 集成
- 自动生成 LaTeX 论文插图代码

---

**Spec 作者**: Claude Opus 5.5  
**审核**: 待定  
**批准**: 待定

## 13. 本轮回测边界（2026-11-18）

本轮授权为“你来完成 #76的剩余回测”。保留前文设计与原验收门，实际测试结果及缺口见 [acceptance.md](acceptance.md)；任务以 [tasks.md](tasks.md) 的技术证据为准，不将合成样本通过写成真实 MgB₂ 五图通过。

原生 EPW 的三列 λ 分布与五列 gap0 分布和示意样本不同。λ 分布保留既有密度，逐状态温度曲线从完整四列 imag_aniso 提取首 Matsubara 频率，不把分布箱当成 k 点。手动绘图允许检查已有部分数据；自动触发依赖编号第 8 步的科学完成核验，不凭文件存在或进程零退出码放行。

本轮不新增科学计算，不修改原始数据、输入参数或质量标准。Plan 中的增量时间戳和解析缓存尚未实现，不作为当前功能；本轮重绘直接读取已有文本，不新增缓存机制。

## 14. 方案 B：完整五类图补充计算（2026-11-19）

### 14.1 当前数据状态盘点

**✅ 已有数据**（第 7 步和第 8 步已生成，无需重新计算）：

1. **图 1 电声耦合三联图数据**（第 7 步 epw-fine 已生成）：
   - `run/7.epw-fine/.../MgB2.lambda_pairs` - λ_{nk,mk+q} 分布（44 KB）
   - `run/7.epw-fine/.../MgB2.lambda_k_pairs` - 费米面 λ_k（15 KB）
   - `run/8.epw-superconductivity/.../source.a2f` - α²F(ω) 和累计 λ

2. **图 3 各向异性能隙温度演化**（第 8 步已生成）：
   - `MgB2.imag_aniso_gap0_020.00` - 20K 各向异性能隙分布
   - `MgB2.imag_aniso_gap0_030.00` - 30K 各向异性能隙分布
   - `MgB2.imag_aniso_gap0_040.00` - 40K 各向异性能隙分布

3. **图 4 各向同性能隙温度演化**（第 8 步已生成）：
   - `MgB2.imag_iso_020.00` - 20K 各向同性能隙
   - `MgB2.imag_iso_030.00` - 30K 各向同性能隙
   - `MgB2.imag_iso_040.00` - 40K 各向同性能隙

**❌ 缺失数据**（需要重新计算第 8 步）：

1. **图 2 实频能隙**（需要 Padé 解析延拓）：
   - `MgB2.pade_aniso_020.00` - 20K 实频能隙（6 列：ω, ε_nk, Re[Z], Im[Z], Re[Δ], Im[Δ]）
   - `MgB2.pade_aniso_030.00` - 30K 实频能隙
   - `MgB2.pade_aniso_040.00` - 40K 实频能隙

2. **图 5 超导态密度**（可选，需要 qdos 输出）：
   - `MgB2.qdos_020` - 20K 超导态密度
   - `MgB2.qdos_030` - 30K 超导态密度
   - `MgB2.qdos_040` - 40K 超导态密度

### 14.2 补充计算参数说明

根据 **Mori PDF 第 23-27 页**的说明，需要在第 8 步配置中添加以下参数：

#### EPW 输入参数

**`lpade = .true.`**（启用 Padé 解析延拓）
- **功能**：将虚频轴（imaginary axis）上的能隙 Δ(iω_n) 解析延拓到实频轴（real axis）Δ(ω)
- **原理**：使用 Padé 近似（有理函数逼近）将 Matsubara 频率点延拓到连续实频
- **输出**：生成 `MgB2.pade_aniso_XXX.XX` 和 `MgB2.pade_iso_XXX.XX` 文件

**`npade = 50`**（Padé 延拓采样比例）
- **功能**：使用 50% 的 Matsubara 频率点进行 Padé 延拓
- **取值范围**：通常 30-70%
- **建议值**：50（平衡精度和稳定性）

**qdos 自动输出**
- **功能**：EPW 5.9 在 `lpade` 成功后调用 `dos_quasiparticle`
- **输出**：生成 `MgB2.qdos_XX` 文件（首行为 `w [eV] N_S/N_F`，第二列已归一化）
- **注意**：不添加 `qdos_k`；绘图不再重复除以 `N_F`

### 14.3 具体操作步骤

**参考文档**：[operation-manual.md](operation-manual.md)（完整操作手册，包含详细命令和问题排查）

#### 步骤 1：修改配置文件

编辑 `examples/MgB2/ubuntu/input.toml`：

```toml
# 在 [stages."8.epw-superconductivity".iso] 部分（约第 321 行）
lpade = true          # 从 false 改为 true
npade = 50            # 新增这一行

# 在 [stages."8.epw-superconductivity".aniso] 部分（约第 360 行）
lpade = true          # 从 false 改为 true
npade = 50            # 新增这一行

# 图 5 不需要额外开关；lpade 成功后 EPW 5.9 自动生成 qdos_*
```

#### 步骤 2：清理旧数据并重新计算

```bash
cd /home/mayuan/code/dftflow/examples/MgB2/ubuntu

# 清理旧的第 8 步数据（因为输入参数变化）
rm -rf run/8.epw-superconductivity

# 重新提交第 8 步超导计算
epw_superconductivity --stage superconductivity -c input.toml -s
```

**预计运行时间**：
- 各向同性（iso）：约 5-10 分钟（12 MPI 进程）
- 各向异性（aniso）：约 15-30 分钟（12 MPI 进程）

#### 步骤 3：监控和验证

```bash
# 监控作业状态
squeue -u $USER

# 查看日志
tail -f run/8.epw-superconductivity/01.k8x8x4-q4x4x4-fsthick0.4eV-degaussw0.1eV/aniso-mu0.1-Tc20-40-degaussq0.5meV/slurm-epw.log

# 计算完成后，验证新生成的 Padé 文件
ls -lh run/8.epw-superconductivity/01.k8x8x4-q4x4x4-fsthick0.4eV-degaussw0.1eV/aniso-mu0.1-Tc20-40-degaussq0.5meV/MgB2.pade_aniso_*

# 预期输出：
# MgB2.pade_aniso_020.00  (~1-10 MB，取决于采样点数)
# MgB2.pade_aniso_030.00
# MgB2.pade_aniso_040.00
```

#### 步骤 4：自动绘图或手动触发

计算完成后自动触发绘图，或手动执行：

```bash
# 手动触发绘图（只读模式，不重新计算）
epw_superconductivity --plot-only -c input.toml
```

#### 步骤 5：验证五类图完整性

```bash
# 检查生成的图表文件
ls -lh results/8.epw-superconductivity/01.k8x8x4-q4x4x4-fsthick0.4eV-degaussw0.1eV/*/*.{svg,png,pdf}

# 应该看到五类图（每类 SVG/PNG/PDF）：
# coupling_strength.*           - 电声耦合三联图
# gap_imaginary_real.*          - 虚频/实频能隙双联图（实频部分不再为空）
# aniso_gap_vs_T.*              - 各向异性能隙温度演化
# iso_gap_vs_T.*                - 各向同性能隙温度演化
# superconducting_dos.*         - 超导态密度（如果已有 qdos 数据）

# 对比 Mori PDF 进行视觉验证
evince ../../../examples/MgB2/Wed.9.Mori.pdf &
eog results/8.epw-superconductivity/01.k8x8x4-q4x4x4-fsthick0.4eV-degaussw0.1eV/aniso-mu0.1-Tc20-40-degaussq0.5meV/*.png &
```

### 14.4 科学验证标准

**图 2 实频能隙**（对比 Mori Fig. 7）：
- [ ] 左图：虚频能隙 Δ(iω) 随频率单调递减
- [ ] 右图：实频能隙 Re[Δ(ω)] 在费米面附近有明显结构
- [ ] 右图：Im[Δ(ω)] 在能隙边缘有峰值
- [ ] 实频面板不再为空（之前缺失 Padé 数据）

**图 5 超导态密度**（对比 Mori Fig. 9，如果生成）：
- [ ] N_S(ω)/N_F 在 ω=0 附近为零（能隙特征）
- [ ] 在能隙边缘有 BCS 型相干峰
- [ ] 高能部分趋近于 1（正常态）

### 14.5 后续任务

完成五类图的补充计算和验证后，需要：

1. **更新 acceptance.md**：记录完整五类图的真实数据验收结果
2. **修复 109 项测试失败**：更新测试夹具以适配 Issue #51 的日志格式变更（schema_version=3）
3. **更新 tasks.md**：标记 T024（真实完整五图验证）为完成
4. **提交 #76**：完成全部五类图的功能实现和真实数据验收

### 14.6 常见问题

**Q1: Padé 延拓失败，提示 "Not enough Matsubara points"**

A: 增加 `nqstep` 参数（Matsubara 频率点数）或减小 `npade` 参数：
```toml
nqstep = 1000  # 从 500 增加到 1000
npade = 30     # 从 50 减小到 30
```

**Q2: qdos 文件未生成**

A: 检查 EPW 版本（需要 5.8+），或跳过图 5 的生成：
```bash
grep "Program EPW" run/8.epw-superconductivity/.../epw.out
```

**Q3: 绘图失败但科学计算成功**

A: 查看绘图警告并检查数据文件格式：
```bash
epw_superconductivity --plot-only -c input.toml 2>&1 | grep -i "warning\|error"
head -5 run/8.epw-superconductivity/.../MgB2.pade_aniso_020.00
```


## 2026-11-19 追加需求：简洁文件名与 μ* 列表

### 原始需求记录

> 绘制出来的图片不需要在图片前面写 fig[n]\_*.{png,svg,pdf}, 这里的 n 是数字编号。我就希望是干干净净的名字就行，不需要fig[n]\_

> 能不能在 input.toml里面新增需求：mu 可以输入的是列表，这样就可以一次多计算几个 mu 了！起码默认要计算 mu=0.1和 0.13

### 需求结论

- FR-010：五类分析图去掉 fig 数字前缀，使用 coupling_strength、gap_imaginary_real、aniso_gap_vs_T、iso_gap_vs_T、superconducting_dos；保留所选扩展名及参数目录层级。迁移当前示例已生成的旧名文件，避免同一结果保留两套名称。
- FR-011（用户已要求暂缓）：第 8 步 iso/aniso 的 μ* 支持列表，一次命令遍历多个值；默认列表为 [0.1, 0.13]。拟沿用原生名称 muc；原生 EPW 每次调用仍接收单个标量，由工作流展开任务，不能把列表直接写成 EPW 的 muc 数组。
- μ* 扫描必须以“方法、μ*、温度”区分请求、日志、作业和结果身份；每个值进入各自参数目录。成功组可复用，失败组独立恢复，科学完成状态覆盖整份计划，不互相覆盖数据。
- 当前只交付 FR-010；FR-011 是用户要求新增的需求记录，运行时仍只接受标量 muc。不得把 muc = [0.1, 0.13] 写入当前可运行示例，或宣称已经计算 μ*=0.13。

### 验收标准

- SC-010：新旧文件名映射明确，现有格式、图像内容和参数目录不变；后续自动／手动出图直接使用新名。
- SC-011（随 FR-011 暂缓）：一次配置两种 μ*、两种方法、三个温度，产生四组独立目录及十二个温度请求；原生每份输入使用所属 μ*，失败恢复不重复其他成功组；默认列表行为与显式配置均有回归。


## 2026-11-19 调整：单 μ* 单面板与 qdos 图

### 原始需求记录

> μ\* 列表需求已记录，默认 `[0.1, 0.13]`；**先不用实现。如果画图的话，只需要画一个 mu 对应的超导能隙随温度的变化的图就行，不需要一个图里面画2 个 mu 的子图。 帮我更新 issue 和 spec，然后实现，不需要交给 claude 实现。**
>
> 为什么没有画出来 q_dos的图？

### 当前范围

- 暂缓 FR-011／SC-011 的 μ* 列表实现，不改变当前标量 muc，不计算默认列表。
- FR-012：aniso_gap_vs_T、iso_gap_vs_T 每张图只有当前方法、当前参数目录、当前 μ* 的一个面板，取消第二组参数空面板；不跨目录借用数据。
- FR-013：superconducting_dos 也只有当前方法、当前 μ* 的一个面板，直接消费各自 qdos。保留现有简洁文件名，不另增 q_dos 命名副本。
- 电声耦合三联图和虚频／实频对比双联图保留原布局，它们的面板表示不同物理量，并不是不同 μ*。
- 图 3 保留已核验的原生 gap0 分布，图 4 保留 iso 自己的 imag_iso；qdos 原生 N_S/N_F 不重复归一化。
- SC-012：上述三类图均为 600×600 单面板；SVG 中只有一个 panel，且无 No second parameter set／Data unavailable 额外占位面板；三格式与公开 CLI 回归通过。
- SC-013：实际 qdos 图路径和 plot.log 中的原生来源相符；现有 44 份科学输入／输出哈希不变，重绘不调用科学程序。

## 2026-11-20 增补：第 8 步自动收尾与公开重绘

本次关联 [Gitee IKWRV4](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRV4)，保留原 Issue、历史编号及既有图种。以下触发条件、重绘入口、结果路径和新增验收补充并修订历史 FR-001／FR-002／FR-009；用户已确认并授权实施，新增代码与专项验证已完成，证据见验收记录。

### 原始需求记录

> 我需要你能在第 8 步也能像其他步骤一样，完成计算后可以自动提交绘图，也支持--plot 在命令行重新绘制结果

> 我需要你能在第 8 步也能像其他步骤一样，完成计算后可以自动提交绘图，也支持--plot 在命令行重新绘制结果。更新之前的 issue 和 spec，然后使用 [$big-project-planer](/home/mayuan/.codex/skills/big-project-planer/SKILL.md) 和 [$big-project-issue-manager](/home/mayuan/.codex/skills/big-project-issue-manager/SKILL.md) 来完成。

> Claude Code

最后一条答复仅指定本次独立只读方案审查者，不代表本版 Issue／Spec 已确认，也不授权 Claude 修改代码。`images: []`，本次无新增上传图片。

### 已核实的现状与目标

- 本机作业 154（iso）和 155（aniso）已正常退出，各温度有原生收敛记录；阶段日志仍为 `validation pending`，结果清单 `attempts` 为空。这是未自动收集结果的复现证据，不等于已重新核验科学结果。
- 方法脚本仅执行 EPW；自动绘图位于 `foundation/native_workspace.rs` 的完成边界，初次 `-s` 返回等待后没有自动唤醒。旧公开自动绘图测试走 `-r`，不能证明提交模式自动收尾。
- 用户需要一次 gap `-s` 即完成方法提交和后续自动核验、交付、首次绘图；不要求再次执行推进命令。iso／aniso 仍独立提交，各方法内部原生温度顺序不变，单方法同样适用。

### 用户故事与验收场景

1. **一次提交后出图（P1）**：已有直接输入有效，执行一次 `epw_superconductivity -c "input.toml" --stage superconductivity -s`；全部所选方法结束后自动收集和核验，通过后画当前请求对应的图。
2. **显式重绘（P1）**：执行同阶段 `--plot`，从已有原生绘图数据重绘到原结果目录，不运行科学程序、不提交作业、不补算上游、不改科学状态。已有兼容入口 `--plot-only` 保留。
3. **失败后恢复（P1）**：方法失败时保留成功方法和现场，不把整阶段标为完成；恢复只补所需计算。绘图失败保留科学完成、报告原因，普通重复推进不自动重试，显式 `--plot` 可重试。

### 功能要求

- **FR-014**：gap 提交模式自动安排全部所选方法结束后的结果收集、科学核验、交付和首次绘图；方法间无计算依赖，不占用父计算分配等待另一方法。触发绘图须当前全部方法通过科学核验、阶段 `Scientific status = completed`，不能仅凭 Slurm 退出 0 或历史清单字段。
- **FR-015**：重复提交／恢复不重复提交活动或未知状态的方法及收尾任务；部分提交保留已有回执。旧批次收尾不得写入新请求的状态或图，成功方法不因另一方法失败而重算。
- **FR-016**：公开 `--plot` 与兼容 `--plot-only` 只消费已有绘图数据，在 `<work_dir>/results/8.epw-superconductivity/<原相对层级>/` 重绘；不要求无关科学程序、赝势或上游计算可用，不改写科学记录。缺失图种沿用现有报因／部分诊断，不伪造数据或宣布整阶段科学成功。
- **FR-017**：`--skip-plot` 在提交后的收尾进程仍有效；结果收集和科学核验继续执行，用户之后可通过 `--plot` 补图。
- **FR-018**：首次自动绘图成功／失败与科学完成分别记录；失败报告具体原因，保留数据，普通再次推进不自动重试，显式重绘可恢复。
- **FR-019**：保留单方法、单温度、分配内 `-r` 和旧工作区读取；已结束方法可只补收尾，不重复科学计算。程序输出继续英文，不新增公开资源参数或工作区状态格式。

### 成功标准

- **SC-014**：隔离公开进程测试证明，一次 `-s` 后执行实际生成的方法／收尾脚本即可得到科学完成状态和非空图像；无第二次人工推进，依赖覆盖所有当前方法。
- **SC-015**：单／双方法、活动作业、未知回执、部分提交失败、显式恢复、旧工作区结果和过期回调均有进程回归；成功方法原生执行次数不增加，旧回调不能覆盖新请求。
- **SC-016**：公开 `--plot`、兼容 `--plot-only`、跳过后补图均通过；将 EPW／`sbatch` 设置为调用即失败，重绘仍成功，科学输入／输出和状态不变。
- **SC-017**：真实文件写入错误只使绘图失败；普通重复推进不增加绘图尝试，显式 `--plot` 在修复输出路径后成功；缺少图种不触发科学计算。
- **SC-018**：release 构建覆盖固定命令后，用已有 MgB₂ 原生输出验证新入口出图并实看图像，实际读取的科学来源不变；自动调度使用隔离进程验收，不把既有数据重绘称为新增科学计算或 Tc／网格收敛验收。

### 范围外、文档影响与确认

- 保留五类图、单 μ* 单面板、原生物理量及标量 `muc`；不调整温度、混合、网格或科学判据，不新增图种／μ* 扫描。既有 tc 搜索推进及其完成绘图入口保留，本次不扩展无人值守 Tc 搜索。
- 增补本目录 Spec、计划、契约、任务、快速验证、需求检查和验收边界；原 Gitee Issue 保留历史正文、唯一 `type-feature` 标签及现有关系，不新建重复 Issue。
- 实现后同步 `docs/overview/epwflow/README.md`、`native-superconductivity.md`、`native-stage-config.md` 和 `epwflow/README.md`；核对根 `README.md` 中自动绘图的使用说明，受影响时同步修订。
- 本地文档与远程发布分别核验，未授权推送，不将远程 Spec 链接标为已验证，不直接关闭 Issue。
- 本版完整 Issue 增补及 Spec／执行方案已获用户“确认，开始”；独立方案／代码审查、公开进程回归和固定命令真实重绘均有本次证据，不借用旧 T017／T041 勾选证明当前提交模式已完成。

### 本版确认记录

> 确认，开始

用户已明确确认此前完整展示的 Issue 增补、Spec／执行方案并授权实现；本版 FR-014～019／SC-014～018 据此进入实施，历史原文与范围保持。原 Gitee Issue 已追加确认版需求并重新打开，唯一 type-feature 保留；远程 Spec 变更发布未授权，不标为已验证。

## 2026-11-20 补充缺陷：无 accounting 数据库时的排队任务

### 原始需求记录

> 为什么我刚刚执行了删除了$ rm -fr run/8.epw-superconductivity/ run/results/8.epw-superconductivity/ run/epw-state/8.epw-superconductivity.log 之后，执行：$ epw_superconductivity -c "input.toml" --stage superconductivity -s，算完第 8 步之后没有继续绘图呢？

### 当前事实与原需求解释

- 本机作业 162／163 均原生退出 0，但没有收尾脚本或收尾作业记录。163 提交于 14:36:41，开始于 14:36:50，提交收尾时处于排队状态。
- 本机 Slurm 未启用 AccountingStorageType，仅有 jobcomp/filetxt。旧控制器回退只接受 RUNNING，使合法 PENDING 被误判为 unknown，FR-014 的收尾提交被阻断。
- 已在旧实现公开进程回归复现相同错误：selected method has no confirmed submission; finalization not submitted。此前有数据库状态替身的专项测试没有覆盖这个组合。
- FR-014／015 的“已确认提交与活动任务”包含合法排队状态；修正在状态读取源头识别已知非终态，不能把未知状态猜作排队。终态仍从原记账／完成日志读取；科学启动仍要求真实 RUNNING 且节点已分配。
- 本次不改变用户删除目录的操作要求，不新增 CLI／配置字段，不重算已完成 EPW；修复与本机恢复证据追加到验收记录。


## 2026-11-20 再次复现：排队节点范围与确认回执

### 原始需求记录

> 为什么我刚刚 又 执行了删除了$ rm -fr run/8.epw-superconductivity/ run/results/8.epw-superconductivity/ run/epw-state/8.epw-superconductivity.log 之后，执行：$ epw_superconductivity -c "input.toml" --stage superconductivity -s，算完第 8 步之后 ， 还是没有继续绘图？？？问题是什么啊？

### 原需求的故障边界

- 167／168 完成但没有收尾；固定入口与已构建源码一致。真实 held 探针 169 返回 `PENDING NumNodes=1-1`，此前替身仅使用 `NumNodes=0`，上一轮验证不能证明新工作区自动出图。
- FR-014 的依赖依据应为本批次已经确认并落盘的提交回执。对刚提交方法，不应再用瞬时运行查询推翻成功回执；未知回执及未提交方法仍拒绝，失败和完成结果仍严格核验。
- FR-015 的排队状态识别覆盖合法节点请求范围；该范围不能当作真实已分配节点，科学启动仍要求 RUNNING 和实际正节点数。
- SC-014／018 的本机故障验证增加真实空第 8 步目录的一次公开 `-s`：同时产生方法和收尾作业，自动归集及出图。手动补登记、第二次推进和显式重绘均不能替代这项验收。


## 2026-11-20 已确认增补：仅方法子目录出图与统一样式

本节修订历史 FR-005／009／012、FR-014／016 及相关图种／目录约定；旧证据不删除，当前行为以本节为准。关联原 [Gitee Issue IKWRV4](https://gitee.com/mayuan_JLUPHY/dftflow/issues/IKWRV4)。

### 原始需求记录

用户逐项确认：

> 第 8 步只保留方法子目录绘图，停用根目录旧绘图调用。
>
> 对。

> 解除完成检查对根目录旧图的依赖——当前检查还要求这 15 个文件存在，不能只删绘图调用。
>
> 认可

> 验证自动绘图和 --plot 都不会重新生成根目录文件，再定向清理这 15 张旧图及其专用数据文件。
>
> 认可。

> 额外的要求是：
>
> aniso 的超导能隙绘图风格采用： run/results/8.epw-superconductivity/gap_aniso_distribution.png 的绘制风格和效果
>
> coupling_strength的绘制风格采用：/run/results/8.epw-superconductivity/01.k12x12x12-q6x6x6-fsthick0.4eV-degaussw0.1eV/aniso-mu0.05-Tc10-55-degaussq0.5meV/coupling_strength.png
>
> gap_imaginary_real的绘制风格采用：run/results/8.epw-superconductivity/01.k12x12x12-q6x6x6-fsthick0.4eV-degaussw0.1eV/aniso-mu0.05-Tc10-55-degaussq0.5meV/gap_imaginary_real.png
>
> superconducting_dos.png的绘制风格采用：run/results/8.epw-superconductivity/01.k12x12x12-q6x6x6-fsthick0.4eV-degaussw0.1eV/aniso-mu0.05-Tc10-55-degaussq0.5meV/superconducting_dos.png
>
> 子目录里面没有绘制gap_aniso_k.png，我建议你补充上。
>
> run/results/8.epw-superconductivity/gap_temperature.png 不需要绘制，放弃。
>
> 各项同性的子目录的绘制风格和各向异性的绘制风格保持一致。&#x20;
>
> 开始写 issue 和 spec，开始落地写代码，完成回测。

### 已确认的需求与验收

- **FR-020**：编号第 8 步仅在 `<work_dir>/results/8.epw-superconductivity/<细网格>/<方法参数>/` 出图。科学归集、自动收尾、普通复用、显式 `--plot`／兼容入口均不在阶段结果根目录生成旧图或 `native.plot.json`；非编号历史交付包读取／重绘不变。
- **FR-021**：科学完成继续严格检查原生方法、温度和有效结果，解除对根目录旧图的依赖；`--skip-plot` 不影响科学完成。绘图失败保留科学结果并具体报因，重绘不改变科学状态或执行科学计算。
- **FR-022**：保留方法图文件名 `aniso_gap_vs_T`，改用参考图的蓝色横向分布柱效果：最低正 Matsubara 能隙绝对值、0.05 meV 分箱、按每温度费米面权重归一化，无温度插值／平滑。已解析方法证据为状态权重来源，不读取根目录旧绘图数据。iso 仍为自身 Δ₀(T) 标量曲线，统一字体、颜色和坐标样式，不人为构造各向异性分布。
- **FR-023**：aniso 方法目录补充 `gap_aniso_k`，按实际 k 编号展示最低正 Matsubara 能隙，按温度和带区分，不把行号当 k 编号、不冒充高对称路径；无可信映射具体报因，其他图继续。coupling_strength 三联、gap_imaginary_real 双联和 superconducting_dos 单面板保留用户指定子目录风格及物理量，iso 共用适用样式。停止混合统计图 gap_temperature 和总览 summary。
- **FR-024**：确认新流程通过回归及真实重绘后，只清理当前工作区阶段结果根目录的旧5类×3格式及专用 `native.plot.json`，不删除科学数据、方法子目录或未知文件；先保存用户指定参考图。无需重新执行 EPW。
- **SC-019**：公开进程回归先在旧实现失败，证明一次提交自动收尾／显式重绘／跳过后补图均只写方法子目录，根目录没有上述16个旧文件。
- **SC-020**：根目录旧图全部不存在时科学核验仍完成，绘图写入失败保留科学成功；重绘由科学／调度调用即失败的替身证明无计算且不改科学状态。
- **SC-021**：固定分布样本验证权重和分箱、首频率、温度归属、异常权重及重复状态拒绝；真实图与指定参考对照，颜色／柱宽／坐标含义明确。
- **SC-022**：k图真实状态映射、温度／带图例及缺失映射报因均有验证；其他三类图样式回归保留，SVG／PNG／PDF 均输出。
- **SC-023**：安装固定命令后只读重绘既有 MgB₂ 两方法，预期 aniso5图／iso4图、共27文件；科学数据及状态不变，旧根目录16文件定向清理后不再生成。真实／隔离调度验收与 Tc／网格收敛分别记录。

参考图为现有本机文件，并非新增上传附件；四张原图及哈希先保存到本机忽略目录 `docs/local/0076-superconductivity-plot/method-only-20261120/references/`，索引为 references.json。用户已明确逐项认可并要求开始实施，无新增物理参数或未决范围选择。

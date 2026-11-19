use super::super::foundation::config;
use anyhow::{ensure, Context, Result};

/// EPW 5.9 输入适配。能量参考只用于数值换算，不写成未知 namelist 开关。
pub struct EpwConfig<'a> {
    pub cfg: &'a config::Config,
    fermi_ev: Option<f64>,
    species: Option<Vec<String>>,
    bands: Option<Vec<Vec<f64>>>,
}

/// 原生 Wannier、粗网格、常规对比重读与细网格输入。
#[derive(Clone, Copy)]
pub enum NativeStage {
    WannierOnly,
    ReuseWannier,
    Coarse,
    /// 重读既有 Wannier 规范，在常规路径与 DOS 网格插值。
    Comparison,
    FineMatrices,
}

fn quoted(value: &str) -> Result<String> {
    ensure!(
        !value.contains(['\n', '\r', '\0']),
        "configuration: native input string contains control characters"
    );
    Ok(format!("'{}'", value.replace('\'', "''")))
}

impl<'a> EpwConfig<'a> {
    /// 粗模型与细插值分开；旧原生版本使用既有粗网格接续。
    pub fn coarse_model_input(&self, outdir: &str, dvscf_dir: &str) -> Result<String> {
        let input = self.native_input(NativeStage::ReuseWannier, outdir, dvscf_dir,
            self.cfg.interpolation.phonon_smearings_mev[0])?;
        let supports = supports_interpolate(&self.cfg.programs.epw.path)?;
        let mut values = vec![("band_plot", ".false.".into())];
        if supports { values.push(("interpolate", ".false.".into())); }
        else {
            for (names,grid) in [(["nkf1","nkf2","nkf3"],self.cfg.qe.nscf.k_grid),(["nqf1","nqf2","nqf3"],self.cfg.phonon.q_grid)] {
                for (name,n) in names.into_iter().zip(grid) {values.push((name,n.to_string()));}
            }
        }
        Ok(input_controls(&input, &values,
            &["nkf1", "nkf2", "nkf3", "nqf1", "nqf2", "nqf3", "filkf", "filqf", "interpolate"]))
    }
    pub fn from_config(cfg: &'a config::Config) -> Result<Self> {
        Ok(Self {
            cfg,
            fermi_ev: None,
            species: None,
            bands: None,
        })
    }

    /// 必须来自已绑定的 F2 电子态，不能使用材料猜测值或不同来源的零点。
    pub fn with_fermi(mut self, fermi_ev: f64) -> Result<Self> {
        ensure!(fermi_ev.is_finite(), "data_invalid: F2 Fermi It's not finite");
        self.fermi_ev = Some(fermi_ev);
        Ok(self)
    }

    /// 由已核验的 F2 清单提供完整 NSCF 本征值，单位为 eV。
    pub fn with_bands(mut self, bands: &[Vec<f64>]) -> Result<Self> {
        ensure!(qf_wannier::validate_bands(bands)? == self.cfg.qe.nscf.nbnd as usize,
            "data_invalid: Select Window Marker and Configure NSCF The number doesn't match");
        self.bands = Some(bands.to_vec());
        Ok(self)
    }

    /// 元素顺序来自共享结构解析器，不能按赝势映射的字母顺序填写 amass。
    pub fn with_species(mut self, species: &[String]) -> Result<Self> {
        let unique: std::collections::BTreeSet<_> = species.iter().collect();
        ensure!(
            unique.len() == species.len()
                && !species.is_empty()
                && species.iter().all(|el| self.cfg.pseudos.contains_key(el))
                && self.cfg.atomic_masses.keys().all(|el| unique.contains(el)),
            "data_invalid: EPW Atom mass lacks complete and orderly structural elements binding"
        );
        self.species = Some(species.to_vec());
        Ok(self)
    }

    pub fn window_selection(&self) -> Result<qf_wannier::Selection> {
        let w = &self.cfg.wannier;
        ensure!(w.frozen_max_ev.is_none() || w.frozen_window_ev.is_none(), "configuration: Freezing to double-specify above the window");
        let bounds = qf_wannier::Bounds {
            dis_win_min: w.outer_window_ev.map(|v| v[0]),
            dis_win_max: w.outer_window_ev.map(|v| v[1]),
            dis_froz_min: w.frozen_window_ev.map(|v| v[0]),
            dis_froz_max: w.frozen_window_ev.map(|v| v[1]).or(w.frozen_max_ev),
        };
        let reference = match w.energy_reference {
            config::EnergyReference::QeZero => qf_wannier::Reference::Absolute,
            config::EnergyReference::F2Fermi => qf_wannier::Reference::Fermi,
        };
        let select = match w.selection_mode {
            qf_wannier::SelectionMode::EnergyOnly => qf_wannier::select_energy_only,
            qf_wannier::SelectionMode::FixedPlusProjectability => qf_wannier::select_default,
        };
        let mut selection = select(
            self.bands.as_deref().context("data_invalid: Window selection lacked the full bounds F2 Present value")?,
            self.fermi_ev.context("data_invalid: The window is not bound F2 Fermi Yes")?,
            w.num_wann as usize,
            &w.exclude_bands.iter().map(|&v| v as usize).collect::<Vec<_>>(),
            &bounds, reference,
        )?;
        if w.selection_mode==qf_wannier::SelectionMode::FixedPlusProjectability {
            for key in ["dis_proj_min","dis_proj_max"] {selection.parameters.insert(key.into(),self.cfg.native_value(&[crate::foundation::native_config::WANNIER,"wannier90",key])?);}
        }
        if w.selection_mode == qf_wannier::SelectionMode::EnergyOnly {
            let fermi = selection.fermi_ev;
            let fsthick: f64=self.cfg.native_value(&[crate::foundation::native_config::WANNIER,"epw","INPUTEPW","fsthick"])?;
            let lower = fermi - fsthick;
            let upper = fermi + fsthick;
            ensure!(selection.parameters["dis_froz_min"] <= lower
                && upper <= selection.parameters["dis_froz_max"],
                "data_invalid: Pure energy freeze window not contained EPC Target window [{lower},{upper}] eV");
        }
        Ok(selection)
    }

    pub fn require_window_support(&self) -> Result<()> {
        if self.cfg.wannier.selection_mode == qf_wannier::SelectionMode::FixedPlusProjectability {
            qf_wannier::require_projectability_keywords(&self.cfg.programs.epw.path)?;
        }
        Ok(())
    }

    /// 核对内嵌 W90 实际窗口，不能用生成过 namelist／wdata 代替原生采用证据。
    pub fn check_native_windows(&self, log: &str) -> Result<()> {
        if let Some(expected) = self.cfg.wannier.guiding_centres {
            let pattern = regex::Regex::new(r"Use guiding centre to control phases\s*:\s*([TF])\b")?;
            let actual = pattern.captures_iter(log).last()
                .context("data_invalid: Native Wannier Log Missing guiding_centres Use of evidence")?;
            ensure!((&actual[1] == "T") == expected,
                "data_invalid: Native guiding_centres Inconsistent with current configuration");
        }
        if self.cfg.wannier.selection_mode != qf_wannier::SelectionMode::EnergyOnly {
            return Ok(());
        }
        let outer = super::comparison::parse_outer_window(log)?;
        let inner = super::comparison::parse_frozen_window(log)?
            .context("data_invalid: Pure energy Wannier Log Missing Inner The window")?;
        let selection = self.window_selection()?;
        for (name, actual) in [
            ("dis_win_min", outer[0]), ("dis_win_max", outer[1]),
            ("dis_froz_min", inner[0]), ("dis_froz_max", inner[1]),
        ] {
            let expected = selection.parameters[name];
            // 部署 W90 的 disentangle 使用 f10.5；仅允许半个显示间隔与浮点余量。
            let tolerance = 0.000005 + 8.0 * f64::EPSILON * expected.abs().max(1.0);
            ensure!((actual - expected).abs() <= tolerance,
                "data_invalid: Native {name}={actual} eV And window-selection records {expected} eV Inconsistencies");
        }
        Ok(())
    }

    fn windows(&self) -> Result<Vec<(String, f64)>> {
        Ok(self.window_selection()?.parameters.into_iter()
            .filter(|(name, _)| !name.starts_with("dis_proj_")).collect())
    }

    /// 仅渲染 Wannier 参数片段；EPW 主路径调用其内置 Wannier90 库。
    pub fn wannier90_input(&self) -> Result<String> {
        let w = &self.cfg.wannier;
        let mut s = format!(
            "num_wann = {}\nnum_iter = {}\nconv_tol = {:.16e}\nconv_window = {}\n",
            w.num_wann,
            w.localization.max_iterations,
            w.localization.tolerance_angstrom2,
            w.localization.window_iterations
        );
        if let Some(enabled) = w.guiding_centres {
            s.push_str(&format!("guiding_centres = {enabled}\n"));
        }
        s.push_str("begin projections\n");
        for p in &w.projections {
            ensure!(
                !p.contains(['\n', '\r', '\0']),
                "configuration: Projectivity Control Character"
            );
            s.push_str(p);
            s.push('\n');
        }
        s.push_str("end projections\n");
        if !w.exclude_bands.is_empty() {
            s.push_str(&format!(
                "exclude_bands = {}\n",
                w.exclude_bands
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        for (name, value) in self.windows()? {
            s.push_str(&format!("{name} = {value:.16e}\n"));
        }
        if w.selection_mode == qf_wannier::SelectionMode::FixedPlusProjectability {
            s.push_str(&format!("dis_proj_min = {}\ndis_proj_max = {}\ndis_froz_proj = {}",self.cfg.native_value::<f64>(&[crate::foundation::native_config::WANNIER,"wannier90","dis_proj_min"])?,self.cfg.native_value::<f64>(&[crate::foundation::native_config::WANNIER,"wannier90","dis_proj_max"])?,self.cfg.native_value::<bool>(&[crate::foundation::native_config::WANNIER,"wannier90","dis_froz_proj"])?));
            s.push('\n');
        }
        if let Some(d) = &w.disentanglement {
            s.push_str(&format!(
                "dis_num_iter = {}\ndis_conv_tol = {:.16e}\ndis_conv_window = {}\n",
                d.max_iterations, d.tolerance_angstrom2, d.window_iterations
            ));
        }
        Ok(s)
    }

    pub fn pw2wannier90_input(&self, outdir: &str) -> Result<String> {
        let prefix = quoted(&self.cfg.qe.prefix)?;
        Ok(format!("&inputpp\n prefix = {prefix}\n outdir = {}\n seedname = {prefix}\n write_amn = .true.\n write_mmn = .true.\n/\n", quoted(outdir)?))
    }

    pub fn epw_coarse_input(&self, outdir: &str) -> Result<String> {
        self.native_input(
            NativeStage::Coarse,
            outdir,
            "./save",
            self.cfg.interpolation.phonon_smearings_mev[0],
        )
    }

    pub fn epw_fine_input(&self, outdir: &str, smearing_mev: f64) -> Result<String> {
        self.native_input(NativeStage::FineMatrices, outdir, "./save", smearing_mev)
    }

    /// coarse 使用 QE NSCF/PH 网格；fine 严格使用配置网格，不再乘二推测。
    /// FineMatrices 写完整 freq/egnv/ikmap/ephmat，并只计算谱、不解温度能隙。
    pub fn native_input(
        &self,
        stage: NativeStage,
        outdir: &str,
        dvscf_dir: &str,
        smearing_mev: f64,
    ) -> Result<String> {
        config::positive(smearing_mev, "interpolation.phonon_smearings_mev")?;
        ensure!(dvscf_dir.len() < 100, "configuration: EPW 5.9 dvscf_dir The length must be less than 100 bytes;relative to actual work directory location data, avoid Fortran Silent Cut");
        let i = &self.cfg.interpolation;
        let w = &self.cfg.wannier;
        let wannier_only = matches!(stage, NativeStage::WannierOnly);
        let elph = if wannier_only { ".false." } else { ".true." };
        let mut s = format!("DFTFlow EPW 5.9 workflow input\n&inputepw\n prefix = {}\n outdir = {}\n dvscf_dir = {}\n ep_coupling = .true.\n elph = {elph}\n etf_mem = 0\n nbndsub = {}\n iverbosity = 2\n", quoted(&self.cfg.qe.prefix)?, quoted(outdir)?, quoted(dvscf_dir)?, w.num_wann);
        for (name, grid) in [
            ("nk", self.cfg.qe.nscf.k_grid),
            ("nq", self.cfg.phonon.q_grid),
        ] {
            for (axis, n) in grid.iter().enumerate() {
                s.push_str(&format!(" {name}{} = {n}\n", axis + 1));
            }
        }
        s.push_str(&format!(" fsthick = {:.16e}\n degaussw = {:.16e}\n degaussq = {:.16e}\n nqstep = {}\n nqsmear = 1\n eps_acoustic = {:.16e}\n elecselfen = .false.\n phonselfen = .false.\n a2f = .false.\n", i.fsthick_ev, i.degaussw_ev, smearing_mev, i.spectral_points, i.eps_acoustic_cm1));
        let ngaussw = match i.electron_smearing {
            config::Smearing::Gaussian => 0,
            config::Smearing::Mp => 1,
            config::Smearing::Mv => -1,
            config::Smearing::Fd => -99,
        };
        s.push_str(&format!(" ngaussw = {ngaussw}\n"));
        use crate::foundation::native_config::{WANNIER,COARSE,FINE};
        let stage_name=match stage {NativeStage::WannierOnly|NativeStage::Coarse=>WANNIER,NativeStage::ReuseWannier|NativeStage::Comparison=>COARSE,NativeStage::FineMatrices=>FINE};
        let efermi_read:bool=if matches!(stage,NativeStage::Comparison) {
            self.cfg.native_value(&[COARSE,"comparison","epw","INPUTEPW","efermi_read"])?
        } else {self.cfg.native_value(&[stage_name,"epw","INPUTEPW","efermi_read"])?};
        let explicit_fermi = if matches!(stage,NativeStage::Comparison) {
            self.cfg.native_value::<f64>(&[COARSE,"comparison","epw","INPUTEPW","fermi_energy"]).ok()
        }else{self.cfg.native_value::<f64>(&[stage_name,"epw","INPUTEPW","fermi_energy"]).ok()};
        let efermi_read = efermi_read && (explicit_fermi.is_some() || self.fermi_ev.is_some());
        match efermi_read {
            true => s.push_str(&format!(
                " efermi_read = .true.\n fermi_energy = {:.16e}\n",
                explicit_fermi.or(self.fermi_ev).context("configuration: efermi_read requires fermi_energy")?
            )),
            false => s.push_str(" efermi_read = .false.\n"),
        }
        match stage {
            NativeStage::WannierOnly | NativeStage::Coarse => {
                s.push_str(" epwread = .false.\n epwwrite = .true.\n wannierize = .true.\n ephwrite = .false.\n eliashberg = .false.\n");
                s.push_str(" band_plot = .false.\n");
                s.push_str(&format!(" num_iter = {}\n", w.localization.max_iterations));
                for (j, p) in w.projections.iter().enumerate() {
                    s.push_str(&format!(" proj({}) = {}\n", j + 1, quoted(p)?));
                }
                if !w.exclude_bands.is_empty() {
                    s.push_str(&format!(
                        " bands_skipped = {}\n",
                        quoted(&format!(
                            "exclude_bands = {}",
                            w.exclude_bands
                                .iter()
                                .map(u32::to_string)
                                .collect::<Vec<_>>()
                                .join(",")
                        ))?
                    ));
                }
                let mut data = Vec::new();
                if let Some(enabled) = w.guiding_centres {
                    data.push(format!("guiding_centres = {enabled}"));
                }
                for (name, value) in self.windows()? {
                    if w.selection_mode == qf_wannier::SelectionMode::EnergyOnly && name == "dis_win_min" {
                        // 部署的 EPW 5.9 会清空 namelist 下界；由受控 wdata 传给内嵌 W90。
                        data.push(format!("{name} = {value:.16e}"));
                    } else {
                        s.push_str(&format!(" {name} = {value:.16e}\n"));
                    }
                }
                if w.selection_mode == qf_wannier::SelectionMode::FixedPlusProjectability {
                    data.extend([
                        format!("dis_froz_proj = {}",self.cfg.native_value::<bool>(&[crate::foundation::native_config::WANNIER,"wannier90","dis_froz_proj"])?),
                        format!("dis_proj_min = {}", self.cfg.native_value::<f64>(&[crate::foundation::native_config::WANNIER,"wannier90","dis_proj_min"])?),
                        format!("dis_proj_max = {}", self.cfg.native_value::<f64>(&[crate::foundation::native_config::WANNIER,"wannier90","dis_proj_max"])?),
                    ]);
                }
                data.extend([
                    format!("conv_tol = {:.16e}", w.localization.tolerance_angstrom2),
                    format!("conv_window = {}", w.localization.window_iterations),
                ]);
                if let Some(d) = &w.disentanglement {
                    data.extend([
                        format!("dis_num_iter = {}", d.max_iterations),
                        format!("dis_conv_tol = {:.16e}", d.tolerance_angstrom2),
                        format!("dis_conv_window = {}", d.window_iterations),
                    ]);
                }
                if wannier_only && self.cfg.kpath.is_some() {
                    data.extend(super::electronic_sampling::wdata(
                        self.cfg.kpath.as_ref().context("required: Missing KPATH.in")?,
                        self.cfg.native_value(&[
                            crate::foundation::native_config::WANNIER,
                            "wannier90",
                            "bands_plot",
                        ])?,
                        self.cfg.native_value(&[
                            crate::foundation::native_config::WANNIER,
                            "wannier90",
                            "bands_num_points",
                        ])?,
                        &crate::qe_data::xml::Geometry::read(&super::electronic_sampling::xml(
                            self.cfg,
                        ))?
                        .reciprocal,
                    )?);
                }
                ensure!(data.len() <= 200 && data.iter().all(|line| line.len() <= 256),
                    "configuration: Embedded Wannier90 It's wdata More than 200 Articles or separate articles 256 bytes; retaining already QE Data, shorten path configuration");
                for (j, line) in data.iter().enumerate() {
                    s.push_str(&format!(" wdata({}) = {}\n", j + 1, quoted(line)?));
                }
            }
            NativeStage::ReuseWannier => {
                s.push_str(" epwread = .false.\n epwwrite = .true.\n wannierize = .false.\n ephwrite = .false.\n eliashberg = .false.\n band_plot = .false.\n");
            }
            NativeStage::Comparison => {
                s.push_str(" epwread = .true.\n epwwrite = .false.\n epbread = .false.\n wannierize = .false.\n ephwrite = .false.\n eliashberg = .false.\n band_plot = .true.\n selecqread = .true.\n filkf = 'kpoints.dat'\n filqf = 'qpoints.dat'\n");
            }
            NativeStage::FineMatrices => {
                s.push_str(" epwread = .true.\n epwwrite = .false.\n wannierize = .false.\n ephwrite = .true.\n eliashberg = .true.\n liso = .false.\n laniso = .false.\n mp_mesh_k = .true.\n");
                // 原生数组由本阶段配置覆盖，不读取第八步温度。
                let temps:Vec<f64>=self.cfg.native_value(&[crate::foundation::native_config::FINE,"epw","INPUTEPW","temps"])?;
                s.push_str(&format!(" nstemp = 1\n temps = {:.16e}\n", temps.first().context("configuration: stages.7.epw-fine.epw.INPUTEPW.temps: Lack of temperature")?));
            }
        }
        // EPW 5.9 写完粗矩阵后仍进入 use_wannier，必须提供可加载的网格。
        // 粗阶段沿用已有 NSCF/PH 网格，不生成独立抽样点文件。
        let grids = match stage {
            NativeStage::ReuseWannier if self.cfg.native_value::<u32>(&[COARSE,"epw","INPUTEPW","nkf1"]).is_ok()
                && self.cfg.native_value::<u32>(&[COARSE,"epw","INPUTEPW","nqf1"]).is_ok() => Some([
                ("nkf", self.cfg.qe.nscf.k_grid),
                ("nqf", self.cfg.phonon.q_grid),
            ]),
            NativeStage::FineMatrices => Some([("nkf", i.k_grid), ("nqf", i.q_grid)]),
            _ => None,
        };
        if let Some(grids) = grids {
            for (name, grid) in grids {
                for (axis, n) in grid.iter().enumerate() {
                    s.push_str(&format!(" {name}{} = {n}\n", axis + 1));
                }
            }
        }
        s.push_str("/\n");
        let fine_task=if matches!(stage,NativeStage::FineMatrices){self.cfg.fine_task(smearing_mev)?}else{vec![FINE.to_owned(),"epw".to_owned()]};
        let fine_parts=fine_task.iter().map(String::as_str).collect::<Vec<_>>();
        let task:&[&str]=match stage {
            NativeStage::WannierOnly=>&[WANNIER,"epw"],
            NativeStage::ReuseWannier=>&[COARSE,"epw"],
            NativeStage::Coarse=>&[WANNIER,"epw"],
            NativeStage::Comparison=>&[COARSE,"comparison","epw"],
            NativeStage::FineMatrices=>&fine_parts,
        };
        let mut native_cfg=self.cfg.clone();
        let mut flag=task.to_vec();flag.extend(["INPUTEPW","efermi_read"]);
        native_cfg.set_native(&flag,serde_json::json!(efermi_read))?;
        native_cfg.apply_native(task,&s)
    }

    /// 常规比较路径及 DOS 网格；显式选全 q，避免 Fermi 筛选遗漏频率。
    pub(super) fn write_points(dir: &std::path::Path, k: &[[f64; 3]], q: &[[f64; 3]]) -> Result<()> {
        for (name, points) in [
            ("kpoints.dat", k),
            ("qpoints.dat", q),
        ] {
            ensure!(
                !points.is_empty() && points.iter().flatten().all(|v| v.is_finite()),
                "configuration: General points of comparison are missing or not finite"
            );
            let mut text = format!("{} crystal\n", points.len());
            for [x, y, z] in points {
                text.push_str(&format!(
                    "{x:.17e} {y:.17e} {z:.17e} {:.17e}\n",
                    1.0 / points.len() as f64
                ));
            }
            std::fs::write(dir.join(name), text)?;
        }
        let count = q.len();
        std::fs::write(
            dir.join("selecq.fmt"),
            format!(
                "{count}\n{count}\n{}\n",
                (1..=count)
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        )?;
        Ok(())
    }
}

/// 识别真实模块变量符号，不把自然语言 interpolated 当作 namelist 能力。
pub(crate) fn supports_interpolate(path: &std::path::Path) -> Result<bool> {
    use std::{collections::HashMap, sync::{Mutex,OnceLock}, time::SystemTime};
    type Key=(std::path::PathBuf,u64,SystemTime);
    static CACHE:OnceLock<Mutex<HashMap<Key,bool>>>=OnceLock::new();
    let metadata=std::fs::metadata(path)?;
    let key=(path.to_owned(),metadata.len(),metadata.modified()?);
    let mut cache=CACHE.get_or_init(Default::default).lock().map_err(|_|anyhow::anyhow!("execution_failed: EPW capability cache unavailable"))?;
    if let Some(value)=cache.get(&key) {return Ok(*value);}
    let bytes=std::fs::read(path)?;
    let symbols:&[&[u8]]=&[b"input_mp_interpolate_",b"__input_MOD_interpolate",b"input_interpolate_",b"DFTFLOW_EPW_INTERPOLATE=1"];
    let supported=symbols.iter().any(|symbol|bytes.windows(symbol.len()).any(|w|w==*symbol));
    cache.insert(key,supported);
    Ok(supported)
}

/// 仅替换当前调用拥有的原生控制项，避免重复 namelist 字段。
pub(crate) fn input_controls(input: &str, values: &[(&str, String)], remove: &[&str]) -> String {
    let mut result = String::new();
    for line in input.lines() {
        let key = line.split_once('=').map(|(key, _)| key.trim());
        if key.is_some_and(|key| remove.contains(&key) || values.iter().any(|(name, _)| *name == key)) {
            continue;
        }
        if line.trim() == "/" {
            for (name, value) in values { result.push_str(&format!(" {name} = {value}\n")); }
        }
        result.push_str(line);
        result.push('\n');
    }
    result
}

#[cfg(test)]
mod direct_fine_tests {
    use super::*;
    #[test]
    fn interpolate_capability_requires_a_variable_marker() {
        let path=std::env::temp_dir().join(format!("epw-capability-{}",crate::foundation::store::token()));
        std::fs::write(&path,b"The phonons are interpolated; interpolate on the fine mesh").unwrap();
        assert!(!supports_interpolate(&path).unwrap());
        std::fs::write(&path,b"ELF symbol input_mp_interpolate_").unwrap();
        assert!(supports_interpolate(&path).unwrap());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn existing_model_fine_input_needs_no_window_binding_and_honors_explicit_fermi() {
        let mut cfg:config::Config=toml::from_str(include_str!("../../tests/fixtures/input.toml")).unwrap();
        cfg.set_native(&[crate::foundation::native_config::FINE,"epw","INPUTEPW","efermi_read"],serde_json::json!(true)).unwrap();
        let epw=EpwConfig::from_config(&cfg).unwrap().with_species(&cfg.pseudos.keys().cloned().collect::<Vec<_>>()).unwrap();
        let input=epw.epw_fine_input("./out",cfg.interpolation.phonon_smearings_mev[0]).unwrap();
        assert!(input.contains("efermi_read = .false."));
        assert!(!input.contains("dis_win_max"));
        cfg.set_native(&[crate::foundation::native_config::FINE,"epw","INPUTEPW","fermi_energy"],serde_json::json!(6.25)).unwrap();
        let epw=EpwConfig::from_config(&cfg).unwrap().with_species(&cfg.pseudos.keys().cloned().collect::<Vec<_>>()).unwrap();
        let input=epw.epw_fine_input("./out",cfg.interpolation.phonon_smearings_mev[0]).unwrap();
        assert!(input.contains("efermi_read = .true."));
        let value=regex::Regex::new(r"(?m)^\s*fermi_energy\s*=\s*([0-9.eE+-]+)").unwrap().captures(&input).unwrap()[1].parse::<f64>().unwrap();
        assert_eq!(value,6.25);
    }
}

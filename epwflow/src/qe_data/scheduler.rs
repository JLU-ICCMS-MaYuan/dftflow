use super::super::foundation::{config, snapshot, stage::Backend, store};
use super::{
    collect_ph, compare,
    manifest::{Fingerprints, QeManifest, ScfRecord, Validation},
    nscf, phonon, qe_acceptance,
    qe_config::QeSettings,
    reuse, scf,
};
use anyhow::{bail, ensure, Context, Result};
use std::collections::BTreeMap;
use std::path::Path;

/// 并行 PH 的归集边界；逐项验证已有原生响应，不调用 ph.x。
pub fn collect_parallel(cfg: &config::Config, qe: &QeSettings) -> Result<()> {
    let points = phonon::initialized_points(qe, &cfg.work_dir)?;
    let responses = points.iter().map(|q| phonon::completed_response(qe, &cfg.work_dir, q)).collect::<Result<Vec<_>>>()?;
    collect_ph::collect(&cfg.work_dir, &points, &responses, &cfg.qe.prefix, &phonon::geometry(qe, &cfg.work_dir)?)?;
    super::epc::collect(cfg,&points,&responses)?;
    Ok(())
}

/// 执行完整 QE 数据链到 qe-data 交付（FR-001/003~010）：
/// 一次 SCF → 完整 NSCF → PH 初始化 → 分 q → 归集 → 校验 → 发布清单。
pub fn run(
    binding: &snapshot::RunBinding,
    cfg: &config::Config,
    qe: &QeSettings,
    backend: Backend,
    launcher: &[String],
    work: &Path,
) -> Result<QeManifest> {
    run_registered(binding, cfg, qe, backend, launcher, work)
}

/// 由统一入口在现有 Slurm 分配内执行科学阶段。
pub fn run_registered(
    binding: &snapshot::RunBinding,
    _cfg: &config::Config,
    qe: &QeSettings,
    backend: Backend,
    launcher: &[String],
    work: &Path,
) -> Result<QeManifest> {
    // 1. 一次 SCF 与完整快照。
    let scf_res = scf::run_scf(qe, work, launcher, backend)?;
    // 2. 完整均匀 NSCF。
    let states = nscf::run_nscf(qe, work, launcher, backend)?;
    // nosplit 直接产生全网格；其余模式初始化成功后才展开独立 q 任务。
    let (qpoints, responses) = match qe.config.phonon.mode {
        super::super::foundation::config::PhMode::Nosplit => {
            phonon::run_nosplit(qe, work, launcher, backend)?
        }
        _ => {
            let qpoints = phonon::run_init(qe, work, launcher, backend)?;
            let mut responses = Vec::new();
            for (i, q) in qpoints.iter().enumerate() {
                responses.push(phonon::run_q(qe, work, launcher, backend, q, i + 1)?);
            }
            (qpoints, responses)
        }
    };
    publish(binding, qe, work, scf_res, states, qpoints, responses)
}

/// 公开第一阶段直接复用 qeflow；严格均匀 NSCF 与清单仍由 EPW 拥有。
pub fn run_qeflow_registered(
    binding: &snapshot::RunBinding,
    cfg: &config::Config,
    qe: &QeSettings,
    backend: Backend,
    launcher: &[String],
    work: &Path,
) -> Result<QeManifest> {
    ensure!(
        !crate::foundation::layout::path(&work, "qe-data/manifest.json").exists(),
        "input_conflict: QE Data has been released, please return to finish record"
    );
    binding.verify()?;
    for role in ["q2r", "matdyn"] {
        let id = binding.programs.get(role).with_context(|| {
            format!("environment: Missing fixed {role}.x ;Please complete QE Create directory for new running")
        })?;
        id.verify()?;
    }
    let path = cfg
        .kpath
        .as_ref()
        .context("required: Missing kpath or KPATH.in")?;
    ensure!(
        binding
            .kpath
            .as_ref()
            .is_some_and(|id| store::hash_file(path).ok().as_ref() == Some(&id.sha256)),
        "input_conflict: The path has not been bound or changed"
    );
    let (scf_res, qpoints, responses) = super::qeflow::run(cfg, qe, backend, launcher, work)?;
    // 失败的 NSCF 保存树不能与新尝试合并；保留原现场后重新从 SCF 快照启动。
    let nscf_dir = crate::foundation::layout::path(&work, "nscf");
    if nscf_dir.exists() {
        std::fs::rename(
            &nscf_dir,
            work.join(format!("nscf-failed-{}", store::token())),
        )?;
    }
    let states = nscf::run_nscf(qe, work, launcher, backend)?;
    publish(binding, qe, work, scf_res, states, qpoints, responses)
}

pub(crate) fn publish(
    binding: &snapshot::RunBinding,
    qe: &QeSettings,
    work: &Path,
    scf_res: scf::ScfResult,
    states: super::manifest::ElectronicStates,
    qpoints: Vec<super::manifest::QPoint>,
    responses: Vec<super::manifest::PhResponse>,
) -> Result<QeManifest> {
    let fingerprints = Fingerprints {
        structure_sha256: binding.structure.sha256.clone(),
        pseudo_sha256: binding
            .pseudos
            .iter()
            .map(|(k, v)| (k.clone(), v.sha256.clone()))
            .collect(),
        program_sha256: binding
            .programs
            .iter()
            .map(|(k, v)| (k.clone(), v.sha256.clone()))
            .collect(),
    };
    publish_data(
        &binding.run_id,
        fingerprints,
        qe,
        work,
        scf_res,
        states,
        qpoints,
        responses,
    )
}

pub(crate) fn publish_data(
    run_id: &str,
    fingerprints: Fingerprints,
    qe: &QeSettings,
    work: &Path,
    scf_res: scf::ScfResult,
    states: super::manifest::ElectronicStates,
    qpoints: Vec<super::manifest::QPoint>,
    responses: Vec<super::manifest::PhResponse>,
) -> Result<QeManifest> {
    // 5. 响应数据完整归集。
    let collected = collect_ph::collect(
        work,
        &qpoints,
        &responses,
        &qe.config.qe.prefix,
        &phonon::geometry(qe, work)?,
    )?;
    collect_ph::write_q_index_map(work, &qpoints)?;
    if crate::foundation::layout::enabled(work) {
        let mut validation=Validation{status:"valid".into(),checks:Vec::new(),units:BTreeMap::new(),thresholds:BTreeMap::new(),evidence:Vec::new()};
        validation.check("scf_energy_finite",scf_res.energy_ry.is_finite(),"Native SCF energy is finite");
        validation.check("nscf_complete",!states.kpoints.is_empty() && states.nbnd>0,"Imported electronic metadata is complete");
        validation.check("phonon_complete",!qpoints.is_empty() && qpoints.len()==collected.responses.len(),"Native PH delivery parsed successfully");
        ensure!(validation.all_passed(),"data_invalid: imported native PH validation failed");
        let result=QeManifest{schema_version:2,artifact_root:Some(work.to_path_buf()),artifacts:Vec::new(),run_id:run_id.into(),
            fingerprints:Fingerprints{structure_sha256:String::new(),pseudo_sha256:BTreeMap::new(),program_sha256:BTreeMap::new()},
            scf:Some(ScfRecord{total_energy_ry:scf_res.energy_ry,attempt_count:scf_res.attempt_count,success_count:scf_res.success_count,snapshot_dir:scf_res.snapshot_dir}),
            states:Some(states),qpoints,phonon_files:collected.responses,validation};
        result.verify()?;
        return Ok(result);
    }

    let scf_record = ScfRecord {
        total_energy_ry: scf_res.energy_ry,
        attempt_count: scf_res.attempt_count,
        success_count: scf_res.success_count,
        snapshot_dir: scf_res.snapshot_dir.clone(),
    };

    // 7. 本地完整性校验（非验收替换）。
    let mut validation = Validation {
        status: "valid".to_string(),
        checks: Vec::new(),
        units: BTreeMap::new(),
        thresholds: BTreeMap::new(),
        evidence: Vec::new(),
    };
    validation
        .units
        .insert("scf_energy".to_string(), "Ry".to_string());
    validation
        .units
        .insert("kpoints".to_string(), "count".to_string());
    validation
        .units
        .insert("qpoints".to_string(), "count".to_string());
    validation.check(
        "scf_energy_finite",
        scf_res.energy_ry.is_finite(),
        &format!("E={}", scf_res.energy_ry),
    );
    validation.check(
        "nscf_complete",
        !states.kpoints.is_empty() && states.nbnd > 0,
        &format!("nbnd={} k={}", states.nbnd, states.kpoints.len()),
    );
    validation.check(
        "qpoints_present",
        !qpoints.is_empty() && qpoints.len() == collected.total_q,
        &format!("nq={}", qpoints.len()),
    );
    validation.check(
        "phonon_complete",
        collected.responses.iter().all(|r| r.perturbations > 0),
        "All response-potential perturbation counts determined",
    );
    validation.check(
        "artifact_integrity",
        !collected.artifacts.is_empty(),
        &format!("artifacts={}", collected.artifacts.len()),
    );

    let mut artifacts = collected.artifacts;
    artifacts.push(super::manifest::nscf_input_artifact(work)?);
    let shared = crate::foundation::layout::path(&work, "qe-phonon");
    if shared.exists() && !crate::foundation::layout::enabled(work) {
        for name in [
            "shared-source-identities.json",
            "shared-request.json",
            "scf-checkpoint.json",
            "input.qeflow.toml",
            "input-init.toml",
            "scf.in",
            "ph.in",
            "q2r.in",
            "matdyn_phband.in",
            "matdyn_phdos.in",
            "save/manifest.json",
        ] {
            let path = shared.join(name);
            artifacts.push(super::manifest::Artifact {
                role: format!("qeflow_{name}"),
                relative_path: path.strip_prefix(work)?.into(),
                byte_size: std::fs::metadata(&path)?.len(),
                sha256: store::hash_file(&path)?,
                producer_stage: "qeflow".into(),
                input_digest: String::new(),
                format_version: "1".into(),
            });
        }
    }
    for (stage, root) in [
        ("scf", scf_res.snapshot_dir.clone()),
        ("nscf", crate::foundation::layout::path(&work, "nscf/out")),
    ] {
        for f in super::save::files(&root)? {
            let path = root.join(&f.relative_path);
            artifacts.push(super::manifest::Artifact {
                role: format!("{stage}_{}", f.relative_path.display()),
                relative_path: path.strip_prefix(work)?.into(),
                byte_size: f.byte_size,
                sha256: f.sha256,
                producer_stage: stage.into(),
                input_digest: String::new(),
                format_version: "qe7.4.1-portable".into(),
            });
        }
    }
    let identity = if crate::foundation::layout::enabled(work) { crate::foundation::layout::path(work,"scf/snapshot").join(format!("{}.save/data-file-schema.xml",qe.config.qe.prefix)) } else { crate::foundation::layout::path(&work, "scf/snapshot-files.json") };
    artifacts.push(super::manifest::Artifact {
        role: "scf_snapshot_identity".into(),
        relative_path: identity.strip_prefix(work)?.into(),
        byte_size: std::fs::metadata(&identity)?.len(),
        sha256: store::hash_file(&identity)?,
        producer_stage: "scf".into(),
        input_digest: String::new(),
        format_version: "1".into(),
    });
    let manifest = QeManifest {
        schema_version: 2,
        artifact_root: Some(work.canonicalize()?),
        artifacts,
        run_id: run_id.to_owned(),
        fingerprints,
        scf: Some(scf_record),
        states: Some(states),
        qpoints,
        phonon_files: collected.responses,
        validation: validation.clone(),
    };

    // 8. 仅当全部必需本地校验通过才发布可供下一阶段消费的清单。
    if manifest.validation.all_passed() {
        manifest.verify()?;
        let out = crate::foundation::layout::path(&work, "qe-data").join("manifest.json");
        if !crate::foundation::layout::enabled(work) {
            store::write(&out, &manifest)?;
        }
    } else {
        for c in &manifest.validation.checks {
            eprintln!("qe-data validation failed: {} = {}", c.name, c.passed);
        }
        bail!(
            "data_invalid: qe-data Local verification failed, release manifest denied: {}",
            validation.status
        );
    }

    if crate::foundation::layout::enabled(work) {
        let cfg=crate::qe_data::direct::current(work)?;
        let stage=crate::foundation::stages::Step::Phonon.directory(&cfg);
        let mut directories=vec![stage.join("out"),stage.join("init/out")];
        let q=stage.join("q");
        if q.is_dir() {for entry in std::fs::read_dir(q)? {let entry=entry?;if entry.file_type()?.is_dir(){directories.push(entry.path().join("out"));}}}
        // 已归集并完整核验后移除原始工作矩阵；正式 save 保持唯一。
        let mut originals=std::collections::BTreeSet::new();
        for response in &responses { originals.insert(response.dyn_file.clone()); }
        for point in &manifest.qpoints { originals.insert(point.source_dyn0.clone()); }
        for original in originals {
            if original.starts_with(&stage) && !original.starts_with(stage.join("save")) && original.is_file() {
                crate::foundation::native_jobs::forget_work_inputs(&cfg,&original)?;
                std::fs::remove_file(original)?;
            }
        }
        for directory in directories {
            crate::foundation::native_jobs::forget_work_inputs(&cfg,&directory)?;
            crate::foundation::workspace_data::remove_work_tree(work,&directory)?;
        }
    }
    Ok(manifest)
}

/// 阶段边界：仅执行到 qe-data 交付；后续阶段未接入时明确报错（FR-001）。
pub fn unsupported_beyond_qe_data() -> Result<()> {
    bail!("not_implemented: Full process follow-up phase(F3–F5 )Not yet accessed,submit/run Over qe-data Not Available");
}

/// qe-data 阶段自检（FR-010 依赖/失败边界）：核对绑定来源未变。
pub fn verify_binding(binding: &snapshot::RunBinding) -> Result<()> {
    binding
        .verify()
        .context("input_conflict: The binding source has been modified before execution")
}

/// 内部最小参考数值对照（FR-011）的便捷入口：把当前清单与参考清单比较。
pub fn diff_with_reference(
    current: &QeManifest,
    reference: &QeManifest,
) -> compare::ComparisonReport {
    compare::compare_manifests(current, reference)
}

/// 把导入作为可复用阶段登记（FR-009），随后返回导入报告路径信息。
pub fn register_import(source_work: &Path, work: &Path) -> Result<reuse::ImportReport> {
    reuse::import_from_run(source_work, work)
}

/// 记录真实验收证据（FR-012），落盘到 work/qe-data/acceptance.json。
pub fn record_acceptance(work: &Path, record: &qe_acceptance::AcceptanceRecord) -> Result<()> {
    ensure!(
        record.require_evidence().is_ok(),
        "data_invalid: The receipt and inspection records lacked real evidence and refused to leave the book and impersonate"
    );
    qe_acceptance::write(
        &crate::foundation::layout::path(&work, "qe-data").join("acceptance.json"),
        record,
    )
}

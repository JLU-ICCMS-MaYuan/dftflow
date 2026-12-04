//! 单 SCF 后的独立 PH 保存树与目标 QE 原生输出映射。
use super::super::foundation::{config::PhMode, stage::Backend};
use super::{
    manifest::{PhResponse, QPoint},
    native_ph,
    qe_config::QeSettings,
    qmap, save, xml,
};
use anyhow::{ensure, Result};
use std::path::{Path, PathBuf};

pub fn geometry(qe: &QeSettings, work: &Path) -> Result<xml::Geometry> {
    save::verify_snapshot(work)?;
    xml::Geometry::read(
        &crate::foundation::layout::path(&work, "scf/snapshot")
            .join(format!("{}.save/data-file-schema.xml", qe.config.qe.prefix)),
    )
}

fn execute(
    qe: &QeSettings,
    work: &Path,
    dir: &Path,
    input: &str,
    name: &str,
    launcher: &[String],
    backend: Backend,
) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let a2f = if crate::foundation::layout::enabled(work) { Some(super::epc::prepare_electrons(qe,work)?) } else {None};
    let file = dir.join(format!("{name}.in"));
    if !crate::foundation::native_jobs::continuing(dir, name)? {
        if !crate::foundation::reuse_prepare::consuming(dir) && crate::foundation::native_jobs::retry_enabled() && dir.join("out").exists() {
            std::fs::remove_dir_all(dir.join("out"))?;
        }
        if crate::foundation::layout::enabled(work) {
            crate::foundation::reuse_files::electronic(qe.config,&crate::foundation::layout::path(work,"scf/snapshot"),&dir.join("out"),true)?;
        } else {save::stage_scf(work, &dir.join("out"), &qe.config.qe.prefix)?;}
        std::fs::write(&file, input)?;
    }
    if let Some(a2f)=a2f {std::fs::copy(a2f,dir.join(format!("out/{}.a2Fsave",qe.config.qe.prefix)))?;}
    super::execution::run(
        &qe.config.programs.ph,
        &file,
        dir,
        launcher,
        backend,
        name,
        false,
    )?;
    save::verify_snapshot(work)
}

fn dyn0(qe: &QeSettings, dir: &Path, geometry: &xml::Geometry) -> Result<Vec<QPoint>> {
    qmap::parse_dyn0(
        &dir.join(format!("{}.dyn0", qe.config.qe.prefix)),
        geometry,
        qe.config.phonon.q_grid,
        matches!(qe.config.phonon.mode, PhMode::Coords),
    )
}

/// 并行任务从同一份 QE 初始化结果重建坐标，不猜测对称性和内部编号。
pub fn initialized_points(qe: &QeSettings, work: &Path) -> Result<Vec<QPoint>> {
    let dir = crate::foundation::layout::path(work, "ph_init");
    qf_phonon::directories::check_q_directories(&crate::foundation::layout::path(work, "ph"))?;
    let geometry = geometry(qe, work)?;
    let prefix = &qe.config.qe.prefix;
    let (points, metadata) = if dir.join(format!("{prefix}.dyn0")).is_file() {
        (dyn0(qe, &dir, &geometry)?, control(qe, &dir))
    } else {
        let saved = crate::foundation::stages::Step::Phonon.directory(qe.config).join("save");
        let points = qmap::parse_dyn0(
            &saved.join(format!("{prefix}.dyn0.xml")),
            &geometry,
            qe.config.phonon.q_grid,
            matches!(qe.config.phonon.mode, PhMode::Coords),
        )?;
        (points, saved.join(format!("{prefix}.phsave/control_ph.xml")))
    };
    native_ph::control(&metadata, &points)?;
    Ok(points)
}

pub(crate) fn completed_response(qe: &QeSettings, work: &Path, q: &QPoint) -> Result<PhResponse> {
    let dir = crate::foundation::layout::path(work, "ph").join(&q.directory);
    qf_io::qe_completion::checked_log(&dir.join("ph.out"), false)?;
    response(qe, &dir, q, &control(qe, &crate::foundation::layout::path(work, "ph_init")), &geometry(qe, work)?)
}

fn control(qe: &QeSettings, dir: &Path) -> PathBuf {
    dir.join("out/_ph0")
        .join(format!("{}.phsave/control_ph.xml", qe.config.qe.prefix))
}

pub(crate) fn response(
    qe: &QeSettings,
    dir: &Path,
    q: &QPoint,
    control: &Path,
    geometry: &xml::Geometry,
) -> Result<PhResponse> {
    let prefix = &qe.config.qe.prefix;
    let root = dir.join("out/_ph0");
    let gamma = q.crystal.iter().all(|x| x.abs() < 1e-9);
    // QE 对 ldisp=false 且非 qplot 的单 q 强制 lqdir=false。
    let dv_dir = if gamma || matches!(qe.config.phonon.mode, PhMode::Coords) {
        root.clone()
    } else {
        root.join(format!("{prefix}.q_{}", q.local_index))
    };
    let candidates = [
        dv_dir.join(format!("{prefix}.dvscf")),
        dv_dir.join(format!("{prefix}.dvscf1")),
    ];
    let files = candidates
        .iter()
        .filter(|p| p.is_file())
        .collect::<Vec<_>>();
    ensure!(
        files.len() == 1,
        "data_invalid: The birth of a lack of or disagreement dvscf q={}",
        q.global_index
    );
    // coords 的 fildyn 为不带全局编号的单 q 文件，内部 q 固定为 1。
    let dyn_name = if matches!(qe.config.phonon.mode, PhMode::Coords) {
        format!("{prefix}.dyn.xml")
    } else {
        format!("{prefix}.dyn{}.xml", q.global_index)
    };
    let result = PhResponse {
        q_id: q.global_index,
        dyn_file: dir.join(dyn_name),
        patterns: root.join(format!("{prefix}.phsave/patterns.{}.xml", q.local_index)),
        dvscf: Some(files[0].to_path_buf()),
        control_metadata: control.into(),
        format: native_ph::FORMAT.into(),
        perturbations: geometry.atoms.len() * 3,
    };
    native_ph::verify(&result, q, geometry)?;
    Ok(result)
}

pub fn run_init(
    qe: &QeSettings,
    work: &Path,
    launcher: &[String],
    backend: Backend,
) -> Result<Vec<QPoint>> {
    qf_phonon::directories::check_q_directories(&crate::foundation::layout::path(work, "ph"))?;
    let dir = crate::foundation::layout::path(&work, "ph_init");
    let input = qe.phonon_init_input(dir.join("out").to_str().unwrap())?;
    execute(qe, work, &dir, &input, "ph_init", launcher, backend)?;
    let geometry = geometry(qe, work)?;
    let mut points = dyn0(qe, &dir, &geometry)?;
    native_ph::control(&control(qe, &dir), &points)?;
    if crate::foundation::layout::enabled(work) {for q in &mut points {q.directory=format!("q{:04}",q.global_index);}}
    Ok(points)
}

pub fn run_q(
    qe: &QeSettings,
    work: &Path,
    launcher: &[String],
    backend: Backend,
    q: &QPoint,
    q_index: usize,
) -> Result<PhResponse> {
    ensure!(q.directory == qmap::directory_of(q.global_index), "input_conflict: normalize split-q directory before execution");
    qf_phonon::directories::check_q_directories(&crate::foundation::layout::path(work, "ph"))?;
    ensure!(q_index == q.global_index, "data_invalid: min q Global index does not match");
    let dir = crate::foundation::layout::path(&work, "ph").join(&q.directory);
    let input = qe.phonon_q_input(
        dir.join("out").to_str().unwrap(),
        &qe.config.phonon.mode,
        Some(q),
        q_index,
    )?;
    execute(qe, work, &dir, &input, "ph", launcher, backend)?;
    response(
        qe,
        &dir,
        q,
        &control(qe, &crate::foundation::layout::path(&work, "ph_init")),
        &geometry(qe, work)?,
    )
}

/// nosplit 自己产生完整 dyn0 与 control，不增加一遍 only_init 计算。
pub fn run_nosplit(
    qe: &QeSettings,
    work: &Path,
    launcher: &[String],
    backend: Backend,
) -> Result<(Vec<QPoint>, Vec<PhResponse>)> {
    let dir = crate::foundation::layout::path(&work, "ph_nosplit");
    let input = qe.phonon_nosplit_input(dir.join("out").to_str().unwrap())?;
    execute(qe, work, &dir, &input, "ph", launcher, backend)?;
    let geometry = geometry(qe, work)?;
    let points = dyn0(qe, &dir, &geometry)?;
    let meta = control(qe, &dir);
    native_ph::control(&meta, &points)?;
    let responses = points
        .iter()
        .map(|q| response(qe, &dir, q, &meta, &geometry))
        .collect::<Result<Vec<_>>>()?;
    Ok((points, responses))
}

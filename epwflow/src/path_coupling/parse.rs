//! 按已核对的原生表头读取完整表；不以固定列号猜测版本。
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GRow {
    pub ibnd: usize,
    pub jbnd: usize,
    pub spin: usize,
    pub mode: usize,
    pub enk_ev: f64,
    pub enkq_ev: f64,
    pub omega_mev: f64,
    pub g_sym_mev: f64,
    pub raw_mev: Option<f64>,
    pub re_mev: Option<f64>,
    pub im_mev: Option<f64>,
    pub frequency_status: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GPoint {
    pub q: [f64; 3],
    pub k: [f64; 3],
    pub header: String,
    pub rows: Vec<GRow>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GData {
    pub program: String,
    pub version: String,
    pub band_window: [usize; 2],
    pub points: Vec<GPoint>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NestingPoint {
    pub q: [f64; 3],
    pub value: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NestingData {
    pub version: String,
    pub native_label: String,
    pub convention: String,
    pub points: Vec<NestingPoint>,
}
pub fn numbers(text: &str) -> Result<Vec<f64>> {
    text.split_whitespace()
        .map(|t| {
            let v: f64 = t
                .replace(['D', 'd'], "e")
                .parse()
                .with_context(|| format!("data_invalid: invalid native number {t}"))?;
            ensure!(v.is_finite(), "data_invalid: nonfinite path-coupling value");
            Ok(v)
        })
        .collect()
}
fn coordinate(line: &str) -> Result<[f64; 3]> {
    let tail = line
        .split_once("coord.:")
        .context("data_invalid: native coordinate label missing")?
        .1;
    let s = tail
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ");
    numbers(&s)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("data_invalid: native coordinate incomplete"))
}
pub fn close(a: &[f64; 3], b: &[f64; 3], tolerance: f64) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tolerance)
}
fn version(text: &str, epw: bool) -> Result<String> {
    if epw {
        return Ok(crate::interpolation::native::runtime_version(text)?.to_string());
    }
    let re = regex::Regex::new(r"(?m)Program\s+PHONON\s+v\.([^\s]+)")?;
    let versions = re
        .captures_iter(text)
        .map(|c| c[1].to_owned())
        .collect::<Vec<_>>();
    ensure!(
        versions.len() == 1,
        "data_invalid: missing or ambiguous PHONON version header"
    );
    Ok(versions[0].clone())
}
fn index(x: f64) -> Result<usize> {
    ensure!(
        x >= 1. && x.fract() == 0. && x <= usize::MAX as f64,
        "data_invalid: invalid native object index"
    );
    Ok(x as usize)
}

pub fn matrix(
    text: &str,
    epw: bool,
    requested: &[[f64; 3]],
    k: [f64; 3],
    bands: usize,
    modes: usize,
) -> Result<GData> {
    if epw {
        crate::interpolation::native::checked_log(text, 0)?;
    }
    ensure!(
        !regex::Regex::new(r"(?i)error in routine|segmentation fault|MPI_Abort")?.is_match(text),
        "execution_failed: native path matrix error"
    );
    let mut result = GData {
        program: if epw { "EPW" } else { "QE PHONON" }.into(),
        version: version(text, epw)?,
        band_window: if epw {
            crate::interpolation::native_matrices::printed_band_window(text)?.unwrap_or([1, bands])
        } else {
            [1, bands]
        },
        points: vec![],
    };
    let lines = text.lines().collect::<Vec<_>>();
    let mut q = None;
    let mut kk = None;
    let mut armed = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        i += 1;
        if line.contains("Electron-phonon vertex |g|") {
            ensure!(
                !armed,
                "data_invalid: unfinished matrix table before next vertex"
            );
            armed = true;
            q = None;
            kk = None;
            continue;
        }
        if !armed {
            ensure!(
                !(line.starts_with("ibnd") && line.contains("enk[eV]")),
                "data_invalid: unexpected extra matrix table or k point"
            );
            continue;
        }
        if (line.starts_with("iq =") || line.starts_with("q coord.:")) && line.contains("coord.:") {
            q = Some(coordinate(line)?);
            continue;
        }
        if (line.starts_with("ik =") || line.starts_with("k coord.:")) && line.contains("coord.:") {
            kk = Some(coordinate(line)?);
            continue;
        }
        if !line.starts_with("ibnd") {
            continue;
        }
        let header = line.split_whitespace().collect::<Vec<_>>();
        let old = [
            "ibnd",
            "jbnd",
            "imode",
            "enk[eV]",
            "enk+q[eV]",
            "omega(q)[meV]",
            "|g|[meV]",
        ];
        let modern = [
            "ibnd",
            "jbnd",
            "imode",
            "enk[eV]",
            "enk+q[eV]",
            "omega(q)[meV]",
            "|g_sym|[meV]",
            "|g|[meV]",
            "Re(g)[meV]",
            "Im(g)[meV]",
        ];
        let spin = [
            "ibnd",
            "jbnd",
            "ispn",
            "imode",
            "enk[eV]",
            "enk+q[eV]",
            "omega(q)[meV]",
            "|g_sym|[meV]",
            "|g|[meV]",
            "Re(g)[meV]",
            "Im(g)[meV]",
        ];
        ensure!(
            header == old || header == modern || (!epw && header == spin),
            "data_invalid: unsupported native matrix header {line}"
        );
        let with_spin = header == spin;
        let shifted = usize::from(with_spin);
        let mut point = GPoint {
            q: q.take()
                .context("data_invalid: matrix q missing or duplicate table")?,
            k: kk.take().context("data_invalid: matrix k missing")?,
            header: line.into(),
            rows: vec![],
        };
        while i < lines.len() && lines[i].trim().is_empty() {
            i += 1;
        }
        ensure!(
            i < lines.len() && lines[i].trim().starts_with("-----"),
            "data_invalid: native matrix table opening delimiter missing"
        );
        i += 1;
        let mut ended = false;
        while i < lines.len() {
            let row = lines[i].trim();
            i += 1;
            if row.starts_with("-----") {
                ended = true;
                break;
            }
            if row.is_empty() {
                continue;
            }
            let values = numbers(row)?;
            ensure!(
                values.len() == header.len(),
                "data_invalid: truncated native matrix row"
            );
            let omega = values[5 + shifted];
            let g = values[6 + shifted];
            ensure!(g >= 0., "data_invalid: negative matrix modulus");
            let modern = values.len() > 7;
            point.rows.push(GRow {
                ibnd: index(values[0])?,
                jbnd: index(values[1])?,
                spin: if with_spin { index(values[2])? } else { 1 },
                mode: index(values[2 + shifted])?,
                enk_ev: values[3 + shifted],
                enkq_ev: values[4 + shifted],
                omega_mev: omega,
                g_sym_mev: g,
                raw_mev: modern.then(|| values[7 + shifted]),
                re_mev: modern.then(|| values[8 + shifted]),
                im_mev: modern.then(|| values[9 + shifted]),
                frequency_status: if omega < 0. {
                    "imaginary; native zero is not a physical absence of coupling"
                } else if omega <= 0.01 {
                    "near-zero acoustic; native zero is not a physical absence of coupling"
                } else {
                    "valid"
                }
                .into(),
            });
        }
        ensure!(ended, "data_invalid: native matrix table truncated");
        validate_window_table(&point, result.band_window, bands, modes)?;
        let j = result.points.len();
        ensure!(
            j < requested.len()
                && close(&point.q, &requested[j], 5.1e-8)
                && close(&point.k, &k, 5.1e-8),
            "data_invalid: matrix k/q point count or order mismatch at {}",
            j + 1
        );
        result.points.push(point);
        armed = false;
    }
    ensure!(
        !armed && result.points.len() == requested.len() && !requested.is_empty(),
        "data_invalid: matrix path missing points: expected {}, found {}",
        requested.len(),
        result.points.len()
    );
    Ok(result)
}

pub(crate) fn validate_window_table(
    point: &GPoint,
    window: [usize; 2],
    bands: usize,
    modes: usize,
) -> Result<()> {
    ensure!(
        bands > 0 && modes > 0,
        "data_invalid: empty matrix dimensions"
    );
    ensure!(
        window[0] > 0 && window[1] >= window[0] && window[1] <= bands,
        "data_invalid: native band window is outside the model"
    );
    let count = window[1] - window[0] + 1;
    let expected = count
        .checked_mul(count)
        .and_then(|n| n.checked_mul(modes))
        .context("data_invalid: matrix dimensions overflow")?;
    ensure!(point.rows.len() == expected, "data_invalid: incomplete full matrix table or truncated degenerate band window: expected {expected}, found {}", point.rows.len());
    let mut keys = BTreeSet::new();
    let mut initial = BTreeMap::new();
    let mut final_e = BTreeMap::new();
    let mut frequency = BTreeMap::new();
    for row in &point.rows {
        ensure!(
            row.spin == 1
                && row.ibnd >= window[0]
                && row.jbnd >= window[0]
                && row.mode > 0
                && row.ibnd <= window[1]
                && row.jbnd <= window[1]
                && row.mode <= modes
                && keys.insert((row.ibnd, row.jbnd, row.mode)),
            "data_invalid: ambiguous spin, duplicate or out-of-range native matrix object"
        );
        ensure!(
            [row.enk_ev, row.enkq_ev, row.omega_mev, row.g_sym_mev]
                .iter()
                .all(|v| v.is_finite())
                && row.g_sym_mev >= 0.
                && [row.raw_mev, row.re_mev, row.im_mev]
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite()),
            "data_invalid: invalid native matrix values"
        );
        for (map, key, value) in [
            (&mut initial, row.ibnd, row.enk_ev),
            (&mut final_e, row.jbnd, row.enkq_ev),
            (&mut frequency, row.mode, row.omega_mev),
        ] {
            if let Some(previous) = map.insert(key, value) {
                ensure!(
                    previous == value,
                    "data_invalid: inconsistent native eigenvalue or phonon frequency"
                );
            }
        }
    }
    Ok(())
}

pub fn nesting(text: &str, requested: &[[f64; 3]]) -> Result<NestingData> {
    crate::interpolation::native::checked_log(text, 0)?;
    let mut data = NestingData { version: version(text, true)?, native_label: String::new(), convention: "Raw EPW sum wk * delta(Ek-Ef) * delta(Ek+q-Ef); no DFTFlow normalization or unit conversion; native label is retained, not a dimensional derivation; nsmear=1".into(), points: vec![] };
    let mut q = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with("iq =") && line.contains("coord.:") {
            q = Some(coordinate(line)?);
        }
        if let Some((_, tail)) = line.split_once("Nesting function (q)=") {
            let (value, label) = tail
                .trim()
                .split_once('[')
                .context("data_invalid: nesting native unit label missing")?;
            let values = numbers(value)?;
            ensure!(
                values.len() == 1 && values[0] >= 0. && label.ends_with(']'),
                "data_invalid: invalid native nesting row"
            );
            let label = format!("[{label}");
            ensure!(
                data.native_label.is_empty() || data.native_label == label,
                "data_invalid: inconsistent nesting labels"
            );
            data.native_label = label;
            let coordinate = q
                .take()
                .context("data_invalid: nesting q missing or duplicate smear")?;
            let i = data.points.len();
            ensure!(
                i < requested.len() && close(&coordinate, &requested[i], 5.1e-6),
                "data_invalid: nesting q point order or count mismatch"
            );
            data.points.push(NestingPoint {
                q: coordinate,
                value: values[0],
            });
        }
    }
    ensure!(
        !requested.is_empty() && data.points.len() == requested.len(),
        "data_invalid: nesting path missing points: expected {}, found {}",
        requested.len(),
        data.points.len()
    );
    Ok(data)
}

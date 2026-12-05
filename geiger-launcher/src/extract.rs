use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use zip::ZipArchive;

pub struct ExtractionStats {
    pub files_written: usize,
    pub bytes_written: u64,
}

fn should_extract_asset(name: &str) -> bool {
    if !name.starts_with("assets/") || name.ends_with('/') {
        return false;
    }
    let rel = &name["assets/".len()..];
    if rel.is_empty()
        || rel == "resource.car"
        || rel.starts_with("dexopt/")
        || rel.starts_with("ad-viewer/")
        || rel.starts_with("bms/")
        || rel.starts_with("com/appsflyer/")
        || rel.starts_with("LaunchScreen.storyboardc/")
    {
        return false;
    }
    rel.starts_with("image/")
        || rel.starts_with("sound/")
        || rel.starts_with("music/")
        || rel.starts_with("lib/")
        || rel.starts_with("fonts/")
        || rel.starts_with("assets/")
        || rel.ends_with(".ttf")
        || rel.ends_with(".otf")
        || rel.ends_with(".png")
        || rel.ends_with(".txt")
}

fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            _ => bail!("unsafe archive path `{rel}`"),
        }
    }
    Ok(out)
}

fn extract_assets_from_apk<R: Read + Seek>(
    apk_archive: &mut ZipArchive<R>,
    out_dir: &Path,
) -> Result<ExtractionStats> {
    let mut files_written = 0usize;
    let mut bytes_written = 0u64;
    let total = apk_archive.len();

    for idx in 0..total {
        let mut entry = apk_archive.by_index(idx)?;
        let name = entry.name().to_string();
        if !should_extract_asset(&name) {
            continue;
        }
        let rel = &name["assets/".len()..];
        let dest = safe_join(out_dir, rel)?;
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out_file = fs::File::create(&dest)
            .with_context(|| format!("failed to create {}", dest.display()))?;
        let copied = std::io::copy(&mut entry, &mut out_file)?;
        files_written += 1;
        bytes_written += copied;
    }

    Ok(ExtractionStats {
        files_written,
        bytes_written,
    })
}

const XAPK_BASE_CANDIDATES: &[&str] = &[
    "com.gm_shaber.dayr.apk",
    "com.gm_shaber.dayrpremium.apk",
    "base.apk",
];

pub fn read_car_from_source(source: &Path) -> Result<Vec<u8>> {
    let f = fs::File::open(source)
        .with_context(|| format!("failed to open source package {}", source.display()))?;
    let mut outer = ZipArchive::new(f).context("source is not a valid ZIP/APK/XAPK archive")?;

    if let Ok(mut car_entry) = outer.by_name("assets/resource.car") {
        let mut buf = Vec::with_capacity(car_entry.size() as usize);
        car_entry.read_to_end(&mut buf)?;
        return Ok(buf);
    }

    for base_name in XAPK_BASE_CANDIDATES {
        if let Ok(mut base_apk) = outer.by_name(base_name) {
            let mut apk_bytes = Vec::with_capacity(base_apk.size() as usize);
            base_apk.read_to_end(&mut apk_bytes)?;
            let mut inner = ZipArchive::new(Cursor::new(apk_bytes))?;
            let mut car_entry = inner
                .by_name("assets/resource.car")
                .with_context(|| format!("assets/resource.car missing from {base_name}"))?;
            let mut buf = Vec::with_capacity(car_entry.size() as usize);
            car_entry.read_to_end(&mut buf)?;
            return Ok(buf);
        }
    }

    bail!(
        "could not locate assets/resource.car inside {}",
        source.display()
    );
}

pub fn extract_assets_from_source(source: &Path, out_dir: &Path) -> Result<ExtractionStats> {
    let f = fs::File::open(source)
        .with_context(|| format!("failed to open source package {}", source.display()))?;
    let mut outer = ZipArchive::new(f).context("source is not a valid ZIP/APK/XAPK archive")?;

    let base_apk_name = XAPK_BASE_CANDIDATES
        .iter()
        .copied()
        .find(|cand| outer.by_name(cand).is_ok());
    let Some(base_name) = base_apk_name else {
        return extract_assets_from_apk(&mut outer, out_dir);
    };

    let mut total_files = 0usize;
    let mut total_bytes = 0u64;

    for split_name in [base_name, "preloadedAssets.apk"] {
        if let Ok(mut split_entry) = outer.by_name(split_name) {
            let mut split_bytes = Vec::with_capacity(split_entry.size() as usize);
            split_entry.read_to_end(&mut split_bytes)?;
            let mut inner = ZipArchive::new(Cursor::new(split_bytes))
                .with_context(|| format!("invalid inner APK `{split_name}`"))?;
            let stats = extract_assets_from_apk(&mut inner, out_dir)?;
            total_files += stats.files_written;
            total_bytes += stats.bytes_written;
        }
    }

    Ok(ExtractionStats {
        files_written: total_files,
        bytes_written: total_bytes,
    })
}

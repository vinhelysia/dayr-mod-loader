use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::bootstrap::{
    is_safe_mod_rel_path, write_mod_index, ModKind, ModMetadata,
};
use crate::updater::APP_VERSION;

pub const GITHUB_REPO_OWNER: &str = "vinhelysia";
pub const GITHUB_REPO_NAME: &str = "dayr-mod-loader";
pub const GITHUB_REPO_BRANCH: &str = "main";
pub const GITHUB_TREE_API: &str =
    "https://api.github.com/repos/vinhelysia/dayr-mod-loader/git/trees/main?recursive=1";
pub const GITHUB_RAW_BASE: &str =
    "https://raw.githubusercontent.com/vinhelysia/dayr-mod-loader/main/";
pub const GITHUB_CATALOG_RAW_URL: &str =
    "https://raw.githubusercontent.com/vinhelysia/dayr-mod-loader/main/mods/catalog.json";

pub const MAX_MOD_FILES: usize = 256;
pub const MAX_MOD_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_THUMB_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteModFile {
    pub rel_path: String,
    pub repo_path: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteModDependency {
    pub id: String,
    pub min_version: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RemoteModEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub game_version: Option<String>,
    pub description: String,
    pub entry_script: String,
    pub kind: ModKind,
    pub icon_rel_path: Option<String>,
    pub icon_url: Option<String>,
    pub files: Vec<RemoteModFile>,
    pub total_bytes: u64,
    pub dependencies: Vec<RemoteModDependency>,
    pub github_url: String,
}

#[derive(Debug, Clone)]
pub struct RemoteCatalogResult {
    pub mods: Vec<RemoteModEntry>,
    pub source_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeModStub {
    pub id: String,
    pub kind: ModKind,
    pub files: Vec<RemoteModFile>,
    pub total_bytes: u64,
}

#[derive(Deserialize)]
struct GitTreeResponse {
    tree: Vec<GitTreeItem>,
}

#[derive(Deserialize)]
struct GitTreeItem {
    path: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    size: u64,
}

pub fn sanitize_mod_id(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn should_skip_repo_mod_path(rel: &str) -> bool {
    let norm = rel.replace('\\', "/");
    let parts: Vec<&str> = norm.split('/').collect();
    for part in &parts {
        if matches!(
            *part,
            ".DS_Store" | "Thumbs.db" | "__MACOSX" | ".git" | "__pycache__"
        ) || part.ends_with(".disabled")
        {
            return true;
        }
    }
    if parts.first().copied() == Some("art") {
        return true;
    }
    let lower = norm.to_ascii_lowercase();
    lower.ends_with(".blend")
        || lower.ends_with(".blend1")
        || lower.ends_with(".zip")
        || lower.ends_with(".disabled")
}

pub fn encode_url_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for (idx, seg) in path.trim_start_matches('/').split('/').enumerate() {
        if idx > 0 {
            out.push('/');
        }
        for &b in seg.as_bytes() {
            let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
            if unreserved {
                out.push(b as char);
            } else {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
        }
    }
    out
}

pub fn raw_github_url(repo_path: &str) -> String {
    format!("{GITHUB_RAW_BASE}{}", encode_url_path(repo_path))
}

pub fn tree_github_url(id: &str, kind: &ModKind, entry_script: &str) -> String {
    match kind {
        ModKind::FolderLua => format!(
            "https://github.com/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/tree/{GITHUB_REPO_BRANCH}/mods/{}",
            encode_url_path(id)
        ),
        ModKind::FlatJson => format!(
            "https://github.com/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/blob/{GITHUB_REPO_BRANCH}/mods/{}",
            encode_url_path(entry_script)
        ),
    }
}

pub fn parse_dependencies_value(val: Option<&serde_json::Value>) -> Vec<RemoteModDependency> {
    let mut deps = Vec::new();
    let Some(val) = val else {
        return deps;
    };
    if let Some(arr) = val.as_array() {
        for item in arr {
            if let Some(s) = item.as_str() {
                let id = s.trim();
                if !id.is_empty() {
                    deps.push(RemoteModDependency {
                        id: id.to_string(),
                        min_version: None,
                    });
                }
            } else if let Some(obj) = item.as_object() {
                if obj.get("optional").and_then(|v| v.as_bool()) == Some(true) {
                    continue;
                }
                if let Some(id) = obj.get("id").and_then(|v| v.as_str()).map(str::trim) {
                    if !id.is_empty() {
                        let min_version = obj
                            .get("min_version")
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string);
                        deps.push(RemoteModDependency {
                            id: id.to_string(),
                            min_version,
                        });
                    }
                }
            }
        }
    } else if let Some(map) = val.as_object() {
        for (raw_id, raw_ver) in map {
            let id = raw_id.trim();
            if id.is_empty() {
                continue;
            }
            let min_version = raw_ver
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            deps.push(RemoteModDependency {
                id: id.to_string(),
                min_version,
            });
        }
    }
    deps
}

pub fn resolve_icon_from_file_list(
    explicit_icon: Option<&str>,
    rel_files: &[String],
) -> Option<String> {
    let file_set: HashSet<&str> = rel_files.iter().map(|s| s.as_str()).collect();
    if let Some(raw) = explicit_icon {
        let norm = raw.trim().replace('\\', "/");
        if is_safe_mod_rel_path(&norm) && file_set.contains(norm.as_str()) {
            return Some(norm);
        }
    }

    for cand in [
        "icon.png",
        "thumbnail.png",
        "thumb.png",
        "icon.jpg",
        "thumbnail.jpg",
    ] {
        if file_set.contains(cand) {
            return Some(cand.to_string());
        }
    }

    let mut asset_pngs: Vec<&String> = rel_files
        .iter()
        .filter(|rel| {
            if !rel.starts_with("assets/") {
                return false;
            }
            let lower = rel.to_ascii_lowercase();
            let file_name = lower.rsplit('/').next().unwrap_or("");
            lower.ends_with(".png") && !file_name.contains("battle")
        })
        .collect();
    asset_pngs.sort();
    asset_pngs.into_iter().next().cloned()
}

pub fn parse_github_tree_stubs(tree_json: &str) -> Result<Vec<TreeModStub>> {
    let parsed: GitTreeResponse =
        serde_json::from_str(tree_json).context("invalid GitHub tree JSON")?;

    let mut folder_files: BTreeMap<String, Vec<RemoteModFile>> = BTreeMap::new();
    let mut flat_json_files: Vec<(String, RemoteModFile)> = Vec::new();

    for item in parsed.tree {
        if item.kind != "blob" {
            continue;
        }
        let Some(after_mods) = item.path.strip_prefix("mods/") else {
            continue;
        };
        if after_mods.is_empty() {
            continue;
        }
        if let Some((folder_name, rel_path)) = after_mods.split_once('/') {
            if folder_name.is_empty()
                || folder_name.ends_with(".disabled")
                || folder_name.starts_with('.')
                || !is_safe_mod_rel_path(rel_path)
                || should_skip_repo_mod_path(rel_path)
            {
                continue;
            }
            folder_files
                .entry(folder_name.to_string())
                .or_default()
                .push(RemoteModFile {
                    rel_path: rel_path.to_string(),
                    repo_path: item.path,
                    size: item.size,
                });
        } else {
            let fname = after_mods;
            if fname == "catalog.json"
                || fname == "mod_index.json"
                || fname == "README.md"
                || !fname.ends_with(".json")
                || fname.ends_with(".disabled")
            {
                continue;
            }
            let mod_id = fname.strip_suffix(".json").unwrap_or(fname).to_string();
            flat_json_files.push((
                mod_id,
                RemoteModFile {
                    rel_path: fname.to_string(),
                    repo_path: item.path,
                    size: item.size,
                },
            ));
        }
    }

    let mut stubs = Vec::new();
    for (folder_id, mut files) in folder_files {
        files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
        let has_manifest_or_init = files
            .iter()
            .any(|f| f.rel_path == "mod.json" || f.rel_path == "init.lua");
        if !has_manifest_or_init {
            continue;
        }
        let total_bytes: u64 = files.iter().map(|f| f.size).sum();
        stubs.push(TreeModStub {
            id: folder_id,
            kind: ModKind::FolderLua,
            files,
            total_bytes,
        });
    }

    for (id, file) in flat_json_files {
        let total_bytes = file.size;
        stubs.push(TreeModStub {
            id,
            kind: ModKind::FlatJson,
            files: vec![file],
            total_bytes,
        });
    }

    stubs.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(stubs)
}

pub fn hydrate_stub_with_mod_json(
    stub: TreeModStub,
    mod_json_bytes: Option<&[u8]>,
) -> RemoteModEntry {
    let mut id = sanitize_mod_id(&stub.id);
    if id.is_empty() {
        id = stub.id.clone();
    }
    let mut name = id.clone();
    let mut version = "1.0".to_string();
    let mut author = "Custom".to_string();
    let mut game_version: Option<String> = None;
    let mut description = String::new();
    let mut entry_script = if stub.kind == ModKind::FlatJson {
        stub.files
            .first()
            .map(|f| f.rel_path.clone())
            .unwrap_or_else(|| format!("{id}.json"))
    } else {
        "init.lua".to_string()
    };
    let mut explicit_icon: Option<String> = None;
    let mut dependencies = Vec::new();

    if stub.kind == ModKind::FlatJson {
        name = entry_script.clone();
        version = "-".to_string();
        author = "JSON".to_string();
        description = "Flat JSON item/recipe pack".to_string();
    } else if let Some(raw) = mod_json_bytes {
        let text = String::from_utf8_lossy(raw);
        let trimmed = text.trim_start_matches('\u{feff}');
        if let Ok(meta) = serde_json::from_str::<ModMetadata>(trimmed) {
            if let Some(mid) = meta.id.filter(|s| !s.trim().is_empty()) {
                let clean = sanitize_mod_id(&mid);
                if !clean.is_empty() {
                    id = clean;
                }
            }
            if let Some(n) = meta.name.filter(|s| !s.trim().is_empty()) {
                name = n;
            }
            if let Some(v) = meta.version.filter(|s| !s.trim().is_empty()) {
                version = v;
            }
            if let Some(a) = meta.author.filter(|s| !s.trim().is_empty()) {
                author = a;
            }
            if let Some(gv) = meta.game_version.filter(|s| !s.trim().is_empty()) {
                game_version = Some(gv);
            }
            if let Some(d) = meta.description {
                description = d;
            }
            if let Some(e) = meta.entry.filter(|s| !s.trim().is_empty()) {
                entry_script = e;
            }
            explicit_icon = meta.icon.or(meta.thumbnail);
        }
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            dependencies = parse_dependencies_value(val.get("dependencies"));
        }
    }

    let rel_paths: Vec<String> = stub.files.iter().map(|f| f.rel_path.clone()).collect();
    let icon_rel_path = if stub.kind == ModKind::FolderLua {
        resolve_icon_from_file_list(explicit_icon.as_deref(), &rel_paths)
    } else {
        None
    };
    let icon_url = icon_rel_path.as_ref().and_then(|rel| {
        stub.files
            .iter()
            .find(|f| &f.rel_path == rel)
            .map(|f| raw_github_url(&f.repo_path))
    });
    let github_url = tree_github_url(&stub.id, &stub.kind, &entry_script);

    RemoteModEntry {
        id,
        name,
        version,
        author,
        game_version,
        description,
        entry_script,
        kind: stub.kind,
        icon_rel_path,
        icon_url,
        files: stub.files,
        total_bytes: stub.total_bytes,
        dependencies,
        github_url,
    }
}

pub fn parse_catalog_json(catalog_json: &str) -> Result<Vec<RemoteModEntry>> {
    let trimmed = catalog_json.trim_start_matches('\u{feff}');
    let root: serde_json::Value =
        serde_json::from_str(trimmed).context("invalid mods/catalog.json")?;
    let mods_arr = root
        .get("mods")
        .and_then(|v| v.as_array())
        .context("mods/catalog.json missing `mods` array")?;

    let mut out = Vec::new();
    for item in mods_arr {
        let Some(raw_id) = item.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let id = sanitize_mod_id(raw_id);
        if id.is_empty() {
            continue;
        }
        let kind_str = item
            .get("kind")
            .and_then(|v| v.as_str())
            .unwrap_or("folder");
        let kind = if kind_str.eq_ignore_ascii_case("json") {
            ModKind::FlatJson
        } else {
            ModKind::FolderLua
        };
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(&id)
            .to_string();
        let version = item
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("1.0")
            .to_string();
        let author = item
            .get("author")
            .and_then(|v| v.as_str())
            .unwrap_or("Custom")
            .to_string();
        let game_version = item
            .get("game_version")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let description = item
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let entry_script = item
            .get("entry")
            .and_then(|v| v.as_str())
            .unwrap_or(if kind == ModKind::FlatJson {
                ""
            } else {
                "init.lua"
            })
            .to_string();

        let mut files = Vec::new();
        let mut total_bytes = 0u64;
        if let Some(f_arr) = item.get("files").and_then(|v| v.as_array()) {
            for fobj in f_arr {
                let rel_path = fobj
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let repo_path = fobj
                    .get("repo_path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if !is_safe_mod_rel_path(rel_path)
                    || should_skip_repo_mod_path(rel_path)
                    || !repo_path.starts_with("mods/")
                    || !is_safe_mod_rel_path(repo_path)
                {
                    continue;
                }
                let size = fobj.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                total_bytes = total_bytes.saturating_add(size);
                files.push(RemoteModFile {
                    rel_path: rel_path.to_string(),
                    repo_path: repo_path.to_string(),
                    size,
                });
            }
        }
        if files.is_empty() {
            continue;
        }
        if let Some(tb) = item.get("total_bytes").and_then(|v| v.as_u64()) {
            total_bytes = tb;
        }

        let explicit_icon = item
            .get("icon")
            .or_else(|| item.get("thumbnail"))
            .and_then(|v| v.as_str());
        let rel_paths: Vec<String> = files.iter().map(|f| f.rel_path.clone()).collect();
        let icon_rel_path = if kind == ModKind::FolderLua {
            resolve_icon_from_file_list(explicit_icon, &rel_paths)
        } else {
            None
        };
        let icon_url = icon_rel_path.as_ref().and_then(|rel| {
            files
                .iter()
                .find(|f| &f.rel_path == rel)
                .map(|f| raw_github_url(&f.repo_path))
        });

        let dependencies = parse_dependencies_value(item.get("dependencies"));
        let github_url = tree_github_url(&id, &kind, &entry_script);

        out.push(RemoteModEntry {
            id,
            name,
            version,
            author,
            game_version,
            description,
            entry_script,
            kind,
            icon_rel_path,
            icon_url,
            files,
            total_bytes,
            dependencies,
            github_url,
        });
    }

    Ok(out)
}

pub fn resolve_install_order(
    target: &RemoteModEntry,
    catalog: &[RemoteModEntry],
    installed_ids: &HashSet<String>,
) -> Vec<RemoteModEntry> {
    let by_id: HashMap<&str, &RemoteModEntry> =
        catalog.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut visited: HashSet<String> = HashSet::new();
    let mut order: Vec<RemoteModEntry> = Vec::new();

    fn dfs<'a>(
        mod_entry: &'a RemoteModEntry,
        is_root: bool,
        by_id: &HashMap<&'a str, &'a RemoteModEntry>,
        installed_ids: &HashSet<String>,
        visited: &mut HashSet<String>,
        order: &mut Vec<RemoteModEntry>,
    ) {
        if !visited.insert(mod_entry.id.clone()) {
            return;
        }
        for dep in &mod_entry.dependencies {
            if installed_ids.contains(&dep.id) {
                continue;
            }
            if let Some(dep_entry) = by_id.get(dep.id.as_str()) {
                dfs(dep_entry, false, by_id, installed_ids, visited, order);
            }
        }
        if is_root || !installed_ids.contains(&mod_entry.id) {
            order.push(mod_entry.clone());
        }
    }

    dfs(
        target,
        true,
        &by_id,
        installed_ids,
        &mut visited,
        &mut order,
    );
    order
}

fn fetch_url_bytes(agent: &ureq::Agent, url: &str, max_bytes: usize) -> Result<Vec<u8>> {
    if !url.starts_with("https://") {
        bail!("refusing non-HTTPS URL: {url}");
    }
    let resp = agent
        .get(url)
        .set("User-Agent", &format!("DayR-Launcher/{APP_VERSION}"))
        .call()
        .with_context(|| format!("GET {url} failed"))?;

    if let Some(len) = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<usize>().ok())
    {
        if len > max_bytes {
            bail!("response from {url} exceeds {max_bytes} byte limit");
        }
    }

    let mut reader = resp.into_reader();
    let mut out = Vec::new();
    let mut buf = [0u8; 16_384];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if out.len() + n > max_bytes {
            bail!("download from {url} exceeded {max_bytes} byte limit");
        }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(out)
}

fn fetch_catalog_fallback_raw(agent: &ureq::Agent) -> Result<RemoteCatalogResult> {
    let bytes = fetch_url_bytes(agent, GITHUB_CATALOG_RAW_URL, 4 * 1024 * 1024)
        .context("failed to download fallback mods/catalog.json")?;
    let text = String::from_utf8(bytes).context("mods/catalog.json is not valid UTF-8")?;
    let mods = parse_catalog_json(&text)?;
    Ok(RemoteCatalogResult {
        mods,
        source_note: format!("Loaded from {GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME} (catalog.json)"),
    })
}

pub fn fetch_github_mod_catalog() -> Result<RemoteCatalogResult> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(12))
        .build();
    let ua = format!("DayR-Launcher/{APP_VERSION}");

    let tree_attempt: Result<Vec<TreeModStub>> = (|| {
        let resp = agent
            .get(GITHUB_TREE_API)
            .set("User-Agent", &ua)
            .set("Accept", "application/vnd.github+json")
            .set("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(|e| match e {
                ureq::Error::Status(403 | 429, _) => {
                    anyhow::anyhow!("GitHub API rate limit reached")
                }
                ureq::Error::Status(404, _) => {
                    anyhow::anyhow!("GitHub repository tree not found")
                }
                other => anyhow::anyhow!("GitHub tree request failed: {other}"),
            })?;
        let body = resp.into_string().context("failed to read GitHub tree")?;
        parse_github_tree_stubs(&body)
    })();

    match tree_attempt {
        Ok(stubs) if !stubs.is_empty() => {
            let mut mods = Vec::with_capacity(stubs.len());
            for stub in stubs {
                let mod_json_bytes = if stub.kind == ModKind::FolderLua {
                    stub.files
                        .iter()
                        .find(|f| f.rel_path == "mod.json")
                        .and_then(|f| {
                            fetch_url_bytes(&agent, &raw_github_url(&f.repo_path), 512 * 1024).ok()
                        })
                } else {
                    None
                };
                mods.push(hydrate_stub_with_mod_json(stub, mod_json_bytes.as_deref()));
            }
            mods.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            Ok(RemoteCatalogResult {
                mods,
                source_note: format!(
                    "Live from github.com/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME} ({GITHUB_REPO_BRANCH})"
                ),
            })
        }
        Ok(_) => fetch_catalog_fallback_raw(&agent).or_else(|_| {
            Ok(RemoteCatalogResult {
                mods: Vec::new(),
                source_note: format!(
                    "No published mods under mods/ on {GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}"
                ),
            })
        }),
        Err(tree_err) => fetch_catalog_fallback_raw(&agent).map_err(|fallback_err| {
            anyhow::anyhow!("{tree_err}; catalog fallback failed: {fallback_err}")
        }),
    }
}

pub fn fetch_thumbnail_bytes(url: &str, cache_dir: &Path, cache_key: &str) -> Result<Vec<u8>> {
    if !url.starts_with("https://") {
        bail!("refusing non-HTTPS thumbnail URL");
    }
    let safe_key = sanitize_mod_id(cache_key);
    let cache_file = (!safe_key.is_empty()).then(|| cache_dir.join(format!("{safe_key}.bin")));
    if let Some(cf) = &cache_file {
        if let Ok(cached) = fs::read(cf) {
            if is_valid_image_bytes(&cached) {
                return Ok(cached);
            }
        }
    }

    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .build();
    let bytes = fetch_url_bytes(&agent, url, MAX_THUMB_BYTES)?;
    if !is_valid_image_bytes(&bytes) {
        bail!("thumbnail response is not a valid PNG or JPEG image");
    }

    if let Some(cf) = &cache_file {
        if fs::create_dir_all(cache_dir).is_ok() {
            let _ = fs::write(cf, &bytes);
        }
    }
    Ok(bytes)
}

fn is_valid_image_bytes(bytes: &[u8]) -> bool {
    let is_png = bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n";
    let is_jpg = bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF;
    is_png || is_jpg
}

pub fn install_remote_mod<F>(
    entry: &RemoteModEntry,
    mods_dir: &Path,
    mut on_progress: F,
) -> Result<String>
where
    F: FnMut(f32, String),
{
    if entry.files.is_empty() {
        bail!("mod `{}` has no downloadable files", entry.id);
    }
    if entry.files.len() > MAX_MOD_FILES {
        bail!(
            "mod `{}` has {} files (limit {MAX_MOD_FILES})",
            entry.id,
            entry.files.len()
        );
    }
    let declared_total: u64 = entry.files.iter().map(|f| f.size).sum();
    if declared_total > MAX_MOD_TOTAL_BYTES {
        bail!("mod `{}` exceeds 64 MB size limit", entry.id);
    }

    fs::create_dir_all(mods_dir)?;
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .build();

    if entry.kind == ModKind::FlatJson {
        let f = &entry.files[0];
        if !is_safe_mod_rel_path(&f.rel_path) {
            bail!("unsafe file path `{}`", f.rel_path);
        }
        on_progress(0.3, format!("Downloading {}...", f.rel_path));
        let bytes = fetch_url_bytes(
            &agent,
            &raw_github_url(&f.repo_path),
            MAX_MOD_TOTAL_BYTES as usize,
        )?;
        let _: serde_json::Value = serde_json::from_slice(&bytes)
            .with_context(|| format!("invalid JSON in `{}`", f.rel_path))?;

        let safe_name = f
            .rel_path
            .rsplit('/')
            .next()
            .unwrap_or("pack.json")
            .to_string();
        let disabled_sibling = mods_dir.join(format!("{safe_name}.disabled"));
        if disabled_sibling.exists() {
            let _ = fs::remove_file(&disabled_sibling);
        }
        fs::write(mods_dir.join(&safe_name), &bytes)?;
        let _ = write_mod_index(mods_dir)?;
        on_progress(1.0, format!("Installed {safe_name}"));
        return Ok(safe_name);
    }

    let mod_id = sanitize_mod_id(&entry.id);
    if mod_id.is_empty() {
        bail!("invalid mod id `{}`", entry.id);
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let stage = std::env::temp_dir().join(format!(
        "dayr_gh_mod_{}_{}_{}",
        mod_id,
        std::process::id(),
        stamp
    ));
    if stage.exists() {
        let _ = fs::remove_dir_all(&stage);
    }
    fs::create_dir_all(&stage)?;

    let install_res: Result<String> = (|| {
        let mut downloaded_total: u64 = 0;
        let total_files = entry.files.len();
        for (idx, file) in entry.files.iter().enumerate() {
            if !is_safe_mod_rel_path(&file.rel_path) || should_skip_repo_mod_path(&file.rel_path) {
                bail!("blocked unsafe mod path `{}`", file.rel_path);
            }
            let pct = (idx as f32) / (total_files as f32);
            on_progress(pct, format!("Downloading {}/{}...", mod_id, file.rel_path));

            let remaining = MAX_MOD_TOTAL_BYTES.saturating_sub(downloaded_total) as usize;
            let bytes = fetch_url_bytes(&agent, &raw_github_url(&file.repo_path), remaining)?;
            downloaded_total = downloaded_total.saturating_add(bytes.len() as u64);

            let mut out_path = stage.clone();
            for seg in file.rel_path.split('/') {
                out_path.push(seg);
            }
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&out_path, &bytes)?;
        }

        let has_manifest = stage.join("mod.json").is_file();
        let has_entry = stage.join(&entry.entry_script).is_file();
        if !has_manifest && !has_entry {
            bail!(
                "downloaded mod `{mod_id}` is missing mod.json and {}",
                entry.entry_script
            );
        }

        let disabled_dest = mods_dir.join(format!("{mod_id}.disabled"));
        if disabled_dest.exists() {
            let _ = fs::remove_dir_all(&disabled_dest);
        }
        let dest = mods_dir.join(&mod_id);
        if dest.exists() {
            fs::remove_dir_all(&dest)?;
        }
        copy_dir_filtered(&stage, &dest)?;
        let _ = write_mod_index(mods_dir)?;
        on_progress(1.0, format!("Installed {mod_id}"));
        Ok(mod_id.clone())
    })();

    let _ = fs::remove_dir_all(&stage);
    install_res
}

pub fn install_dev_mod_folder(dev_mod_dir: &Path, mods_dir: &Path) -> Result<String> {
    if !dev_mod_dir.is_dir() {
        bail!("dev mod directory does not exist: {}", dev_mod_dir.display());
    }
    fs::create_dir_all(mods_dir)?;

    let dir_name = dev_mod_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("dev_mod");
    let mut mod_id = dir_name
        .strip_suffix(".disabled")
        .unwrap_or(dir_name)
        .to_string();

    let meta_path = dev_mod_dir.join("mod.json");
    let mut entry_script = "init.lua".to_string();
    if meta_path.is_file() {
        let raw = fs::read_to_string(&meta_path)?;
        if let Ok(meta) = serde_json::from_str::<ModMetadata>(raw.trim_start_matches('\u{feff}')) {
            if let Some(id) = meta.id.filter(|s| !s.trim().is_empty()) {
                mod_id = id;
            }
            if let Some(e) = meta.entry.filter(|s| !s.trim().is_empty()) {
                entry_script = e;
            }
        }
    }

    if !meta_path.is_file() && !dev_mod_dir.join(&entry_script).is_file() {
        bail!("dev mod must contain mod.json or {entry_script}");
    }

    let clean_id = sanitize_mod_id(&mod_id);
    if clean_id.is_empty() {
        bail!("invalid dev mod id");
    }

    let disabled_dest = mods_dir.join(format!("{clean_id}.disabled"));
    if disabled_dest.exists() {
        let _ = fs::remove_dir_all(&disabled_dest);
    }
    let dest = mods_dir.join(&clean_id);
    if dest.exists() {
        fs::remove_dir_all(&dest)?;
    }
    copy_dir_filtered(dev_mod_dir, &dest)?;
    let _ = write_mod_index(mods_dir)?;
    Ok(clean_id)
}

fn copy_dir_filtered(src: &Path, dst: &Path) -> Result<()> {
    copy_dir_filtered_rel(src, src, dst)
}

fn copy_dir_filtered_rel(root: &Path, src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let sp = entry.path();
        let rel = sp
            .strip_prefix(root)
            .unwrap_or(&sp)
            .to_string_lossy()
            .replace('\\', "/");
        if should_skip_repo_mod_path(&rel) {
            continue;
        }
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            copy_dir_filtered_rel(root, &sp, &dp)?;
        } else if sp.is_file() {
            fs::copy(&sp, &dp)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_parser_groups_mods_and_skips_art_blend_disabled_and_catalog() {
        let tree_json = r#"{
            "tree": [
                { "path": "README.md", "type": "blob", "size": 100 },
                { "path": "mods/catalog.json", "type": "blob", "size": 500 },
                { "path": "mods/README.md", "type": "blob", "size": 200 },
                { "path": "mods/ak50_m21/mod.json", "type": "blob", "size": 420 },
                { "path": "mods/ak50_m21/init.lua", "type": "blob", "size": 1200 },
                { "path": "mods/ak50_m21/assets/ak50_m21_rifle.png", "type": "blob", "size": 16000 },
                { "path": "mods/ak50_m21/assets/ak50_m21_battle.png", "type": "blob", "size": 4000 },
                { "path": "mods/relics_of_the_road/mod.json", "type": "blob", "size": 450 },
                { "path": "mods/relics_of_the_road/art/wip.blend", "type": "blob", "size": 999999 },
                { "path": "mods/relics_of_the_road/assets/ror_batya_badge.png", "type": "blob", "size": 40000 },
                { "path": "mods/hidden_mod.disabled/init.lua", "type": "blob", "size": 100 },
                { "path": "mods/sandbox_test/empty.txt", "type": "blob", "size": 10 },
                { "path": "mods/pack.json", "type": "blob", "size": 300 },
                { "path": "mods/disabled_pack.json.disabled", "type": "blob", "size": 300 }
            ]
        }"#;

        let stubs = parse_github_tree_stubs(tree_json).unwrap();
        let ids: Vec<&str> = stubs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["ak50_m21", "pack", "relics_of_the_road"]);

        let relics = stubs
            .iter()
            .find(|s| s.id == "relics_of_the_road")
            .unwrap();
        assert_eq!(relics.files.len(), 2);
        assert!(!relics.files.iter().any(|f| f.rel_path.contains("art/")));
    }

    #[test]
    fn icon_resolver_prioritizes_explicit_then_root_then_non_battle_asset() {
        let files = vec![
            "assets/gun_battle.png".to_string(),
            "assets/gun_item.png".to_string(),
            "icon.png".to_string(),
            "mod.json".to_string(),
        ];
        assert_eq!(
            resolve_icon_from_file_list(Some("assets/gun_item.png"), &files).as_deref(),
            Some("assets/gun_item.png")
        );
        // Unsafe explicit path falls back to root icon.png
        assert_eq!(
            resolve_icon_from_file_list(Some("../evil.png"), &files).as_deref(),
            Some("icon.png")
        );
        // Without root icon.png, selects non-battle PNG in assets/
        let no_root = vec![
            "assets/gun_battle.png".to_string(),
            "assets/gun_item.png".to_string(),
        ];
        assert_eq!(
            resolve_icon_from_file_list(None, &no_root).as_deref(),
            Some("assets/gun_item.png")
        );
    }

    #[test]
    fn catalog_json_parser_and_dependency_order_handle_cycles_and_missing_deps() {
        let catalog_json = r#"{
            "schema": 1,
            "mods": [
                {
                    "id": "dayr_loot_ui_framework",
                    "name": "Loot UI",
                    "version": "1.1.0",
                    "kind": "folder",
                    "entry": "init.lua",
                    "icon": "icon.png",
                    "dependencies": [],
                    "files": [
                        { "path": "icon.png", "repo_path": "mods/dayr_loot_ui_framework/icon.png", "size": 1000 },
                        { "path": "init.lua", "repo_path": "mods/dayr_loot_ui_framework/init.lua", "size": 2000 }
                    ]
                },
                {
                    "id": "relics_of_the_road",
                    "name": "Relics of the Road",
                    "version": "0.2.1",
                    "kind": "folder",
                    "entry": "init.lua",
                    "dependencies": [{ "id": "dayr_loot_ui_framework", "min_version": "1.0.0" }],
                    "files": [
                        { "path": "assets/ror_batya_badge.png", "repo_path": "mods/relics_of_the_road/assets/ror_batya_badge.png", "size": 4000 },
                        { "path": "init.lua", "repo_path": "mods/relics_of_the_road/init.lua", "size": 5000 }
                    ]
                }
            ]
        }"#;

        let parsed = parse_catalog_json(catalog_json).unwrap();
        assert_eq!(parsed.len(), 2);
        assert!(parsed[0].icon_url.as_deref().unwrap().ends_with("icon.png"));
        assert_eq!(
            parsed[1].icon_rel_path.as_deref(),
            Some("assets/ror_batya_badge.png")
        );

        let installed = HashSet::new();
        let order = resolve_install_order(&parsed[1], &parsed, &installed);
        let order_ids: Vec<&str> = order.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            order_ids,
            vec!["dayr_loot_ui_framework", "relics_of_the_road"]
        );

        let mut already = HashSet::new();
        already.insert("dayr_loot_ui_framework".to_string());
        let order2 = resolve_install_order(&parsed[1], &parsed, &already);
        let order2_ids: Vec<&str> = order2.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(order2_ids, vec!["relics_of_the_road"]);
    }

    #[test]
    fn install_dev_mod_folder_skips_art_and_updates_mod_index() {
        let base = std::env::temp_dir().join(format!("dayr_dev_mod_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let dev_mod = base.join("dev_mods").join("my_wip_mod");
        fs::create_dir_all(dev_mod.join("art")).unwrap();
        fs::create_dir_all(dev_mod.join("assets")).unwrap();
        fs::write(
            dev_mod.join("mod.json"),
            r#"{"id":"my_wip_mod","name":"WIP Mod","version":"0.1.0","icon":"icon.png"}"#,
        )
        .unwrap();
        fs::write(dev_mod.join("init.lua"), "local M = ...").unwrap();
        fs::write(dev_mod.join("icon.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        fs::write(dev_mod.join("art").join("scene.blend"), b"BLEND").unwrap();

        let game_mods = base.join("pc-runtime").join("Resources").join("mods");
        let id = install_dev_mod_folder(&dev_mod, &game_mods).unwrap();
        assert_eq!(id, "my_wip_mod");
        assert!(game_mods.join("my_wip_mod").join("init.lua").is_file());
        assert!(game_mods.join("my_wip_mod").join("icon.png").is_file());
        assert!(!game_mods.join("my_wip_mod").join("art").exists());
        assert!(game_mods.join("mod_index.json").is_file());

        // Also confirm folder name is preserved when mod.json omits `id`
        let nameless = base.join("dev_mods").join("custom_folder_only");
        fs::create_dir_all(&nameless).unwrap();
        fs::write(nameless.join("mod.json"), r#"{"name":"No ID"}"#).unwrap();
        fs::write(nameless.join("init.lua"), "local M = ...").unwrap();
        let preserved_id = install_dev_mod_folder(&nameless, &game_mods).unwrap();
        assert_eq!(preserved_id, "custom_folder_only");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn parse_dependencies_supports_object_maps_and_skips_optional() {
        let map_val: serde_json::Value =
            serde_json::json!({ "dayr_loot_ui_framework": ">=1.0.0" });
        let deps = parse_dependencies_value(Some(&map_val));
        assert_eq!(
            deps,
            vec![RemoteModDependency {
                id: "dayr_loot_ui_framework".to_string(),
                min_version: Some(">=1.0.0".to_string()),
            }]
        );

        let arr_val: serde_json::Value = serde_json::json!([
            { "id": "required_fw", "min_version": "1.0.0" },
            { "id": "optional_fw", "min_version": "1.0.0", "optional": true }
        ]);
        let arr_deps = parse_dependencies_value(Some(&arr_val));
        assert_eq!(arr_deps.len(), 1);
        assert_eq!(arr_deps[0].id, "required_fw");
    }
}

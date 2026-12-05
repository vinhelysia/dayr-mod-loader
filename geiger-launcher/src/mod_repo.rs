use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::bootstrap::{
    is_safe_mod_rel_path, write_mod_index, ModKind, ModMetadata,
};
use crate::updater::{is_version_newer, APP_VERSION};

pub const GITHUB_REPO_OWNER: &str = "vinhelysia";
pub const GITHUB_REPO_NAME: &str = "geiger-mod-loader";
pub const GITHUB_REPO_BRANCH: &str = "main";
pub const GITHUB_TREE_API: &str =
    "https://api.github.com/repos/vinhelysia/geiger-mod-loader/git/trees/main?recursive=1";
pub const GITHUB_RAW_BASE: &str =
    "https://raw.githubusercontent.com/vinhelysia/geiger-mod-loader/main/";
pub const GITHUB_CATALOG_RAW_URL: &str =
    "https://raw.githubusercontent.com/vinhelysia/geiger-mod-loader/main/mods/catalog.json";

pub const MAX_MOD_FILES: usize = 512;
pub const MAX_MOD_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_THUMB_BYTES: usize = 2 * 1024 * 1024;
const PARALLEL_DOWNLOAD_WORKERS: usize = 6;

#[derive(Debug, Clone)]
pub struct DecodedThumb {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

fn shared_http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(20))
            .timeout_write(Duration::from_secs(10))
            .max_idle_connections(16)
            .max_idle_connections_per_host(12)
            .build()
    })
}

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
    pub zip_repo_path: Option<String>,
    pub zip_size: Option<u64>,
    pub zip_sha256: Option<String>,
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
    pub zip_repo_path: Option<String>,
    pub zip_size: Option<u64>,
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
        || lower.ends_with(".lu")
        || lower.ends_with(".meta")
}

pub fn is_safe_zip_repo_path(zp: &str) -> bool {
    let trimmed = zp.trim();
    (trimmed.starts_with("mod_packages/") || trimmed.starts_with("mods/"))
        && trimmed.to_ascii_lowercase().ends_with(".zip")
        && is_safe_mod_rel_path(trimmed)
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

    let mut asset_imgs: Vec<&String> = rel_files
        .iter()
        .filter(|rel| {
            if !rel.starts_with("assets/") {
                return false;
            }
            let lower = rel.to_ascii_lowercase();
            let file_name = lower.rsplit('/').next().unwrap_or("");
            let is_img = lower.ends_with(".png")
                || lower.ends_with(".jpg")
                || lower.ends_with(".jpeg");
            is_img && !file_name.contains("_battle")
        })
        .collect();
    asset_imgs.sort();
    asset_imgs.into_iter().next().cloned()
}

pub fn parse_github_tree_stubs(tree_json: &str) -> Result<Vec<TreeModStub>> {
    let parsed: GitTreeResponse =
        serde_json::from_str(tree_json).context("invalid GitHub tree JSON")?;

    let mut folder_files: BTreeMap<String, Vec<RemoteModFile>> = BTreeMap::new();
    let mut flat_json_files: Vec<(String, RemoteModFile)> = Vec::new();
    let mut zip_packages: HashMap<String, (String, u64)> = HashMap::new();

    for item in parsed.tree {
        if item.kind != "blob" {
            continue;
        }
        if let Some(after_pkg) = item.path.strip_prefix("mod_packages/") {
            if !after_pkg.contains('/')
                && after_pkg.to_ascii_lowercase().ends_with(".zip")
                && is_safe_mod_rel_path(&item.path)
            {
                let stem = &after_pkg[..after_pkg.len() - 4];
                if !stem.is_empty() {
                    zip_packages.insert(stem.to_string(), (item.path, item.size));
                }
            }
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
        let pkg = zip_packages.get(&folder_id).cloned();
        stubs.push(TreeModStub {
            id: folder_id,
            kind: ModKind::FolderLua,
            files,
            total_bytes,
            zip_repo_path: pkg.as_ref().map(|(p, _)| p.clone()),
            zip_size: pkg.map(|(_, sz)| sz),
        });
    }

    for (id, file) in flat_json_files {
        let total_bytes = file.size;
        stubs.push(TreeModStub {
            id,
            kind: ModKind::FlatJson,
            files: vec![file],
            total_bytes,
            zip_repo_path: None,
            zip_size: None,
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
        zip_repo_path: stub.zip_repo_path,
        zip_size: stub.zip_size,
        zip_sha256: None,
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
                let default_repo_path;
                let repo_path = match fobj
                    .get("repo_path")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(rp) => rp,
                    None => {
                        default_repo_path = if kind == ModKind::FlatJson {
                            format!("mods/{rel_path}")
                        } else {
                            format!("mods/{id}/{rel_path}")
                        };
                        default_repo_path.as_str()
                    }
                };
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
        let zip_repo_path = item
            .get("zip_path")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| is_safe_zip_repo_path(s))
            .map(str::to_string);
        let zip_size = item
            .get("zip_size")
            .and_then(|v| v.as_u64())
            .filter(|&sz| sz > 0 && sz <= MAX_MOD_TOTAL_BYTES);
        let zip_sha256 = item
            .get("zip_sha256")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
            .map(|s| s.to_ascii_lowercase());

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
            zip_repo_path,
            zip_size,
            zip_sha256,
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

#[derive(Debug, Clone)]
pub struct BulkModUpdateItem {
    pub entry: RemoteModEntry,
    pub keep_disabled: bool,
}

pub fn resolve_bulk_update_order(
    installed: &[(String, String, bool)],
    catalog: &[RemoteModEntry],
) -> Vec<BulkModUpdateItem> {
    let mut installed_by_id: HashMap<&str, (&str, bool)> = installed
        .iter()
        .map(|(id, ver, enabled)| (id.as_str(), (ver.as_str(), *enabled)))
        .collect();
    if let Some(&legacy) = installed_by_id.get("dayr_loot_ui_framework") {
        installed_by_id
            .entry("geiger_loot_ui_framework")
            .or_insert(legacy);
    }
    let by_id: HashMap<&str, &RemoteModEntry> =
        catalog.iter().map(|m| (m.id.as_str(), m)).collect();

    let mut roots: Vec<(&RemoteModEntry, bool)> = Vec::new();
    let mut seen_roots: HashSet<&str> = HashSet::new();
    for (id, cur_ver, enabled) in installed {
        let lookup_id = if id == "dayr_loot_ui_framework"
            && by_id.contains_key("geiger_loot_ui_framework")
            && !by_id.contains_key("dayr_loot_ui_framework")
        {
            "geiger_loot_ui_framework"
        } else {
            id.as_str()
        };
        if !seen_roots.insert(lookup_id) {
            continue;
        }
        if let Some(&remote) = by_id.get(lookup_id) {
            if is_version_newer(&remote.version, cur_ver) {
                roots.push((remote, *enabled));
            }
        }
    }
    if roots.is_empty() {
        return Vec::new();
    }

    let mut needed_by_enabled: HashSet<String> = HashSet::new();
    let mut enabled_walked: HashSet<String> = HashSet::new();
    fn collect_enabled_deps<'a>(
        mod_entry: &'a RemoteModEntry,
        by_id: &HashMap<&'a str, &'a RemoteModEntry>,
        walked: &mut HashSet<String>,
        needed_by_enabled: &mut HashSet<String>,
    ) {
        if !walked.insert(mod_entry.id.clone()) {
            return;
        }
        for dep in &mod_entry.dependencies {
            needed_by_enabled.insert(dep.id.clone());
            if let Some(&dep_entry) = by_id.get(dep.id.as_str()) {
                collect_enabled_deps(dep_entry, by_id, walked, needed_by_enabled);
            }
        }
    }
    for (root, enabled) in &roots {
        if *enabled {
            collect_enabled_deps(root, &by_id, &mut enabled_walked, &mut needed_by_enabled);
        }
    }

    let mut visited: HashSet<String> = HashSet::new();
    let mut order: Vec<BulkModUpdateItem> = Vec::new();
    fn dfs<'a>(
        mod_entry: &'a RemoteModEntry,
        by_id: &HashMap<&'a str, &'a RemoteModEntry>,
        installed_by_id: &HashMap<&'a str, (&'a str, bool)>,
        needed_by_enabled: &HashSet<String>,
        visited: &mut HashSet<String>,
        order: &mut Vec<BulkModUpdateItem>,
    ) {
        if !visited.insert(mod_entry.id.clone()) {
            return;
        }
        for dep in &mod_entry.dependencies {
            if let Some(&dep_entry) = by_id.get(dep.id.as_str()) {
                let dep_needs_install_or_update = match installed_by_id.get(dep.id.as_str()) {
                    None => true,
                    Some(&(cur_dep_ver, _)) => {
                        is_version_newer(&dep_entry.version, cur_dep_ver)
                            || dep
                                .min_version
                                .as_deref()
                                .map(|mv| is_version_newer(mv, cur_dep_ver))
                                .unwrap_or(false)
                    }
                };
                if dep_needs_install_or_update {
                    dfs(
                        dep_entry,
                        by_id,
                        installed_by_id,
                        needed_by_enabled,
                        visited,
                        order,
                    );
                }
            }
        }
        let keep_disabled = match installed_by_id.get(mod_entry.id.as_str()) {
            Some(&(_, false)) => !needed_by_enabled.contains(&mod_entry.id),
            _ => false,
        };
        order.push(BulkModUpdateItem {
            entry: mod_entry.clone(),
            keep_disabled,
        });
    }

    for (root, _) in roots {
        dfs(
            root,
            &by_id,
            &installed_by_id,
            &needed_by_enabled,
            &mut visited,
            &mut order,
        );
    }
    order
}

fn read_response_capped(resp: ureq::Response, url: &str, max_bytes: usize) -> Result<Vec<u8>> {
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

fn fetch_url_bytes(agent: &ureq::Agent, url: &str, max_bytes: usize) -> Result<Vec<u8>> {
    if !url.starts_with("https://") {
        bail!("refusing non-HTTPS URL: {url}");
    }
    let resp = agent
        .get(url)
        .set("User-Agent", &format!("Geiger-Launcher/{APP_VERSION}"))
        .call()
        .with_context(|| format!("GET {url} failed"))?;
    read_response_capped(resp, url, max_bytes)
}

enum ZipFetchOutcome {
    Bytes(Vec<u8>),
    NotFoundFallback,
}

fn fetch_zip_bytes_with_progress<F>(
    agent: &ureq::Agent,
    url: &str,
    max_bytes: usize,
    declared_size: Option<u64>,
    mut on_chunk: F,
) -> Result<ZipFetchOutcome>
where
    F: FnMut(u64, Option<u64>),
{
    if !url.starts_with("https://") {
        bail!("refusing non-HTTPS URL: {url}");
    }
    let resp = match agent
        .get(url)
        .set("User-Agent", &format!("Geiger-Launcher/{APP_VERSION}"))
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Ok(ZipFetchOutcome::NotFoundFallback),
        Err(e) => return Err(anyhow::anyhow!("GET {url} failed: {e}")),
    };

    let header_len = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .or(declared_size);
    if let Some(len) = header_len {
        if len > max_bytes as u64 {
            bail!("response from {url} exceeds {max_bytes} byte limit");
        }
    }

    let mut reader = resp.into_reader();
    let mut out = Vec::with_capacity(header_len.unwrap_or(65_536).min(8 * 1024 * 1024) as usize);
    let mut buf = [0u8; 32_768];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if out.len() + n > max_bytes {
            bail!("download from {url} exceeded {max_bytes} byte limit");
        }
        out.extend_from_slice(&buf[..n]);
        on_chunk(out.len() as u64, header_len);
    }
    Ok(ZipFetchOutcome::Bytes(out))
}

pub fn extract_mod_zip_bytes_to_stage(
    zip_bytes: &[u8],
    expected_sha256: Option<&str>,
    entry_script: &str,
    stage: &Path,
) -> Result<()> {
    if let Some(exp) = expected_sha256 {
        let digest = Sha256::digest(zip_bytes);
        let mut actual_hex = String::with_capacity(64);
        for b in digest {
            actual_hex.push_str(&format!("{b:02x}"));
        }
        if !actual_hex.eq_ignore_ascii_case(exp.trim()) {
            bail!(
                "SHA-256 mismatch on downloaded mod archive (expected {}, got {})",
                exp.trim(),
                actual_hex
            );
        }
    }

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes))
        .context("downloaded mod package is not a valid .zip archive")?;
    if archive.len() > MAX_MOD_FILES * 2 {
        bail!(
            "mod zip archive has {} entries (limit {})",
            archive.len(),
            MAX_MOD_FILES * 2
        );
    }

    let raw_extract = stage.join("__zip_extract_raw");
    if raw_extract.exists() {
        let _ = fs::remove_dir_all(&raw_extract);
    }
    fs::create_dir_all(&raw_extract)?;

    let extract_res: Result<()> = (|| {
        let mut total_uncompressed: u64 = 0;
        let mut file_count: usize = 0;

        for i in 0..archive.len() {
            let mut zf = archive.by_index(i)?;
            let raw_name = zf.name().replace('\\', "/");
            if raw_name.starts_with("__MACOSX/")
                || raw_name.ends_with("/.DS_Store")
                || raw_name == ".DS_Store"
            {
                continue;
            }
            let Some(enclosed) = zf.enclosed_name() else {
                bail!("blocked unsafe zip path `{}`", zf.name());
            };
            if zf.is_dir() {
                continue;
            }
            file_count += 1;
            if file_count > MAX_MOD_FILES {
                bail!("mod zip exceeds {MAX_MOD_FILES} file limit");
            }
            if zf.size() > MAX_MOD_TOTAL_BYTES {
                bail!("mod zip entry `{raw_name}` exceeds 64 MB limit");
            }
            let out_path = raw_extract.join(enclosed);
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out_f = fs::File::create(&out_path)?;
            let mut buf = [0u8; 16_384];
            loop {
                let n = zf.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                total_uncompressed = total_uncompressed.saturating_add(n as u64);
                if total_uncompressed > MAX_MOD_TOTAL_BYTES {
                    bail!("decompressed mod zip exceeds 64 MB limit");
                }
                std::io::Write::write_all(&mut out_f, &buf[..n])?;
            }
        }

        let mod_root = if raw_extract.join("mod.json").is_file()
            || raw_extract.join(entry_script).is_file()
            || raw_extract.join("init.lua").is_file()
        {
            raw_extract.clone()
        } else {
            let mut subdirs = Vec::new();
            for item in fs::read_dir(&raw_extract)? {
                let p = item?.path();
                if p.is_dir() {
                    subdirs.push(p);
                }
            }
            if subdirs.len() == 1
                && (subdirs[0].join("mod.json").is_file()
                    || subdirs[0].join(entry_script).is_file()
                    || subdirs[0].join("init.lua").is_file())
            {
                subdirs.remove(0)
            } else {
                bail!("mod zip archive is missing mod.json and {entry_script}");
            }
        };

        copy_dir_filtered(&mod_root, stage)?;
        Ok(())
    })();

    let _ = fs::remove_dir_all(&raw_extract);
    extract_res
}

pub fn load_cached_catalog(cache_dir: &Path) -> Option<RemoteCatalogResult> {
    let cache_path = cache_dir.join("catalog_cache.json");
    let text = fs::read_to_string(cache_path).ok()?;
    let mods = parse_catalog_json(&text).ok()?;
    if mods.is_empty() {
        return None;
    }
    Some(RemoteCatalogResult {
        mods,
        source_note: "Geiger Mod Catalog (cached, refreshing...)".to_string(),
    })
}

fn fetch_catalog_primary_raw(
    agent: &ureq::Agent,
    cache_dir: Option<&Path>,
) -> Result<RemoteCatalogResult> {
    let cache_json_path = cache_dir.map(|d| d.join("catalog_cache.json"));
    let cache_etag_path = cache_dir.map(|d| d.join("catalog_etag.txt"));

    let mut req = agent
        .get(GITHUB_CATALOG_RAW_URL)
        .set("User-Agent", &format!("Geiger-Launcher/{APP_VERSION}"));

    let cached_text = cache_json_path
        .as_ref()
        .and_then(|p| fs::read_to_string(p).ok());
    if cached_text.is_some() {
        if let Some(etag) = cache_etag_path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            req = req.set("If-None-Match", &etag);
        }
    }

    let resp = req
        .call()
        .context("failed to download mods/catalog.json")?;

    if resp.status() == 304 {
        if let Some(text) = cached_text {
            if let Ok(mods) = parse_catalog_json(&text) {
                return Ok(RemoteCatalogResult {
                    mods,
                    source_note: "Up to date with Geiger Mod Catalog (catalog.json)".to_string(),
                });
            }
        }
    }

    let new_etag = resp.header("ETag").map(|s| s.trim().to_string());
    let bytes = read_response_capped(resp, GITHUB_CATALOG_RAW_URL, 8 * 1024 * 1024)?;
    let text = String::from_utf8(bytes).context("mods/catalog.json is not valid UTF-8")?;
    let mods = parse_catalog_json(&text)?;

    if let Some(dir) = cache_dir {
        if fs::create_dir_all(dir).is_ok() {
            if let Some(p) = &cache_json_path {
                let _ = fs::write(p, text.as_bytes());
            }
            if let (Some(p), Some(etag)) = (&cache_etag_path, new_etag) {
                let _ = fs::write(p, etag.as_bytes());
            }
        }
    }

    Ok(RemoteCatalogResult {
        mods,
        source_note: "Loaded from Geiger Mod Catalog (catalog.json)".to_string(),
    })
}

fn fetch_tree_fallback_parallel(agent: &ureq::Agent) -> Result<RemoteCatalogResult> {
    let ua = format!("Geiger-Launcher/{APP_VERSION}");
    let resp = agent
        .get(GITHUB_TREE_API)
        .set("User-Agent", &ua)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(403 | 429, _) => anyhow::anyhow!("GitHub API rate limit reached"),
            ureq::Error::Status(404, _) => anyhow::anyhow!("GitHub repository tree not found"),
            other => anyhow::anyhow!("GitHub tree request failed: {other}"),
        })?;
    let body = resp.into_string().context("failed to read GitHub tree")?;
    let stubs = parse_github_tree_stubs(&body)?;
    if stubs.is_empty() {
        return Ok(RemoteCatalogResult {
            mods: Vec::new(),
            source_note: "No published mods under mods/ in Geiger Mod Catalog".to_string(),
        });
    }

    let total = stubs.len();
    let workers = total.min(PARALLEL_DOWNLOAD_WORKERS).max(1);
    let cursor = AtomicUsize::new(0);
    let results: Mutex<Vec<RemoteModEntry>> = Mutex::new(Vec::with_capacity(total));
    let stubs_ref = &stubs;

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let idx = cursor.fetch_add(1, Ordering::Relaxed);
                if idx >= total {
                    break;
                }
                let stub = stubs_ref[idx].clone();
                let mod_json_bytes = if stub.kind == ModKind::FolderLua {
                    stub.files
                        .iter()
                        .find(|f| f.rel_path == "mod.json")
                        .and_then(|f| {
                            fetch_url_bytes(agent, &raw_github_url(&f.repo_path), 512 * 1024).ok()
                        })
                } else {
                    None
                };
                let entry = hydrate_stub_with_mod_json(stub, mod_json_bytes.as_deref());
                if let Ok(mut guard) = results.lock() {
                    guard.push(entry);
                }
            });
        }
    });

    let mut mods = results.into_inner().unwrap_or_default();
    mods.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(RemoteCatalogResult {
        mods,
        source_note: "Live from Geiger Mod Catalog".to_string(),
    })
}

pub fn fetch_github_mod_catalog() -> Result<RemoteCatalogResult> {
    fetch_github_mod_catalog_cached(None)
}

pub fn fetch_github_mod_catalog_cached(cache_dir: Option<&Path>) -> Result<RemoteCatalogResult> {
    let agent = shared_http_agent();
    match fetch_catalog_primary_raw(agent, cache_dir) {
        Ok(cat) if !cat.mods.is_empty() => Ok(cat),
        Ok(_) => fetch_tree_fallback_parallel(agent),
        Err(cat_err) => fetch_tree_fallback_parallel(agent).or_else(|tree_err| {
            if let Some(dir) = cache_dir {
                if let Some(mut stale) = load_cached_catalog(dir) {
                    stale.source_note = format!(
                        "Offline cached catalog ({} mods)",
                        stale.mods.len()
                    );
                    return Ok(stale);
                }
            }
            Err(anyhow::anyhow!(
                "{cat_err}; tree fallback failed: {tree_err}"
            ))
        }),
    }
}

pub fn thumbnail_cache_key(mod_id: &str, version: &str, url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(version.as_bytes());
    hasher.update(b"|");
    hasher.update(url.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(12);
    for &b in &digest[..6] {
        hex.push_str(&format!("{b:02x}"));
    }
    let clean = sanitize_mod_id(mod_id);
    if clean.is_empty() {
        hex
    } else {
        format!("{clean}_{hex}")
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

    let bytes = fetch_url_bytes(shared_http_agent(), url, MAX_THUMB_BYTES)?;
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

pub fn decode_thumb_rgba(bytes: &[u8], max_dim: u32) -> Option<DecodedThumb> {
    let img = image::load_from_memory(bytes).ok()?;
    let w = img.width();
    let h = img.height();
    let cap = max_dim.max(32);
    let scaled = if w > cap || h > cap {
        img.resize(cap, cap, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = scaled.to_rgba8();
    Some(DecodedThumb {
        width: rgba.width() as usize,
        height: rgba.height() as usize,
        rgba: rgba.into_raw(),
    })
}

pub fn fetch_and_decode_thumbnail(
    url: &str,
    cache_dir: &Path,
    cache_key: &str,
    max_dim: u32,
) -> Result<DecodedThumb> {
    let safe_key = sanitize_mod_id(cache_key);
    let scaled_cache =
        (!safe_key.is_empty()).then(|| cache_dir.join(format!("{safe_key}_{max_dim}.rgba")));
    if let Some(scf) = &scaled_cache {
        if let Ok(raw) = fs::read(scf) {
            if raw.len() > 8 {
                let w = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as usize;
                let h = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize;
                if w > 0 && w <= 512 && h > 0 && h <= 512 && raw.len() == 8 + w * h * 4 {
                    return Ok(DecodedThumb {
                        width: w,
                        height: h,
                        rgba: raw[8..].to_vec(),
                    });
                }
            }
        }
    }

    let bytes = fetch_thumbnail_bytes(url, cache_dir, cache_key)?;
    let decoded = decode_thumb_rgba(&bytes, max_dim)
        .context("failed to decode thumbnail PNG/JPEG bytes")?;

    if let Some(scf) = &scaled_cache {
        if fs::create_dir_all(cache_dir).is_ok() {
            let mut buf = Vec::with_capacity(8 + decoded.rgba.len());
            buf.extend_from_slice(&(decoded.width as u32).to_le_bytes());
            buf.extend_from_slice(&(decoded.height as u32).to_le_bytes());
            buf.extend_from_slice(&decoded.rgba);
            let _ = fs::write(scf, &buf);
        }
    }
    Ok(decoded)
}

fn is_valid_image_bytes(bytes: &[u8]) -> bool {
    let is_png = bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n";
    let is_jpg = bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF;
    is_png || is_jpg
}

pub fn install_remote_mod<F>(
    entry: &RemoteModEntry,
    mods_dir: &Path,
    on_progress: F,
) -> Result<String>
where
    F: FnMut(f32, String),
{
    install_remote_mod_with_options(entry, mods_dir, false, true, on_progress)
}

pub fn install_remote_mod_with_options<F>(
    entry: &RemoteModEntry,
    mods_dir: &Path,
    keep_disabled: bool,
    finalize_index: bool,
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
    let agent = shared_http_agent();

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
        let enabled_path = mods_dir.join(&safe_name);
        let disabled_path = mods_dir.join(format!("{safe_name}.disabled"));
        if enabled_path.exists() {
            let _ = fs::remove_file(&enabled_path);
        }
        if disabled_path.exists() {
            let _ = fs::remove_file(&disabled_path);
        }
        let dest_path = if keep_disabled {
            &disabled_path
        } else {
            &enabled_path
        };
        fs::write(dest_path, &bytes)?;
        if finalize_index {
            let _ = write_mod_index(mods_dir)?;
        }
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
        let mut extracted_from_zip = false;
        if let Some(zip_repo_path) = entry.zip_repo_path.as_deref() {
            let zip_url = raw_github_url(zip_repo_path);
            on_progress(0.05, format!("Downloading {mod_id}.zip..."));
            match fetch_zip_bytes_with_progress(
                agent,
                &zip_url,
                MAX_MOD_TOTAL_BYTES as usize,
                entry.zip_size,
                |done, total| {
                    let pct = match total.filter(|&t| t > 0) {
                        Some(tot) => ((done as f32) / (tot as f32) * 0.88).clamp(0.05, 0.88),
                        None => 0.45,
                    };
                    let kb_done = done / 1024;
                    let msg = match total.filter(|&t| t > 0) {
                        Some(tot) => {
                            format!("Downloading {mod_id}.zip ({kb_done} / {} KB)...", tot / 1024)
                        }
                        None => format!("Downloading {mod_id}.zip ({kb_done} KB)..."),
                    };
                    on_progress(pct, msg);
                },
            )? {
                ZipFetchOutcome::Bytes(zip_bytes) => {
                    on_progress(0.92, format!("Extracting {mod_id}.zip..."));
                    extract_mod_zip_bytes_to_stage(
                        &zip_bytes,
                        entry.zip_sha256.as_deref(),
                        &entry.entry_script,
                        &stage,
                    )?;
                    extracted_from_zip = true;
                }
                ZipFetchOutcome::NotFoundFallback => {}
            }
        }

        if !extracted_from_zip {
            let total_files = entry.files.len();
            let mut parent_dirs: HashSet<std::path::PathBuf> = HashSet::new();
            for file in &entry.files {
                if !is_safe_mod_rel_path(&file.rel_path) || should_skip_repo_mod_path(&file.rel_path)
                {
                    bail!("blocked unsafe mod path `{}`", file.rel_path);
                }
                let mut out_path = stage.clone();
                for seg in file.rel_path.split('/') {
                    out_path.push(seg);
                }
                if let Some(parent) = out_path.parent() {
                    parent_dirs.insert(parent.to_path_buf());
                }
            }
            for dir in parent_dirs {
                fs::create_dir_all(&dir)?;
            }

            let workers = total_files.min(PARALLEL_DOWNLOAD_WORKERS).max(1);
            let cursor = AtomicUsize::new(0);
            let completed = AtomicUsize::new(0);
            let downloaded_total = AtomicU64::new(0);
            let cancelled = AtomicBool::new(false);
            let first_err: Mutex<Option<anyhow::Error>> = Mutex::new(None);
            let (prog_tx, prog_rx) = std::sync::mpsc::channel::<(f32, String)>();
            let files_ref = &entry.files;
            let stage_ref = &stage;
            let mod_id_ref = &mod_id;

            let cursor_ref = &cursor;
            let completed_ref = &completed;
            let downloaded_ref = &downloaded_total;
            let cancelled_ref = &cancelled;
            let err_ref = &first_err;

            std::thread::scope(|s| {
                for _ in 0..workers {
                    let prog_tx = prog_tx.clone();
                    s.spawn(move || loop {
                        if cancelled_ref.load(Ordering::Relaxed) {
                            break;
                        }
                        let idx = cursor_ref.fetch_add(1, Ordering::Relaxed);
                        if idx >= total_files {
                            break;
                        }
                        let file = &files_ref[idx];
                        let cur_bytes = downloaded_ref.load(Ordering::Relaxed);
                        if cur_bytes >= MAX_MOD_TOTAL_BYTES {
                            cancelled_ref.store(true, Ordering::Relaxed);
                            if let Ok(mut eg) = err_ref.lock() {
                                if eg.is_none() {
                                    *eg = Some(anyhow::anyhow!(
                                        "mod `{mod_id_ref}` exceeds 64 MB size limit"
                                    ));
                                }
                            }
                            break;
                        }
                        let remaining = MAX_MOD_TOTAL_BYTES.saturating_sub(cur_bytes) as usize;
                        match fetch_url_bytes(agent, &raw_github_url(&file.repo_path), remaining) {
                            Ok(bytes) => {
                                let new_tot = downloaded_ref
                                    .fetch_add(bytes.len() as u64, Ordering::Relaxed)
                                    .saturating_add(bytes.len() as u64);
                                if new_tot > MAX_MOD_TOTAL_BYTES {
                                    cancelled_ref.store(true, Ordering::Relaxed);
                                    if let Ok(mut eg) = err_ref.lock() {
                                        if eg.is_none() {
                                            *eg = Some(anyhow::anyhow!(
                                                "mod `{mod_id_ref}` exceeds 64 MB size limit"
                                            ));
                                        }
                                    }
                                    break;
                                }
                                let mut out_path = stage_ref.clone();
                                for seg in file.rel_path.split('/') {
                                    out_path.push(seg);
                                }
                                if let Err(e) = fs::write(&out_path, &bytes) {
                                    cancelled_ref.store(true, Ordering::Relaxed);
                                    if let Ok(mut eg) = err_ref.lock() {
                                        if eg.is_none() {
                                            *eg = Some(e.into());
                                        }
                                    }
                                    break;
                                }
                                let done_n = completed_ref.fetch_add(1, Ordering::Relaxed) + 1;
                                let pct = ((done_n as f32) / (total_files as f32)).min(0.98);
                                let _ = prog_tx.send((
                                    pct,
                                    format!(
                                        "Downloading {mod_id_ref}/{} ({done_n}/{total_files})...",
                                        file.rel_path
                                    ),
                                ));
                            }
                            Err(e) => {
                                cancelled_ref.store(true, Ordering::Relaxed);
                                if let Ok(mut eg) = err_ref.lock() {
                                    if eg.is_none() {
                                        *eg = Some(e);
                                    }
                                }
                                break;
                            }
                        }
                    });
                }
                drop(prog_tx);
                while let Ok((pct, msg)) = prog_rx.recv() {
                    on_progress(pct, msg);
                }
            });

            if let Some(err) = first_err.into_inner().unwrap_or(None) {
                return Err(err);
            }
        }

        let has_manifest = stage.join("mod.json").is_file();
        let has_entry = stage.join(&entry.entry_script).is_file();
        if !has_manifest && !has_entry {
            bail!(
                "downloaded mod `{mod_id}` is missing mod.json and {}",
                entry.entry_script
            );
        }

        if mod_id == "geiger_loot_ui_framework" {
            for legacy in ["dayr_loot_ui_framework", "dayr_loot_ui_framework.disabled"] {
                let legacy_path = mods_dir.join(legacy);
                if legacy_path.exists() {
                    let _ = fs::remove_dir_all(&legacy_path);
                }
            }
        }
        let disabled_dest = mods_dir.join(format!("{mod_id}.disabled"));
        if disabled_dest.exists() {
            let _ = fs::remove_dir_all(&disabled_dest);
        }
        let dest = mods_dir.join(&mod_id);
        if dest.exists() {
            fs::remove_dir_all(&dest)?;
        }
        let final_dest = if keep_disabled { &disabled_dest } else { &dest };
        copy_dir_filtered(&stage, final_dest)?;
        if finalize_index {
            if !keep_disabled {
                let _ = crate::bootstrap::precompile_mods_bytecode(mods_dir, None);
            }
            let _ = write_mod_index(mods_dir)?;
        }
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
                    "id": "geiger_loot_ui_framework",
                    "name": "Loot UI",
                    "version": "1.1.0",
                    "kind": "folder",
                    "entry": "init.lua",
                    "icon": "icon.png",
                    "dependencies": [],
                    "files": [
                        { "path": "icon.png", "repo_path": "mods/geiger_loot_ui_framework/icon.png", "size": 1000 },
                        { "path": "init.lua", "repo_path": "mods/geiger_loot_ui_framework/init.lua", "size": 2000 }
                    ]
                },
                {
                    "id": "relics_of_the_road",
                    "name": "Relics of the Road",
                    "version": "0.2.1",
                    "kind": "folder",
                    "entry": "init.lua",
                    "dependencies": [{ "id": "geiger_loot_ui_framework", "min_version": "1.0.0" }],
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
            vec!["geiger_loot_ui_framework", "relics_of_the_road"]
        );

        let mut already = HashSet::new();
        already.insert("geiger_loot_ui_framework".to_string());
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
            serde_json::json!({ "geiger_loot_ui_framework": ">=1.0.0" });
        let deps = parse_dependencies_value(Some(&map_val));
        assert_eq!(
            deps,
            vec![RemoteModDependency {
                id: "geiger_loot_ui_framework".to_string(),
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

    #[test]
    fn compact_catalog_omitting_repo_path_and_cached_catalog_work() {
        let compact = r#"{
            "schema": 1,
            "mods": [
                {
                    "id": "battle_ground",
                    "name": "Battle Ground",
                    "version": "1.0.0",
                    "files": [
                        { "path": "assets/battle_city.jpg", "size": 50000 },
                        { "path": "init.lua", "size": 1200 }
                    ]
                }
            ]
        }"#;
        let parsed = parse_catalog_json(compact).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].files[0].repo_path, "mods/battle_ground/assets/battle_city.jpg");
        assert_eq!(parsed[0].icon_rel_path.as_deref(), Some("assets/battle_city.jpg"));

        let tmp = std::env::temp_dir().join(format!("dayr_cat_cache_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("catalog_cache.json"), compact).unwrap();
        let cached = load_cached_catalog(&tmp).unwrap();
        assert_eq!(cached.mods.len(), 1);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn thumbnail_cache_key_changes_when_version_or_url_changes() {
        let k1 = thumbnail_cache_key("arsenal_9x39", "1.3.1", "https://example.com/as_val.png");
        let k2 = thumbnail_cache_key("arsenal_9x39", "1.4.0", "https://example.com/as_val_mod4.png");
        let k3 = thumbnail_cache_key("arsenal_9x39", "1.4.1", "https://example.com/as_val_mod4.png");
        assert_ne!(k1, k2);
        assert_ne!(k2, k3);
    }

    #[test]
    fn zip_package_metadata_and_archive_extractor_verify_sha256_and_filter_files() {
        use std::io::Write;

        let mut zip_buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut zip_buf));
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zw.start_file("ak50_m21/mod.json", opts).unwrap();
            zw.write_all(br#"{"id":"ak50_m21","name":"AK-50","version":"1.5.0"}"#)
                .unwrap();
            zw.start_file("ak50_m21/init.lua", opts).unwrap();
            zw.write_all(b"local ModAPI = ...\nreturn true\n").unwrap();
            zw.start_file("ak50_m21/assets/rifle.png", opts).unwrap();
            zw.write_all(b"\x89PNG\r\n\x1a\n").unwrap();
            zw.start_file("ak50_m21/art/source.blend", opts).unwrap();
            zw.write_all(b"SKIP_ME").unwrap();
            zw.finish().unwrap();
        }

        let digest = Sha256::digest(&zip_buf);
        let mut sha_hex = String::new();
        for b in digest {
            sha_hex.push_str(&format!("{b:02x}"));
        }

        let catalog_json = serde_json::json!({
            "schema": 1,
            "mods": [{
                "id": "ak50_m21",
                "name": "AK-50",
                "version": "1.5.0",
                "kind": "folder",
                "entry": "init.lua",
                "zip_path": "mod_packages/ak50_m21.zip",
                "zip_size": zip_buf.len(),
                "zip_sha256": sha_hex,
                "files": [
                    { "path": "mod.json", "size": 48 },
                    { "path": "init.lua", "size": 31 }
                ]
            }]
        })
        .to_string();

        let parsed = parse_catalog_json(&catalog_json).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0].zip_repo_path.as_deref(),
            Some("mod_packages/ak50_m21.zip")
        );
        assert_eq!(parsed[0].zip_size, Some(zip_buf.len() as u64));
        assert_eq!(parsed[0].zip_sha256.as_deref(), Some(sha_hex.as_str()));

        let stage = std::env::temp_dir().join(format!("dayr_zip_ext_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&stage);
        fs::create_dir_all(&stage).unwrap();

        // Wrong SHA-256 must fail before installing
        let bad_sha = "0".repeat(64);
        assert!(extract_mod_zip_bytes_to_stage(&zip_buf, Some(&bad_sha), "init.lua", &stage).is_err());

        // Valid SHA-256 extracts cleanly and strips art/*.blend
        extract_mod_zip_bytes_to_stage(&zip_buf, Some(&sha_hex), "init.lua", &stage).unwrap();
        assert!(stage.join("mod.json").is_file());
        assert!(stage.join("init.lua").is_file());
        assert!(stage.join("assets").join("rifle.png").is_file());
        assert!(!stage.join("art").exists());

        let _ = fs::remove_dir_all(&stage);

        // Verify every real generated mod_packages/*.zip referenced by mods/catalog.json!
        let ws_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let real_cat_path = ws_root.join("mods").join("catalog.json");
        if real_cat_path.is_file() {
            let real_raw = fs::read_to_string(&real_cat_path).unwrap();
            let entries = parse_catalog_json(&real_raw).unwrap();
            assert!(!entries.is_empty());
            for entry in &entries {
                if entry.kind == ModKind::FolderLua {
                    let zp = entry.zip_repo_path.as_deref().expect("missing zip_path");
                    let zip_bytes = fs::read(ws_root.join(zp)).expect("missing zip file on disk");
                    assert_eq!(entry.zip_size, Some(zip_bytes.len() as u64));
                    let s2 = std::env::temp_dir().join(format!(
                        "dayr_real_pkg_{}_{}",
                        entry.id,
                        std::process::id()
                    ));
                    let _ = fs::remove_dir_all(&s2);
                    fs::create_dir_all(&s2).unwrap();
                    extract_mod_zip_bytes_to_stage(
                        &zip_bytes,
                        entry.zip_sha256.as_deref(),
                        &entry.entry_script,
                        &s2,
                    )
                    .unwrap_or_else(|e| panic!("failed extracting {}: {e:#}", entry.id));
                    assert!(
                        s2.join("mod.json").is_file() || s2.join(&entry.entry_script).is_file()
                    );
                    let _ = fs::remove_dir_all(&s2);
                }
            }
        }
    }

    #[test]
    fn bulk_update_order_resolves_dependencies_skips_current_and_preserves_disabled() {
        let catalog_json = r#"{
            "schema": 1,
            "mods": [
                {
                    "id": "fw_core",
                    "name": "Framework Core",
                    "version": "1.2.0",
                    "kind": "folder",
                    "entry": "init.lua",
                    "files": [{ "path": "init.lua", "size": 100 }]
                },
                {
                    "id": "enabled_overhaul",
                    "name": "Enabled Overhaul",
                    "version": "1.1.0",
                    "kind": "folder",
                    "entry": "init.lua",
                    "dependencies": [{ "id": "fw_core", "min_version": "1.2.0" }],
                    "files": [{ "path": "init.lua", "size": 200 }]
                },
                {
                    "id": "disabled_standalone",
                    "name": "Disabled Standalone",
                    "version": "2.0.0",
                    "kind": "folder",
                    "entry": "init.lua",
                    "files": [{ "path": "init.lua", "size": 150 }]
                },
                {
                    "id": "already_latest",
                    "name": "Already Latest",
                    "version": "1.0.5",
                    "kind": "folder",
                    "entry": "init.lua",
                    "files": [{ "path": "init.lua", "size": 120 }]
                }
            ]
        }"#;
        let catalog = parse_catalog_json(catalog_json).unwrap();
        let installed = vec![
            ("already_latest".to_string(), "1.0.5".to_string(), true),
            ("disabled_standalone".to_string(), "1.5.0".to_string(), false),
            ("enabled_overhaul".to_string(), "1.0.0".to_string(), true),
        ];

        let plan = resolve_bulk_update_order(&installed, &catalog);
        let summary: Vec<(&str, bool)> = plan
            .iter()
            .map(|p| (p.entry.id.as_str(), p.keep_disabled))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("disabled_standalone", true),
                ("fw_core", false),
                ("enabled_overhaul", false),
            ]
        );
    }
}

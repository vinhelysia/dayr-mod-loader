#!/usr/bin/env python3
"""Generate mods/catalog.json and deterministic mod_packages/<id>.zip archives
for Geiger Launcher (PC) & Geiger Mod Loader (Android)."""

from __future__ import annotations

import hashlib
import io
import json
import re
import subprocess
import zipfile
from pathlib import Path
from typing import Any, Dict, List, Optional

REPO_OWNER = "vinhelysia"
REPO_NAME = "geiger-mod-loader"
REPO_BRANCH = "main"

SKIP_NAMES = {".DS_Store", "Thumbs.db", "__MACOSX", ".git", "__pycache__"}
ICON_CANDIDATES = ("icon.png", "thumbnail.png", "thumb.png", "icon.jpg", "thumbnail.jpg")
DETERMINISTIC_ZIP_TIME = (2026, 1, 1, 0, 0, 0)


def is_safe_rel_path(rel: str) -> bool:
    if not rel or rel.startswith("/") or rel.startswith("\\"):
        return False
    if ":" in rel or any(ord(c) < 32 for c in rel):
        return False
    parts = rel.replace("\\", "/").split("/")
    return all(part not in ("", ".", "..") for part in parts)


def should_skip_mod_rel(rel: str) -> bool:
    norm = rel.replace("\\", "/")
    parts = norm.split("/")
    for part in parts:
        if part in SKIP_NAMES or part.endswith(".disabled"):
            return True
    if parts and parts[0] == "art":
        return True
    lower = norm.lower()
    if lower.endswith((
        ".blend", ".blend1", ".zip", ".disabled", ".car",
        ".xapk", ".apk", ".dex", ".so", ".dll", ".lu", ".meta",
    )):
        return True
    return False


def resolve_icon(explicit: Optional[str], rel_files: List[str]) -> Optional[str]:
    file_set = set(rel_files)
    if explicit:
        norm = explicit.strip().replace("\\", "/")
        if is_safe_rel_path(norm) and norm in file_set:
            return norm

    for cand in ICON_CANDIDATES:
        if cand in file_set:
            return cand

    asset_imgs = sorted(
        f for f in rel_files
        if f.startswith("assets/")
        and f.lower().endswith((".png", ".jpg", ".jpeg"))
        and "_battle" not in Path(f).name.lower()
    )
    if asset_imgs:
        return asset_imgs[0]
    return None


def normalize_dependencies(raw: Any) -> List[Dict[str, str]]:
    out: List[Dict[str, str]] = []
    if isinstance(raw, list):
        for item in raw:
            if isinstance(item, str) and item.strip():
                out.append({"id": item.strip()})
            elif isinstance(item, dict):
                if item.get("optional") is True:
                    continue
                dep_id = str(item.get("id", "")).strip()
                if dep_id:
                    dep: Dict[str, str] = {"id": dep_id}
                    min_ver = item.get("min_version")
                    if isinstance(min_ver, str) and min_ver.strip():
                        dep["min_version"] = min_ver.strip()
                    out.append(dep)
    elif isinstance(raw, dict):
        for raw_id in sorted(raw.keys()):
            dep_id = str(raw_id).strip()
            if not dep_id:
                continue
            dep = {"id": dep_id}
            min_ver = raw[raw_id]
            if isinstance(min_ver, str) and min_ver.strip():
                dep["min_version"] = min_ver.strip()
            out.append(dep)
    return out


def sanitize_id(raw: str) -> str:
    return re.sub(r"[^A-Za-z0-9_-]", "_", raw.strip())


ALREADY_COMPRESSED_EXTS = (".png", ".jpg", ".jpeg", ".ogg", ".webp", ".mp3")


def build_deterministic_mod_zip(mod_id: str, mod_dir: Path, rel_files: List[str]) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, mode="w") as zf:
        for rel in sorted(rel_files):
            raw = (mod_dir / rel).read_bytes()
            already_comp = rel.lower().endswith(ALREADY_COMPRESSED_EXTS)
            ctype = zipfile.ZIP_STORED if already_comp else zipfile.ZIP_DEFLATED
            zi = zipfile.ZipInfo(filename=f"{mod_id}/{rel}", date_time=DETERMINISTIC_ZIP_TIME)
            zi.compress_type = ctype
            zi.create_system = 3
            zi.external_attr = 0o644 << 16
            if already_comp:
                zf.writestr(zi, raw, compress_type=zipfile.ZIP_STORED)
            else:
                zf.writestr(zi, raw, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    return buf.getvalue()


def write_if_changed(dest: Path, data: bytes) -> bool:
    if dest.is_file():
        existing = dest.read_bytes()
        if existing == data:
            return False
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)
    return True


def build_catalog(mods_dir: Path, packages_dir: Optional[Path] = None) -> Dict[str, Any]:
    entries: List[Dict[str, Any]] = []
    if not mods_dir.is_dir():
        return {"schema": 1, "repo": f"{REPO_OWNER}/{REPO_NAME}", "branch": REPO_BRANCH, "mods": []}

    repo_root = mods_dir.parent
    if packages_dir is None:
        packages_dir = repo_root / "mod_packages"
    packages_dir.mkdir(parents=True, exist_ok=True)

    tracked_mod_roots: Optional[set[str]] = None
    if (repo_root / ".git").exists():
        res = subprocess.run(
            ["git", "ls-files", "mods"],
            cwd=str(repo_root),
            capture_output=True,
            text=True,
        )
        if res.returncode == 0:
            tracked_mod_roots = set()
            for ln in res.stdout.splitlines():
                parts = ln.strip().replace("\\", "/").split("/")
                if len(parts) >= 2 and parts[0] == "mods":
                    tracked_mod_roots.add(parts[1])

    active_zip_names: set[str] = set()

    for child in sorted(mods_dir.iterdir(), key=lambda p: p.name):
        fname = child.name
        if fname in ("catalog.json", "mod_index.json", "README.md") or fname in SKIP_NAMES or fname.startswith("."):
            continue
        if tracked_mod_roots is not None and fname not in tracked_mod_roots:
            continue
        if fname.endswith(".disabled") or fname.endswith(".zip"):
            continue

        if child.is_dir():
            rel_files: List[str] = []
            file_items: List[Dict[str, Any]] = []
            total_bytes = 0
            for fp in sorted(child.rglob("*"), key=lambda p: p.as_posix()):
                if not fp.is_file():
                    continue
                rel = fp.relative_to(child).as_posix()
                if rel.startswith(".") or "/." in rel:
                    continue
                if not is_safe_rel_path(rel) or should_skip_mod_rel(rel):
                    continue
                sz = fp.stat().st_size
                rel_files.append(rel)
                file_items.append({
                    "path": rel,
                    "repo_path": f"mods/{fname}/{rel}",
                    "size": sz,
                })
                total_bytes += sz

            if not file_items:
                continue

            mod_json_path = child / "mod.json"
            meta: Dict[str, Any] = {}
            if mod_json_path.is_file():
                try:
                    loaded = json.loads(mod_json_path.read_text(encoding="utf-8-sig"))
                    if isinstance(loaded, dict):
                        meta = loaded
                except Exception:
                    meta = {}

            entry_script = str(meta.get("entry") or "init.lua").strip() or "init.lua"
            has_entry = (child / entry_script).is_file()
            if not mod_json_path.is_file() and not has_entry:
                continue

            mod_id = sanitize_id(str(meta.get("id") or fname)) or fname
            explicit_icon = meta.get("icon") or meta.get("thumbnail")
            icon_rel = resolve_icon(explicit_icon if isinstance(explicit_icon, str) else None, rel_files)

            zip_name = f"{mod_id}.zip"
            zip_rel_repo = f"mod_packages/{zip_name}"
            zip_bytes = build_deterministic_mod_zip(mod_id, child, rel_files)
            zip_sha256 = hashlib.sha256(zip_bytes).hexdigest()
            write_if_changed(packages_dir / zip_name, zip_bytes)
            active_zip_names.add(zip_name)

            entry_obj: Dict[str, Any] = {
                "id": mod_id,
                "name": str(meta.get("name") or mod_id),
                "version": str(meta.get("version") or "1.0"),
                "author": str(meta.get("author") or "Custom"),
                "description": str(meta.get("description") or ""),
                "kind": "folder",
                "entry": entry_script,
                "dependencies": normalize_dependencies(meta.get("dependencies")),
                "total_bytes": total_bytes,
                "zip_path": zip_rel_repo,
                "zip_size": len(zip_bytes),
                "zip_sha256": zip_sha256,
                "files": file_items,
            }
            game_ver = meta.get("game_version")
            if isinstance(game_ver, str) and game_ver.strip():
                entry_obj["game_version"] = game_ver.strip()
            if icon_rel:
                entry_obj["icon"] = icon_rel
            entries.append(entry_obj)

        elif child.is_file() and fname.endswith(".json"):
            sz = child.stat().st_size
            mod_id = fname[:-5]
            entries.append({
                "id": mod_id,
                "name": fname,
                "version": "-",
                "author": "JSON",
                "description": "Flat JSON item/recipe pack",
                "kind": "json",
                "entry": fname,
                "dependencies": [],
                "total_bytes": sz,
                "files": [
                    {
                        "path": fname,
                        "repo_path": f"mods/{fname}",
                        "size": sz,
                    }
                ],
            })

    for existing_zip in packages_dir.glob("*.zip"):
        if existing_zip.name not in active_zip_names:
            existing_zip.unlink(missing_ok=True)

    return {
        "schema": 1,
        "repo": f"{REPO_OWNER}/{REPO_NAME}",
        "branch": REPO_BRANCH,
        "mods": entries,
    }


def main() -> None:
    root = Path(__file__).resolve().parent.parent
    mods_dir = root / "mods"
    packages_dir = root / "mod_packages"
    catalog = build_catalog(mods_dir, packages_dir)
    out_path = mods_dir / "catalog.json"
    out_path.write_text(json.dumps(catalog, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    total_raw = sum(int(m.get("total_bytes", 0)) for m in catalog["mods"])
    total_zip = sum(int(m.get("zip_size", 0)) for m in catalog["mods"])
    print(
        f"Wrote {out_path} with {len(catalog['mods'])} mods "
        f"(raw={total_raw / 1048576:.2f} MB -> mod_packages={total_zip / 1048576:.2f} MB)."
    )


if __name__ == "__main__":
    main()

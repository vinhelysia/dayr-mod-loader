package com.rebase.dayrmodloader;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedInputStream;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

public final class GitHubModCatalog {
    public static final String GITHUB_REPO_OWNER = "vinhelysia";
    public static final String GITHUB_REPO_NAME = "dayr-mod-loader";
    public static final String GITHUB_REPO_BRANCH = "main";
    public static final String GITHUB_TREE_API =
            "https://api.github.com/repos/vinhelysia/dayr-mod-loader/git/trees/main?recursive=1";
    public static final String GITHUB_RAW_BASE =
            "https://raw.githubusercontent.com/vinhelysia/dayr-mod-loader/main/";
    public static final String GITHUB_CATALOG_URL =
            "https://raw.githubusercontent.com/vinhelysia/dayr-mod-loader/main/mods/catalog.json";

    public static final int MAX_MOD_FILES = 256;
    public static final long MAX_MOD_TOTAL_BYTES = 64L * 1024L * 1024L;
    public static final int MAX_THUMB_BYTES = 2 * 1024 * 1024;
    private static final int MAX_REDIRECTS = 5;

    private GitHubModCatalog() {}

    public interface ProgressCallback {
        void onProgress(int pct, String message);
    }

    public static final class RemoteFile {
        public final String relPath;
        public final String repoPath;
        public final long size;

        public RemoteFile(String relPath, String repoPath, long size) {
            this.relPath = relPath;
            this.repoPath = repoPath;
            this.size = size;
        }
    }

    public static final class RemoteMod {
        public final String id;
        public final String name;
        public final String version;
        public final String author;
        public final String gameVersion;
        public final String description;
        public final String entryScript;
        public final ModEntry.Kind kind;
        public final String iconRelPath;
        public final String iconUrl;
        public final List<RemoteFile> files;
        public final long totalBytes;
        public final List<String> dependencyIds;
        public final String githubUrl;

        public RemoteMod(
                String id,
                String name,
                String version,
                String author,
                String gameVersion,
                String description,
                String entryScript,
                ModEntry.Kind kind,
                String iconRelPath,
                String iconUrl,
                List<RemoteFile> files,
                long totalBytes,
                List<String> dependencyIds,
                String githubUrl) {
            this.id = id;
            this.name = name;
            this.version = version;
            this.author = author;
            this.gameVersion = gameVersion;
            this.description = description;
            this.entryScript = entryScript;
            this.kind = kind;
            this.iconRelPath = iconRelPath;
            this.iconUrl = iconUrl;
            this.files = files;
            this.totalBytes = totalBytes;
            this.dependencyIds = dependencyIds;
            this.githubUrl = githubUrl;
        }
    }

    public static final class CatalogResult {
        public final List<RemoteMod> mods;
        public final String sourceNote;

        public CatalogResult(List<RemoteMod> mods, String sourceNote) {
            this.mods = mods;
            this.sourceNote = sourceNote;
        }
    }

    public static String sanitizeId(String raw) {
        if (raw == null) return "";
        return raw.trim().replaceAll("[^A-Za-z0-9_\\-]", "_");
    }

    public static boolean shouldSkipRepoModPath(String rel) {
        if (rel == null || rel.isEmpty()) return true;
        String norm = rel.replace('\\', '/');
        String[] parts = norm.split("/");
        for (String p : parts) {
            if (".DS_Store".equals(p)
                    || "Thumbs.db".equals(p)
                    || "__MACOSX".equals(p)
                    || ".git".equals(p)
                    || "__pycache__".equals(p)
                    || p.endsWith(".disabled")) {
                return true;
            }
        }
        if (parts.length > 0 && "art".equals(parts[0])) {
            return true;
        }
        String lower = norm.toLowerCase(Locale.ROOT);
        return lower.endsWith(".blend")
                || lower.endsWith(".blend1")
                || lower.endsWith(".zip")
                || lower.endsWith(".disabled");
    }

    public static String encodeUrlPath(String path) {
        String clean = path.startsWith("/") ? path.substring(1) : path;
        String[] segments = clean.split("/");
        StringBuilder out = new StringBuilder(clean.length());
        for (int i = 0; i < segments.length; i++) {
            if (i > 0) out.append('/');
            byte[] bytes = segments[i].getBytes(StandardCharsets.UTF_8);
            for (byte b : bytes) {
                int ub = b & 0xFF;
                boolean ok = (ub >= 'A' && ub <= 'Z')
                        || (ub >= 'a' && ub <= 'z')
                        || (ub >= '0' && ub <= '9')
                        || ub == '-' || ub == '_' || ub == '.' || ub == '~';
                if (ok) {
                    out.append((char) ub);
                } else {
                    out.append(String.format(Locale.US, "%%%02X", ub));
                }
            }
        }
        return out.toString();
    }

    public static String rawGithubUrl(String repoPath) {
        return GITHUB_RAW_BASE + encodeUrlPath(repoPath);
    }

    public static String resolveIconFromFileList(String explicitIcon, List<String> relFiles) {
        Set<String> set = new HashSet<>(relFiles);
        if (explicitIcon != null && ModStore.isSafeRelativePath(explicitIcon)) {
            String norm = explicitIcon.trim().replace('\\', '/');
            if (set.contains(norm)) {
                return norm;
            }
        }
        String[] rootCandidates = {"icon.png", "thumbnail.png", "thumb.png", "icon.jpg", "thumbnail.jpg"};
        for (String cand : rootCandidates) {
            if (set.contains(cand)) {
                return cand;
            }
        }
        List<String> assetPngs = new ArrayList<>();
        for (String rel : relFiles) {
            if (!rel.startsWith("assets/")) continue;
            String lower = rel.toLowerCase(Locale.ROOT);
            int slash = lower.lastIndexOf('/');
            String fname = slash >= 0 ? lower.substring(slash + 1) : lower;
            if (lower.endsWith(".png") && !fname.contains("battle")) {
                assetPngs.add(rel);
            }
        }
        Collections.sort(assetPngs);
        return assetPngs.isEmpty() ? null : assetPngs.get(0);
    }

    private static List<String> parseDependencies(Object rawDeps) {
        List<String> deps = new ArrayList<>();
        if (rawDeps instanceof JSONArray) {
            JSONArray arr = (JSONArray) rawDeps;
            for (int i = 0; i < arr.length(); i++) {
                Object item = arr.opt(i);
                if (item instanceof String) {
                    String id = ((String) item).trim();
                    if (!id.isEmpty()) deps.add(id);
                } else if (item instanceof JSONObject) {
                    JSONObject obj = (JSONObject) item;
                    if (obj.optBoolean("optional", false)) continue;
                    String id = obj.optString("id", "").trim();
                    if (!id.isEmpty()) deps.add(id);
                }
            }
        } else if (rawDeps instanceof JSONObject) {
            JSONObject map = (JSONObject) rawDeps;
            java.util.Iterator<String> keys = map.keys();
            while (keys.hasNext()) {
                String id = keys.next().trim();
                if (!id.isEmpty()) deps.add(id);
            }
            Collections.sort(deps);
        }
        return deps;
    }

    public static CatalogResult fetchCatalog() throws IOException {
        IOException treeFailure = null;
        try {
            byte[] treeBytes = downloadBytes(
                    GITHUB_TREE_API,
                    4 * 1024 * 1024,
                    true);
            List<RemoteMod> mods = parseAndHydrateTree(new String(treeBytes, StandardCharsets.UTF_8));
            if (!mods.isEmpty()) {
                return new CatalogResult(
                        mods,
                        "github.com/" + GITHUB_REPO_OWNER + "/" + GITHUB_REPO_NAME + " (" + GITHUB_REPO_BRANCH + ")");
            }
        } catch (IOException e) {
            treeFailure = e;
        }

        try {
            byte[] catBytes = downloadBytes(GITHUB_CATALOG_URL, 4 * 1024 * 1024, false);
            List<RemoteMod> mods = parseCatalogJson(new String(catBytes, StandardCharsets.UTF_8));
            return new CatalogResult(mods, GITHUB_REPO_OWNER + "/" + GITHUB_REPO_NAME + " (catalog.json)");
        } catch (IOException fallbackErr) {
            if (treeFailure != null) {
                throw new IOException(treeFailure.getMessage() + "; fallback: " + fallbackErr.getMessage(), fallbackErr);
            }
            throw fallbackErr;
        }
    }

    private static List<RemoteMod> parseAndHydrateTree(String treeJson) throws IOException {
        try {
            JSONObject root = new JSONObject(treeJson);
            JSONArray tree = root.optJSONArray("tree");
            if (tree == null) {
                throw new IOException("GitHub tree missing `tree` array");
            }

            Map<String, List<RemoteFile>> folderMap = new TreeMap<>();
            List<RemoteFile> flatJsonFiles = new ArrayList<>();

            for (int i = 0; i < tree.length(); i++) {
                JSONObject item = tree.optJSONObject(i);
                if (item == null) continue;
                if (!"blob".equals(item.optString("type", ""))) continue;
                String path = item.optString("path", "");
                if (!path.startsWith("mods/")) continue;
                String afterMods = path.substring("mods/".length());
                if (afterMods.isEmpty()) continue;

                long size = Math.max(0L, item.optLong("size", 0L));
                int slash = afterMods.indexOf('/');
                if (slash > 0) {
                    String folderName = afterMods.substring(0, slash);
                    String relPath = afterMods.substring(slash + 1);
                    if (folderName.endsWith(".disabled")
                            || folderName.startsWith(".")
                            || !ModStore.isSafeRelativePath(relPath)
                            || shouldSkipRepoModPath(relPath)) {
                        continue;
                    }
                    List<RemoteFile> list = folderMap.get(folderName);
                    if (list == null) {
                        list = new ArrayList<>();
                        folderMap.put(folderName, list);
                    }
                    list.add(new RemoteFile(relPath, path, size));
                } else if (slash < 0) {
                    if ("catalog.json".equals(afterMods)
                            || "mod_index.json".equals(afterMods)
                            || "README.md".equals(afterMods)
                            || !afterMods.endsWith(".json")
                            || afterMods.endsWith(".disabled")) {
                        continue;
                    }
                    flatJsonFiles.add(new RemoteFile(afterMods, path, size));
                }
            }

            List<RemoteMod> out = new ArrayList<>();
            for (Map.Entry<String, List<RemoteFile>> entry : folderMap.entrySet()) {
                String folderName = entry.getKey();
                List<RemoteFile> files = entry.getValue();
                Collections.sort(files, Comparator.comparing(f -> f.relPath));

                RemoteFile modJsonFile = null;
                boolean hasInit = false;
                long totalBytes = 0L;
                List<String> relPaths = new ArrayList<>(files.size());
                for (RemoteFile f : files) {
                    totalBytes += f.size;
                    relPaths.add(f.relPath);
                    if ("mod.json".equals(f.relPath)) modJsonFile = f;
                    if ("init.lua".equals(f.relPath)) hasInit = true;
                }
                if (modJsonFile == null && !hasInit) continue;

                String id = sanitizeId(folderName);
                String name = id;
                String version = "1.0";
                String author = "Custom";
                String gameVersion = "";
                String description = "";
                String entryScript = "init.lua";
                String explicitIcon = null;
                List<String> deps = new ArrayList<>();

                if (modJsonFile != null) {
                    try {
                        byte[] rawMeta = downloadBytes(rawGithubUrl(modJsonFile.repoPath), 512 * 1024, false);
                        String txt = stripUtf8Bom(new String(rawMeta, StandardCharsets.UTF_8));
                        JSONObject meta = new JSONObject(txt);
                        String mid = sanitizeId(meta.optString("id", ""));
                        if (!mid.isEmpty()) id = mid;
                        String mn = meta.optString("name", "").trim();
                        if (!mn.isEmpty()) name = mn;
                        String mv = meta.optString("version", "").trim();
                        if (!mv.isEmpty()) version = mv;
                        String ma = meta.optString("author", "").trim();
                        if (!ma.isEmpty()) author = ma;
                        gameVersion = meta.optString("game_version", "").trim();
                        description = meta.optString("description", "").trim();
                        String me = meta.optString("entry", "").trim();
                        if (!me.isEmpty()) entryScript = me;
                        explicitIcon = meta.optString("icon", "").trim();
                        if (explicitIcon.isEmpty()) {
                            explicitIcon = meta.optString("thumbnail", "").trim();
                        }
                        deps = parseDependencies(meta.opt("dependencies"));
                    } catch (Exception ignored) {
                    }
                }

                String iconRel = resolveIconFromFileList(explicitIcon, relPaths);
                String iconUrl = null;
                if (iconRel != null) {
                    for (RemoteFile f : files) {
                        if (iconRel.equals(f.relPath)) {
                            iconUrl = rawGithubUrl(f.repoPath);
                            break;
                        }
                    }
                }
                String ghUrl = "https://github.com/" + GITHUB_REPO_OWNER + "/" + GITHUB_REPO_NAME
                        + "/tree/" + GITHUB_REPO_BRANCH + "/mods/" + encodeUrlPath(folderName);
                out.add(new RemoteMod(
                        id, name, version, author, gameVersion, description, entryScript,
                        ModEntry.Kind.FOLDER_LUA, iconRel, iconUrl, files, totalBytes, deps, ghUrl));
            }

            for (RemoteFile fj : flatJsonFiles) {
                String id = fj.relPath.substring(0, fj.relPath.length() - 5);
                String ghUrl = "https://github.com/" + GITHUB_REPO_OWNER + "/" + GITHUB_REPO_NAME
                        + "/blob/" + GITHUB_REPO_BRANCH + "/mods/" + encodeUrlPath(fj.relPath);
                out.add(new RemoteMod(
                        fj.relPath, fj.relPath, "-", "JSON", "",
                        "Flat JSON item/recipe pack", fj.relPath,
                        ModEntry.Kind.FLAT_JSON, null, null,
                        Collections.singletonList(fj), fj.size, Collections.emptyList(), ghUrl));
            }

            Collections.sort(out, (a, b) -> a.name.toLowerCase(Locale.ROOT).compareTo(b.name.toLowerCase(Locale.ROOT)));
            return out;
        } catch (IOException e) {
            throw e;
        } catch (Exception e) {
            throw new IOException("Failed to parse GitHub tree: " + e.getMessage(), e);
        }
    }

    public static List<RemoteMod> parseCatalogJson(String rawJson) throws IOException {
        try {
            JSONObject root = new JSONObject(stripUtf8Bom(rawJson));
            JSONArray modsArr = root.optJSONArray("mods");
            if (modsArr == null) {
                throw new IOException("catalog.json missing `mods` array");
            }
            List<RemoteMod> out = new ArrayList<>();
            for (int i = 0; i < modsArr.length(); i++) {
                JSONObject item = modsArr.optJSONObject(i);
                if (item == null) continue;
                String rawId = item.optString("id", "").trim();
                String id = sanitizeId(rawId);
                if (id.isEmpty()) continue;

                String kindStr = item.optString("kind", "folder");
                ModEntry.Kind kind = "json".equalsIgnoreCase(kindStr)
                        ? ModEntry.Kind.FLAT_JSON
                        : ModEntry.Kind.FOLDER_LUA;

                String name = item.optString("name", id);
                String version = item.optString("version", "1.0");
                String author = item.optString("author", "Custom");
                String gameVersion = item.optString("game_version", "").trim();
                String description = item.optString("description", "");
                String entryScript = item.optString("entry", kind == ModEntry.Kind.FLAT_JSON ? name : "init.lua");

                JSONArray filesArr = item.optJSONArray("files");
                if (filesArr == null) continue;
                List<RemoteFile> files = new ArrayList<>();
                List<String> relPaths = new ArrayList<>();
                long totalBytes = 0L;
                for (int j = 0; j < filesArr.length(); j++) {
                    JSONObject fObj = filesArr.optJSONObject(j);
                    if (fObj == null) continue;
                    String rel = fObj.optString("path", "").trim();
                    String repoPath = fObj.optString("repo_path", "").trim();
                    long sz = Math.max(0L, fObj.optLong("size", 0L));
                    if (!ModStore.isSafeRelativePath(rel)
                            || shouldSkipRepoModPath(rel)
                            || !repoPath.startsWith("mods/")
                            || !ModStore.isSafeRelativePath(repoPath)) {
                        continue;
                    }
                    files.add(new RemoteFile(rel, repoPath, sz));
                    relPaths.add(rel);
                    totalBytes += sz;
                }
                if (files.isEmpty()) continue;
                if (item.has("total_bytes")) {
                    totalBytes = Math.max(totalBytes, item.optLong("total_bytes", totalBytes));
                }

                String explicitIcon = item.optString("icon", "").trim();
                if (explicitIcon.isEmpty()) explicitIcon = item.optString("thumbnail", "").trim();
                String iconRel = kind == ModEntry.Kind.FOLDER_LUA
                        ? resolveIconFromFileList(explicitIcon, relPaths)
                        : null;
                String iconUrl = null;
                if (iconRel != null) {
                    for (RemoteFile f : files) {
                        if (iconRel.equals(f.relPath)) {
                            iconUrl = rawGithubUrl(f.repoPath);
                            break;
                        }
                    }
                }

                List<String> deps = parseDependencies(item.opt("dependencies"));
                String effectiveId = (kind == ModEntry.Kind.FLAT_JSON && !entryScript.isEmpty())
                        ? entryScript
                        : id;
                String ghUrl = "https://github.com/" + GITHUB_REPO_OWNER + "/" + GITHUB_REPO_NAME
                        + (kind == ModEntry.Kind.FOLDER_LUA
                                ? "/tree/" + GITHUB_REPO_BRANCH + "/mods/" + encodeUrlPath(id)
                                : "/blob/" + GITHUB_REPO_BRANCH + "/mods/" + encodeUrlPath(entryScript));
                out.add(new RemoteMod(
                        effectiveId, name, version, author, gameVersion, description, entryScript,
                        kind, iconRel, iconUrl, files, totalBytes, deps, ghUrl));
            }
            Collections.sort(out, (a, b) -> a.name.toLowerCase(Locale.ROOT).compareTo(b.name.toLowerCase(Locale.ROOT)));
            return out;
        } catch (IOException e) {
            throw e;
        } catch (Exception e) {
            throw new IOException("Invalid catalog.json: " + e.getMessage(), e);
        }
    }

    public static List<RemoteMod> resolveInstallOrder(
            RemoteMod target,
            List<RemoteMod> catalog,
            Set<String> installedIds) {
        Map<String, RemoteMod> byId = new HashMap<>();
        for (RemoteMod m : catalog) {
            byId.put(m.id, m);
        }
        Set<String> visited = new HashSet<>();
        List<RemoteMod> order = new ArrayList<>();
        resolveDfs(target, true, byId, installedIds, visited, order);
        return order;
    }

    private static void resolveDfs(
            RemoteMod mod,
            boolean isRoot,
            Map<String, RemoteMod> byId,
            Set<String> installedIds,
            Set<String> visited,
            List<RemoteMod> order) {
        if (!visited.add(mod.id)) return;
        for (String depId : mod.dependencyIds) {
            if (installedIds.contains(depId)) continue;
            RemoteMod dep = byId.get(depId);
            if (dep != null) {
                resolveDfs(dep, false, byId, installedIds, visited, order);
            }
        }
        if (isRoot || !installedIds.contains(mod.id)) {
            order.add(mod);
        }
    }

    public static String downloadAndInstallMod(
            RemoteMod mod,
            ModStore modStore,
            File cacheDir,
            ProgressCallback cb) throws IOException {
        if (mod.files.isEmpty()) {
            throw new IOException("Mod `" + mod.id + "` has no files to download");
        }
        if (mod.files.size() > MAX_MOD_FILES) {
            throw new IOException("Mod `" + mod.id + "` exceeds file count limit");
        }

        if (mod.kind == ModEntry.Kind.FLAT_JSON) {
            RemoteFile f = mod.files.get(0);
            if (!ModStore.isSafeRelativePath(f.relPath)) {
                throw new IOException("Unsafe file path: " + f.relPath);
            }
            if (cb != null) cb.onProgress(35, f.relPath);
            byte[] data = downloadBytes(rawGithubUrl(f.repoPath), (int) MAX_MOD_TOTAL_BYTES, false);
            try (ByteArrayInputStream bais = new ByteArrayInputStream(data)) {
                String installed = modStore.importModStream(f.relPath, bais);
                if (cb != null) cb.onProgress(100, installed);
                return installed;
            }
        }

        String modId = sanitizeId(mod.id);
        if (modId.isEmpty()) {
            throw new IOException("Invalid mod ID");
        }

        File stage = new File(cacheDir, "gh_mod_" + modId + "_" + System.currentTimeMillis());
        if (!stage.mkdirs()) {
            throw new IOException("Failed to create temp staging folder");
        }
        try {
            long downloadedTotal = 0L;
            int totalFiles = mod.files.size();
            for (int i = 0; i < totalFiles; i++) {
                RemoteFile f = mod.files.get(i);
                if (!ModStore.isSafeRelativePath(f.relPath) || shouldSkipRepoModPath(f.relPath)) {
                    throw new IOException("Blocked unsafe path: " + f.relPath);
                }
                if (cb != null) {
                    int pct = Math.min(95, (i * 100) / Math.max(1, totalFiles));
                    cb.onProgress(pct, modId + "/" + f.relPath);
                }
                long remaining = MAX_MOD_TOTAL_BYTES - downloadedTotal;
                if (remaining <= 0) {
                    throw new IOException("Mod exceeds 64 MB size limit");
                }
                byte[] bytes = downloadBytes(rawGithubUrl(f.repoPath), (int) Math.min(remaining, Integer.MAX_VALUE), false);
                downloadedTotal += bytes.length;
                if (downloadedTotal > MAX_MOD_TOTAL_BYTES) {
                    throw new IOException("Mod exceeds 64 MB size limit");
                }

                File out = new File(stage, f.relPath.replace('/', File.separatorChar));
                String stageCanon = stage.getCanonicalPath() + File.separator;
                if (!out.getCanonicalPath().startsWith(stageCanon)) {
                    throw new IOException("Blocked path traversal: " + f.relPath);
                }
                File parent = out.getParentFile();
                if (parent != null && !parent.exists() && !parent.mkdirs()) {
                    throw new IOException("Failed to create directory: " + parent.getAbsolutePath());
                }
                try (FileOutputStream fos = new FileOutputStream(out)) {
                    fos.write(bytes);
                }
            }
            String installed = modStore.installFolderFromDir(modId, stage);
            if (cb != null) cb.onProgress(100, installed);
            return installed;
        } finally {
            deleteRecursively(stage);
        }
    }

    public static Bitmap loadThumbnail(Context ctx, String cacheKey, String iconUrl, int targetPx) {
        if (iconUrl == null || !iconUrl.startsWith("https://")) {
            return null;
        }
        File cacheDir = new File(ctx.getCacheDir(), "mod_thumbs");
        String safeKey = sanitizeId(cacheKey);
        File cacheFile = safeKey.isEmpty() ? null : new File(cacheDir, safeKey + ".bin");

        byte[] bytes = null;
        if (cacheFile != null && cacheFile.isFile() && cacheFile.length() > 8 && cacheFile.length() <= MAX_THUMB_BYTES) {
            bytes = readFileBytes(cacheFile);
            if (!isValidImageBytes(bytes)) {
                bytes = null;
            }
        }
        if (bytes == null) {
            try {
                bytes = downloadBytes(iconUrl, MAX_THUMB_BYTES, false);
                if (!isValidImageBytes(bytes)) {
                    return null;
                }
                if (cacheFile != null && (cacheDir.exists() || cacheDir.mkdirs())) {
                    try (FileOutputStream fos = new FileOutputStream(cacheFile)) {
                        fos.write(bytes);
                    } catch (IOException ignored) {
                    }
                }
            } catch (IOException e) {
                return null;
            }
        }
        return decodeSampledBitmapFromBytes(bytes, targetPx);
    }

    public static Bitmap decodeLocalThumbnail(String filePath, int targetPx) {
        if (filePath == null || filePath.isEmpty()) return null;
        File f = new File(filePath);
        if (!f.isFile() || f.length() > MAX_THUMB_BYTES * 2L) return null;
        byte[] bytes = readFileBytes(f);
        if (bytes == null) return null;
        return decodeSampledBitmapFromBytes(bytes, targetPx);
    }

    private static Bitmap decodeSampledBitmapFromBytes(byte[] bytes, int targetPx) {
        if (bytes == null || bytes.length == 0) return null;
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, bounds);
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null;

        int sample = 1;
        int req = Math.max(32, targetPx);
        while ((bounds.outWidth / (sample * 2)) >= req && (bounds.outHeight / (sample * 2)) >= req) {
            sample *= 2;
        }
        BitmapFactory.Options opts = new BitmapFactory.Options();
        opts.inSampleSize = sample;
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.length, opts);
    }

    private static boolean isValidImageBytes(byte[] b) {
        if (b == null || b.length < 8) return false;
        boolean png = (b[0] & 0xFF) == 0x89 && b[1] == 0x50 && b[2] == 0x4E && b[3] == 0x47;
        boolean jpg = (b[0] & 0xFF) == 0xFF && (b[1] & 0xFF) == 0xD8 && (b[2] & 0xFF) == 0xFF;
        return png || jpg;
    }

    private static byte[] downloadBytes(String startUrl, int maxBytes, boolean githubApiHeaders) throws IOException {
        HttpURLConnection conn = openFollowingHttpsRedirects(startUrl, githubApiHeaders);
        try {
            long contentLength = conn.getContentLengthLong();
            if (contentLength > maxBytes) {
                throw new IOException("Response exceeds " + maxBytes + " byte limit");
            }
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            try (InputStream is = new BufferedInputStream(conn.getInputStream())) {
                byte[] buf = new byte[16_384];
                int n;
                while ((n = is.read(buf)) >= 0) {
                    if (n == 0) continue;
                    if (bos.size() + n > maxBytes) {
                        throw new IOException("Download exceeded " + maxBytes + " byte limit");
                    }
                    bos.write(buf, 0, n);
                }
            }
            return bos.toByteArray();
        } finally {
            conn.disconnect();
        }
    }

    private static HttpURLConnection openFollowingHttpsRedirects(String startUrl, boolean githubApiHeaders) throws IOException {
        String currentUrl = startUrl;
        for (int hop = 0; hop <= MAX_REDIRECTS; hop++) {
            if (!currentUrl.startsWith("https://")) {
                throw new IOException("Refusing non-HTTPS URL: " + currentUrl);
            }
            URL url = new URL(currentUrl);
            HttpURLConnection conn = (HttpURLConnection) url.openConnection();
            conn.setInstanceFollowRedirects(false);
            conn.setRequestMethod("GET");
            conn.setConnectTimeout(12_000);
            conn.setReadTimeout(20_000);
            conn.setRequestProperty("User-Agent", "DayRModManager");
            if (githubApiHeaders) {
                conn.setRequestProperty("Accept", "application/vnd.github+json");
                conn.setRequestProperty("X-GitHub-Api-Version", "2022-11-28");
            }

            int code = conn.getResponseCode();
            if (code == HttpURLConnection.HTTP_MOVED_PERM
                    || code == HttpURLConnection.HTTP_MOVED_TEMP
                    || code == HttpURLConnection.HTTP_SEE_OTHER
                    || code == 307
                    || code == 308) {
                String loc = conn.getHeaderField("Location");
                conn.disconnect();
                if (loc == null || loc.trim().isEmpty()) {
                    throw new IOException("Redirect without Location header");
                }
                currentUrl = new URL(url, loc.trim()).toString();
                continue;
            }
            if (code == 403 || code == 429) {
                conn.disconnect();
                throw new IOException("GitHub API rate limit reached");
            }
            if (code < 200 || code >= 300) {
                conn.disconnect();
                throw new IOException("GitHub HTTP " + code);
            }
            return conn;
        }
        throw new IOException("Too many HTTP redirects");
    }

    private static String stripUtf8Bom(String s) {
        if (s != null && !s.isEmpty() && s.charAt(0) == '\uFEFF') {
            return s.substring(1);
        }
        return s;
    }

    private static byte[] readFileBytes(File f) {
        try (FileInputStream fis = new FileInputStream(f)) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = fis.read(buf)) > 0) {
                bos.write(buf, 0, n);
            }
            return bos.toByteArray();
        } catch (IOException e) {
            return null;
        }
    }

    private static void deleteRecursively(File f) {
        if (f == null || !f.exists()) return;
        if (f.isDirectory()) {
            File[] list = f.listFiles();
            if (list != null) {
                for (File c : list) deleteRecursively(c);
            }
        }
        //noinspection ResultOfMethodCallIgnored
        f.delete();
    }
}

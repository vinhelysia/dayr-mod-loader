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
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

public final class GitHubModCatalog {
    public static final String GITHUB_REPO_OWNER = "vinhelysia";
    public static final String GITHUB_REPO_NAME = "geiger-mod-loader";
    public static final String GITHUB_REPO_BRANCH = "main";
    public static final String GITHUB_TREE_API =
            "https://api.github.com/repos/vinhelysia/geiger-mod-loader/git/trees/main?recursive=1";
    public static final String GITHUB_RAW_BASE =
            "https://raw.githubusercontent.com/vinhelysia/geiger-mod-loader/main/";
    public static final String GITHUB_CATALOG_URL =
            "https://raw.githubusercontent.com/vinhelysia/geiger-mod-loader/main/mods/catalog.json";

    public static final int MAX_MOD_FILES = 512;
    public static final long MAX_MOD_TOTAL_BYTES = 64L * 1024L * 1024L;
    public static final int MAX_THUMB_BYTES = 2 * 1024 * 1024;
    private static final int MAX_REDIRECTS = 5;
    private static final int PARALLEL_WORKERS = 6;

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
        public final String zipRepoPath;
        public final long zipSize;
        public final String zipSha256;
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
            this(
                    id, name, version, author, gameVersion, description, entryScript,
                    kind, iconRelPath, iconUrl, files, totalBytes,
                    null, 0L, null, dependencyIds, githubUrl);
        }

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
                String zipRepoPath,
                long zipSize,
                String zipSha256,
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
            this.zipRepoPath = zipRepoPath;
            this.zipSize = zipSize;
            this.zipSha256 = zipSha256;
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
                || lower.endsWith(".disabled")
                || lower.endsWith(".lu")
                || lower.endsWith(".meta");
    }

    public static boolean isSafeZipRepoPath(String zp) {
        if (zp == null) return false;
        String trimmed = zp.trim();
        return (trimmed.startsWith("mod_packages/") || trimmed.startsWith("mods/"))
                && trimmed.toLowerCase(Locale.ROOT).endsWith(".zip")
                && ModStore.isSafeRelativePath(trimmed);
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
        List<String> assetImgs = new ArrayList<>();
        for (String rel : relFiles) {
            if (!rel.startsWith("assets/")) continue;
            String lower = rel.toLowerCase(Locale.ROOT);
            int slash = lower.lastIndexOf('/');
            String fname = slash >= 0 ? lower.substring(slash + 1) : lower;
            boolean isImg = lower.endsWith(".png") || lower.endsWith(".jpg") || lower.endsWith(".jpeg");
            if (isImg && !fname.contains("_battle")) {
                assetImgs.add(rel);
            }
        }
        Collections.sort(assetImgs);
        return assetImgs.isEmpty() ? null : assetImgs.get(0);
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

    public static String thumbnailCacheKey(String modId, String version, String iconUrl) {
        String clean = sanitizeId(modId);
        String ver = version != null ? version : "";
        String url = iconUrl != null ? iconUrl : "";
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            md.update(ver.getBytes(StandardCharsets.UTF_8));
            md.update((byte) '|');
            md.update(url.getBytes(StandardCharsets.UTF_8));
            byte[] dig = md.digest();
            StringBuilder hex = new StringBuilder(12);
            for (int i = 0; i < 6 && i < dig.length; i++) {
                hex.append(String.format(Locale.US, "%02x", dig[i] & 0xFF));
            }
            return clean.isEmpty() ? hex.toString() : (clean + "_" + hex);
        } catch (Exception e) {
            return clean.isEmpty() ? "thumb" : clean;
        }
    }

    public static CatalogResult loadCachedCatalog(File cacheDir) {
        if (cacheDir == null) return null;
        File cf = new File(cacheDir, "catalog_cache.json");
        if (!cf.isFile() || cf.length() == 0 || cf.length() > 8L * 1024L * 1024L) {
            return null;
        }
        byte[] raw = readFileBytes(cf);
        if (raw == null) return null;
        try {
            List<RemoteMod> mods = parseCatalogJson(new String(raw, StandardCharsets.UTF_8));
            if (mods.isEmpty()) return null;
            return new CatalogResult(
                    mods,
                    "Geiger Mod Catalog (cached, refreshing...)");
        } catch (Exception e) {
            return null;
        }
    }

    public static CatalogResult fetchCatalog() throws IOException {
        return fetchCatalog(null);
    }

    public static CatalogResult fetchCatalog(File cacheDir) throws IOException {
        IOException catalogFailure = null;
        try {
            CatalogResult primary = fetchCatalogPrimaryRaw(cacheDir);
            if (primary != null && !primary.mods.isEmpty()) {
                return primary;
            }
        } catch (IOException e) {
            catalogFailure = e;
        }

        try {
            byte[] treeBytes = downloadBytes(
                    GITHUB_TREE_API,
                    8 * 1024 * 1024,
                    true);
            List<RemoteMod> mods = parseAndHydrateTree(new String(treeBytes, StandardCharsets.UTF_8));
            return new CatalogResult(
                    mods,
                    "Geiger Mod Catalog (live)");
        } catch (IOException treeErr) {
            CatalogResult stale = loadCachedCatalog(cacheDir);
            if (stale != null) {
                return new CatalogResult(
                        stale.mods,
                        "Geiger Mod Catalog (offline cache)");
            }
            if (catalogFailure != null) {
                throw new IOException(catalogFailure.getMessage() + "; tree fallback: " + treeErr.getMessage(), treeErr);
            }
            throw treeErr;
        }
    }

    private static CatalogResult fetchCatalogPrimaryRaw(File cacheDir) throws IOException {
        File cacheJsonFile = cacheDir != null ? new File(cacheDir, "catalog_cache.json") : null;
        File cacheEtagFile = cacheDir != null ? new File(cacheDir, "catalog_etag.txt") : null;

        String prevEtag = null;
        if (cacheJsonFile != null && cacheJsonFile.isFile() && cacheEtagFile != null && cacheEtagFile.isFile()) {
            byte[] eb = readFileBytes(cacheEtagFile);
            if (eb != null) {
                String s = new String(eb, StandardCharsets.UTF_8).trim();
                if (!s.isEmpty()) prevEtag = s;
            }
        }

        HttpURLConnection conn = openFollowingHttpsRedirectsWithEtag(GITHUB_CATALOG_URL, false, prevEtag);
        try {
            int code = conn.getResponseCode();
            if (code == HttpURLConnection.HTTP_NOT_MODIFIED && cacheJsonFile != null && cacheJsonFile.isFile()) {
                byte[] cached = readFileBytes(cacheJsonFile);
                if (cached != null) {
                    List<RemoteMod> mods = parseCatalogJson(new String(cached, StandardCharsets.UTF_8));
                    return new CatalogResult(mods, "Geiger Mod Catalog (catalog.json)");
                }
            }
            String newEtag = conn.getHeaderField("ETag");
            int maxBytes = 8 * 1024 * 1024;
            long contentLength = conn.getContentLengthLong();
            if (contentLength > maxBytes) {
                throw new IOException("catalog.json exceeds " + maxBytes + " byte limit");
            }
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            try (InputStream is = new BufferedInputStream(conn.getInputStream())) {
                byte[] buf = new byte[16_384];
                int n;
                while ((n = is.read(buf)) >= 0) {
                    if (n == 0) continue;
                    if (bos.size() + n > maxBytes) {
                        throw new IOException("catalog.json exceeded " + maxBytes + " byte limit");
                    }
                    bos.write(buf, 0, n);
                }
            }
            byte[] catBytes = bos.toByteArray();
            List<RemoteMod> mods = parseCatalogJson(new String(catBytes, StandardCharsets.UTF_8));
            if (cacheDir != null && (cacheDir.exists() || cacheDir.mkdirs())) {
                if (cacheJsonFile != null) {
                    try (FileOutputStream fos = new FileOutputStream(cacheJsonFile)) {
                        fos.write(catBytes);
                    } catch (IOException ignored) {
                    }
                }
                if (cacheEtagFile != null && newEtag != null && !newEtag.trim().isEmpty()) {
                    try (FileOutputStream fos = new FileOutputStream(cacheEtagFile)) {
                        fos.write(newEtag.trim().getBytes(StandardCharsets.UTF_8));
                    } catch (IOException ignored) {
                    }
                }
            }
            return new CatalogResult(mods, "Geiger Mod Catalog (catalog.json)");
        } finally {
            conn.disconnect();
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
            Map<String, RemoteFile> zipPackages = new HashMap<>();

            for (int i = 0; i < tree.length(); i++) {
                JSONObject item = tree.optJSONObject(i);
                if (item == null) continue;
                if (!"blob".equals(item.optString("type", ""))) continue;
                String path = item.optString("path", "");
                long size = Math.max(0L, item.optLong("size", 0L));
                if (path.startsWith("mod_packages/")) {
                    String afterPkg = path.substring("mod_packages/".length());
                    if (!afterPkg.contains("/")
                            && afterPkg.toLowerCase(Locale.ROOT).endsWith(".zip")
                            && ModStore.isSafeRelativePath(path)) {
                        String stem = afterPkg.substring(0, afterPkg.length() - 4);
                        if (!stem.isEmpty()) {
                            zipPackages.put(stem, new RemoteFile(afterPkg, path, size));
                        }
                    }
                    continue;
                }
                if (!path.startsWith("mods/")) continue;
                String afterMods = path.substring("mods/".length());
                if (afterMods.isEmpty()) continue;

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

            List<RemoteMod> out = Collections.synchronizedList(new ArrayList<>());
            int workers = Math.max(1, Math.min(PARALLEL_WORKERS, folderMap.size()));
            ExecutorService pool = Executors.newFixedThreadPool(workers);
            try {
                List<Callable<Void>> tasks = new ArrayList<>();
                for (Map.Entry<String, List<RemoteFile>> entry : folderMap.entrySet()) {
                    final String folderName = entry.getKey();
                    final List<RemoteFile> files = entry.getValue();
                    tasks.add(() -> {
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
                        if (modJsonFile == null && !hasInit) return null;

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
                        RemoteFile pkgZip = zipPackages.get(folderName);
                        if (pkgZip == null) {
                            pkgZip = zipPackages.get(id);
                        }
                        out.add(new RemoteMod(
                                id, name, version, author, gameVersion, description, entryScript,
                                ModEntry.Kind.FOLDER_LUA, iconRel, iconUrl, files, totalBytes,
                                pkgZip != null ? pkgZip.repoPath : null,
                                pkgZip != null ? pkgZip.size : 0L,
                                null,
                                deps, ghUrl));
                        return null;
                    });
                }
                List<Future<Void>> futures = pool.invokeAll(tasks);
                for (Future<Void> fut : futures) {
                    fut.get();
                }
            } finally {
                pool.shutdownNow();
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
                    if (repoPath.isEmpty() && !rel.isEmpty()) {
                        repoPath = kind == ModEntry.Kind.FLAT_JSON
                                ? ("mods/" + rel)
                                : ("mods/" + id + "/" + rel);
                    }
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
                String rawZipPath = item.optString("zip_path", "").trim();
                String zipRepoPath = isSafeZipRepoPath(rawZipPath) ? rawZipPath : null;
                long zipSize = Math.max(0L, item.optLong("zip_size", 0L));
                String rawSha = item.optString("zip_sha256", "").trim();
                String zipSha256 = (rawSha.length() == 64 && rawSha.matches("^[0-9a-fA-F]{64}$"))
                        ? rawSha.toLowerCase(Locale.ROOT)
                        : null;

                String effectiveId = (kind == ModEntry.Kind.FLAT_JSON && !entryScript.isEmpty())
                        ? entryScript
                        : id;
                String ghUrl = "https://github.com/" + GITHUB_REPO_OWNER + "/" + GITHUB_REPO_NAME
                        + (kind == ModEntry.Kind.FOLDER_LUA
                                ? "/tree/" + GITHUB_REPO_BRANCH + "/mods/" + encodeUrlPath(id)
                                : "/blob/" + GITHUB_REPO_BRANCH + "/mods/" + encodeUrlPath(entryScript));
                out.add(new RemoteMod(
                        effectiveId, name, version, author, gameVersion, description, entryScript,
                        kind, iconRel, iconUrl, files, totalBytes,
                        zipRepoPath, zipSize, zipSha256, deps, ghUrl));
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

    public static final class BulkUpdateItem {
        public final RemoteMod mod;
        public final boolean keepDisabled;

        public BulkUpdateItem(RemoteMod mod, boolean keepDisabled) {
            this.mod = mod;
            this.keepDisabled = keepDisabled;
        }
    }

    public static List<BulkUpdateItem> resolveBulkUpdateOrder(
            List<ModEntry> installedMods,
            List<RemoteMod> catalog) {
        if (installedMods == null || installedMods.isEmpty() || catalog == null || catalog.isEmpty()) {
            return Collections.emptyList();
        }
        Map<String, ModEntry> installedById = new HashMap<>();
        for (ModEntry m : installedMods) {
            if (!installedById.containsKey(m.id)) {
                installedById.put(m.id, m);
            }
        }
        if (installedById.containsKey("dayr_loot_ui_framework")
                && !installedById.containsKey("geiger_loot_ui_framework")) {
            installedById.put("geiger_loot_ui_framework", installedById.get("dayr_loot_ui_framework"));
        }
        Map<String, RemoteMod> byId = new HashMap<>();
        for (RemoteMod r : catalog) {
            byId.put(r.id, r);
        }

        List<RemoteMod> outdatedRoots = new ArrayList<>();
        Set<String> seenRootIds = new HashSet<>();
        Set<String> enabledRoots = new HashSet<>();
        for (ModEntry inst : installedMods) {
            String lookupId = ("dayr_loot_ui_framework".equals(inst.id)
                    && byId.containsKey("geiger_loot_ui_framework")
                    && !byId.containsKey("dayr_loot_ui_framework"))
                    ? "geiger_loot_ui_framework"
                    : inst.id;
            if (!seenRootIds.add(lookupId)) continue;
            RemoteMod r = byId.get(lookupId);
            if (r != null && AppUpdater.isVersionNewer(r.version, inst.version)) {
                outdatedRoots.add(r);
                if (inst.enabled) {
                    enabledRoots.add(lookupId);
                }
            }
        }
        if (outdatedRoots.isEmpty()) {
            return Collections.emptyList();
        }

        Set<String> neededByEnabled = new HashSet<>();
        Set<String> enabledWalked = new HashSet<>();
        for (RemoteMod root : outdatedRoots) {
            if (enabledRoots.contains(root.id)) {
                collectEnabledDeps(root, byId, enabledWalked, neededByEnabled);
            }
        }

        Set<String> visited = new HashSet<>();
        List<BulkUpdateItem> order = new ArrayList<>();
        for (RemoteMod root : outdatedRoots) {
            resolveBulkDfs(root, byId, installedById, neededByEnabled, visited, order);
        }
        return order;
    }

    private static void collectEnabledDeps(
            RemoteMod mod,
            Map<String, RemoteMod> byId,
            Set<String> walked,
            Set<String> neededByEnabled) {
        if (!walked.add(mod.id)) return;
        for (String depId : mod.dependencyIds) {
            neededByEnabled.add(depId);
            RemoteMod dep = byId.get(depId);
            if (dep != null) {
                collectEnabledDeps(dep, byId, walked, neededByEnabled);
            }
        }
    }

    private static void resolveBulkDfs(
            RemoteMod mod,
            Map<String, RemoteMod> byId,
            Map<String, ModEntry> installedById,
            Set<String> neededByEnabled,
            Set<String> visited,
            List<BulkUpdateItem> order) {
        if (!visited.add(mod.id)) return;
        for (String depId : mod.dependencyIds) {
            RemoteMod dep = byId.get(depId);
            if (dep == null) continue;
            ModEntry curDep = installedById.get(depId);
            if (curDep == null || AppUpdater.isVersionNewer(dep.version, curDep.version)) {
                resolveBulkDfs(dep, byId, installedById, neededByEnabled, visited, order);
            }
        }
        ModEntry inst = installedById.get(mod.id);
        boolean keepDisabled = inst != null && !inst.enabled && !neededByEnabled.contains(mod.id);
        order.add(new BulkUpdateItem(mod, keepDisabled));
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
            if (mod.zipRepoPath != null && !mod.zipRepoPath.isEmpty()) {
                File tmpZip = new File(cacheDir, "gh_pkg_" + modId + "_" + System.currentTimeMillis() + ".zip");
                try {
                    boolean zipDownloaded = downloadZipWithProgress(
                            rawGithubUrl(mod.zipRepoPath),
                            mod.zipSize,
                            mod.zipSha256,
                            modId,
                            tmpZip,
                            cb);
                    if (zipDownloaded) {
                        if (cb != null) cb.onProgress(92, modId + ".zip · extracting...");
                        File extractedRoot = extractModZipToDir(tmpZip, stage, mod.entryScript);
                        String installed = modStore.installFolderFromDir(modId, extractedRoot);
                        if (cb != null) cb.onProgress(100, installed);
                        return installed;
                    }
                } finally {
                    //noinspection ResultOfMethodCallIgnored
                    tmpZip.delete();
                }
            }

            final int totalFiles = mod.files.size();
            final String stageCanon = stage.getCanonicalPath() + File.separator;
            for (RemoteFile f : mod.files) {
                if (!ModStore.isSafeRelativePath(f.relPath) || shouldSkipRepoModPath(f.relPath)) {
                    throw new IOException("Blocked unsafe path: " + f.relPath);
                }
                File out = new File(stage, f.relPath.replace('/', File.separatorChar));
                if (!out.getCanonicalPath().startsWith(stageCanon)) {
                    throw new IOException("Blocked path traversal: " + f.relPath);
                }
                File parent = out.getParentFile();
                if (parent != null && !parent.exists() && !parent.mkdirs()) {
                    throw new IOException("Failed to create directory: " + parent.getAbsolutePath());
                }
            }

            final int workers = Math.max(1, Math.min(PARALLEL_WORKERS, totalFiles));
            final ExecutorService pool = Executors.newFixedThreadPool(workers);
            final AtomicInteger cursor = new AtomicInteger(0);
            final AtomicInteger completed = new AtomicInteger(0);
            final AtomicLong downloadedTotal = new AtomicLong(0L);
            final AtomicBoolean cancelled = new AtomicBoolean(false);
            final AtomicReference<IOException> firstErr = new AtomicReference<>(null);

            try {
                List<Callable<Void>> tasks = new ArrayList<>(workers);
                for (int w = 0; w < workers; w++) {
                    tasks.add(() -> {
                        while (!cancelled.get()) {
                            int idx = cursor.getAndIncrement();
                            if (idx >= totalFiles) break;
                            RemoteFile f = mod.files.get(idx);
                            long cur = downloadedTotal.get();
                            if (cur >= MAX_MOD_TOTAL_BYTES) {
                                cancelled.set(true);
                                firstErr.compareAndSet(null, new IOException("Mod exceeds 64 MB size limit"));
                                break;
                            }
                            long remaining = MAX_MOD_TOTAL_BYTES - cur;
                            try {
                                byte[] bytes = downloadBytes(
                                        rawGithubUrl(f.repoPath),
                                        (int) Math.min(remaining, Integer.MAX_VALUE),
                                        false);
                                long after = downloadedTotal.addAndGet(bytes.length);
                                if (after > MAX_MOD_TOTAL_BYTES) {
                                    cancelled.set(true);
                                    firstErr.compareAndSet(null, new IOException("Mod exceeds 64 MB size limit"));
                                    break;
                                }
                                File out = new File(stage, f.relPath.replace('/', File.separatorChar));
                                try (FileOutputStream fos = new FileOutputStream(out)) {
                                    fos.write(bytes);
                                }
                                int done = completed.incrementAndGet();
                                if (cb != null) {
                                    int pct = Math.min(96, (done * 100) / Math.max(1, totalFiles));
                                    cb.onProgress(pct, modId + "/" + f.relPath + " (" + done + "/" + totalFiles + ")");
                                }
                            } catch (IOException ioe) {
                                cancelled.set(true);
                                firstErr.compareAndSet(null, ioe);
                                break;
                            }
                        }
                        return null;
                    });
                }
                pool.invokeAll(tasks);
            } catch (InterruptedException ie) {
                Thread.currentThread().interrupt();
                throw new IOException("Download interrupted", ie);
            } finally {
                pool.shutdownNow();
            }

            if (firstErr.get() != null) {
                throw firstErr.get();
            }
            String installed = modStore.installFolderFromDir(modId, stage);
            if (cb != null) cb.onProgress(100, installed);
            return installed;
        } finally {
            deleteRecursively(stage);
        }
    }

    private static boolean downloadZipWithProgress(
            String zipUrl,
            long declaredSize,
            String expectedSha256,
            String modId,
            File destZip,
            ProgressCallback cb) throws IOException {
        HttpURLConnection conn;
        try {
            conn = openFollowingHttpsRedirects(zipUrl, false);
        } catch (IOException e) {
            if (e.getMessage() != null && e.getMessage().contains("HTTP 404")) {
                return false;
            }
            throw e;
        }
        try {
            long contentLength = conn.getContentLengthLong();
            long totalHint = contentLength > 0 ? contentLength : declaredSize;
            if (totalHint > MAX_MOD_TOTAL_BYTES) {
                throw new IOException("Mod archive exceeds 64 MB size limit");
            }
            MessageDigest sha256;
            try {
                sha256 = MessageDigest.getInstance("SHA-256");
            } catch (Exception e) {
                throw new IOException("SHA-256 unavailable", e);
            }
            long downloaded = 0L;
            int lastReportedPct = -1;
            try (InputStream is = new BufferedInputStream(conn.getInputStream());
                 FileOutputStream fos = new FileOutputStream(destZip)) {
                byte[] buf = new byte[32_768];
                int n;
                while ((n = is.read(buf)) >= 0) {
                    if (n == 0) continue;
                    downloaded += n;
                    if (downloaded > MAX_MOD_TOTAL_BYTES) {
                        throw new IOException("Mod archive exceeded 64 MB size limit");
                    }
                    sha256.update(buf, 0, n);
                    fos.write(buf, 0, n);
                    if (cb != null) {
                        int pct = totalHint > 0
                                ? Math.min(88, Math.max(4, (int) ((downloaded * 88L) / totalHint)))
                                : 45;
                        if (pct != lastReportedPct) {
                            lastReportedPct = pct;
                            long kbDone = downloaded / 1024L;
                            String msg = totalHint > 0
                                    ? (modId + ".zip (" + kbDone + " / " + (totalHint / 1024L) + " KB)")
                                    : (modId + ".zip (" + kbDone + " KB)");
                            cb.onProgress(pct, msg);
                        }
                    }
                }
            }
            if (expectedSha256 != null && !expectedSha256.isEmpty()) {
                byte[] dig = sha256.digest();
                StringBuilder hex = new StringBuilder(64);
                for (byte b : dig) {
                    hex.append(String.format(Locale.US, "%02x", b & 0xFF));
                }
                if (!hex.toString().equalsIgnoreCase(expectedSha256.trim())) {
                    throw new IOException("SHA-256 mismatch for " + modId + ".zip");
                }
            }
            return true;
        } finally {
            conn.disconnect();
        }
    }

    private static File extractModZipToDir(File zipFile, File stage, String entryScript) throws IOException {
        String stageCanonical = stage.getCanonicalPath() + File.separator;
        long totalUncompressed = 0L;
        int fileCount = 0;
        byte[] buf = new byte[16_384];

        try (ZipInputStream zis = new ZipInputStream(new BufferedInputStream(new FileInputStream(zipFile)))) {
            ZipEntry entry;
            while ((entry = zis.getNextEntry()) != null) {
                String rawName = entry.getName().replace('\\', '/');
                if (rawName.startsWith("__MACOSX/")
                        || rawName.endsWith("/.DS_Store")
                        || ".DS_Store".equals(rawName)) {
                    continue;
                }
                File out = new File(stage, rawName.replace('/', File.separatorChar));
                if (!out.getCanonicalPath().startsWith(stageCanonical)) {
                    throw new IOException("Blocked unsafe zip path: " + rawName);
                }
                if (entry.isDirectory()) {
                    continue;
                }
                String checkRel = rawName;
                int firstSlash = rawName.indexOf('/');
                if (firstSlash > 0) {
                    checkRel = rawName.substring(firstSlash + 1);
                }
                if (shouldSkipRepoModPath(checkRel)) {
                    continue;
                }
                fileCount++;
                if (fileCount > MAX_MOD_FILES) {
                    throw new IOException("Mod archive exceeds " + MAX_MOD_FILES + " file limit");
                }
                File parent = out.getParentFile();
                if (parent != null && !parent.exists() && !parent.mkdirs()) {
                    throw new IOException("Failed to create directory: " + parent.getAbsolutePath());
                }
                try (FileOutputStream fos = new FileOutputStream(out)) {
                    int n;
                    while ((n = zis.read(buf)) >= 0) {
                        if (n == 0) continue;
                        totalUncompressed += n;
                        if (totalUncompressed > MAX_MOD_TOTAL_BYTES) {
                            throw new IOException("Decompressed mod archive exceeds 64 MB limit");
                        }
                        fos.write(buf, 0, n);
                    }
                }
            }
        }

        File modRoot = null;
        if (new File(stage, "mod.json").isFile()
                || new File(stage, "init.lua").isFile()
                || (entryScript != null && !entryScript.isEmpty() && new File(stage, entryScript).isFile())) {
            modRoot = stage;
        } else {
            File[] children = stage.listFiles();
            if (children != null) {
                File singleDir = null;
                int dirCount = 0;
                for (File c : children) {
                    if (c.isDirectory()) {
                        dirCount++;
                        singleDir = c;
                    }
                }
                if (dirCount == 1 && singleDir != null
                        && (new File(singleDir, "mod.json").isFile()
                        || new File(singleDir, "init.lua").isFile()
                        || (entryScript != null && !entryScript.isEmpty() && new File(singleDir, entryScript).isFile()))) {
                    modRoot = singleDir;
                }
            }
        }
        if (modRoot == null) {
            throw new IOException("Mod archive missing mod.json and init.lua");
        }
        deleteRecursively(new File(modRoot, "art"));
        return modRoot;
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
        return openFollowingHttpsRedirectsWithEtag(startUrl, githubApiHeaders, null);
    }

    private static HttpURLConnection openFollowingHttpsRedirectsWithEtag(
            String startUrl,
            boolean githubApiHeaders,
            String ifNoneMatch) throws IOException {
        String currentUrl = startUrl;
        for (int hop = 0; hop <= MAX_REDIRECTS; hop++) {
            if (!currentUrl.startsWith("https://")) {
                throw new IOException("Refusing non-HTTPS URL: " + currentUrl);
            }
            URL url = new URL(currentUrl);
            HttpURLConnection conn = (HttpURLConnection) url.openConnection();
            conn.setInstanceFollowRedirects(false);
            conn.setRequestMethod("GET");
            conn.setConnectTimeout(10_000);
            conn.setReadTimeout(20_000);
            conn.setRequestProperty("User-Agent", "GeigerModManager");
            if (ifNoneMatch != null && !ifNoneMatch.isEmpty() && hop == 0) {
                conn.setRequestProperty("If-None-Match", ifNoneMatch);
            }
            if (githubApiHeaders) {
                conn.setRequestProperty("Accept", "application/vnd.github+json");
                conn.setRequestProperty("X-GitHub-Api-Version", "2022-11-28");
            }

            int code = conn.getResponseCode();
            if (code == HttpURLConnection.HTTP_NOT_MODIFIED && ifNoneMatch != null) {
                return conn;
            }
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

package com.rebase.dayrmodloader;

import android.content.Context;
import android.content.SharedPreferences;
import android.content.res.AssetManager;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

public final class ModStore {
    private static final String PREFS_NAME = "dayr_mod_prefs";
    private static final String KEY_DISABLED = "disabled_ids";
    private static final String KEY_SEEDED_V1 = "starter_seeded_v1";
    private static final String KEY_LAST_MOD_REPORT = "last_mod_report";

    private final Context context;
    private final File modsRoot;

    public ModStore(Context context) {
        this.context = context.getApplicationContext();
        this.modsRoot = new File(this.context.getFilesDir(), "mods");
        if (!modsRoot.exists()) {
            //noinspection ResultOfMethodCallIgnored
            modsRoot.mkdirs();
        }
        seedStarterModsOnce();
    }

    public File getModsRoot() {
        return modsRoot;
    }

    private SharedPreferences prefs() {
        return context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
    }

    private Set<String> getDisabledSet() {
        Set<String> stored = prefs().getStringSet(KEY_DISABLED, null);
        return stored == null ? new HashSet<>() : new HashSet<>(stored);
    }

    private void saveDisabledSet(Set<String> disabled) {
        prefs().edit().putStringSet(KEY_DISABLED, disabled).apply();
    }

    public void setLastModReport(String report) {
        prefs().edit().putString(KEY_LAST_MOD_REPORT, report != null ? report : "").apply();
    }

    public String getLastModReport() {
        return prefs().getString(KEY_LAST_MOD_REPORT, "");
    }

    private void seedStarterModsOnce() {
        SharedPreferences sp = prefs();
        if (sp.getBoolean(KEY_SEEDED_V1, false)) {
            return;
        }
        try {
            AssetManager am = context.getAssets();
            String[] starterDirs = am.list("starter_mods");
            if (starterDirs != null) {
                for (String dir : starterDirs) {
                    File dstDir = new File(modsRoot, dir);
                    if (!dstDir.exists()) {
                        //noinspection ResultOfMethodCallIgnored
                        dstDir.mkdirs();
                    }
                    String[] files = am.list("starter_mods/" + dir);
                    if (files != null) {
                        for (String fn : files) {
                            File out = new File(dstDir, fn);
                            if (!out.exists()) {
                                try (InputStream in = am.open("starter_mods/" + dir + "/" + fn);
                                     FileOutputStream fos = new FileOutputStream(out)) {
                                    copyStream(in, fos);
                                }
                            }
                        }
                    }
                }
            }
            sp.edit().putBoolean(KEY_SEEDED_V1, true).apply();
        } catch (IOException ignored) {
        }
    }

    public List<ModEntry> listMods() {
        List<ModEntry> out = new ArrayList<>();
        Set<String> disabled = getDisabledSet();
        File[] children = modsRoot.listFiles();
        if (children == null) {
            return out;
        }
        Arrays.sort(children, Comparator.comparing(File::getName));

        for (File child : children) {
            String fname = child.getName();
            if ("mod_index.json".equals(fname) || "catalog.json".equals(fname)) {
                continue;
            }
            if (child.isDirectory()) {
                String id = fname;
                String name = id;
                String version = "1.0";
                String author = "Custom";
                String description = "";
                String entryScript = "init.lua";
                String explicitIcon = null;
                File jsonFile = new File(child, "mod.json");
                boolean hasJson = jsonFile.isFile();

                if (hasJson) {
                    String raw = readTextFile(jsonFile);
                    try {
                        JSONObject obj = new JSONObject(raw);
                        if (obj.has("name")) name = obj.optString("name", name);
                        if (obj.has("version")) version = obj.optString("version", version);
                        if (obj.has("author")) author = obj.optString("author", author);
                        if (obj.has("description")) description = obj.optString("description", description);
                        if (obj.has("entry")) entryScript = obj.optString("entry", entryScript);
                        if (obj.has("icon")) explicitIcon = obj.optString("icon", null);
                        if ((explicitIcon == null || explicitIcon.trim().isEmpty()) && obj.has("thumbnail")) {
                            explicitIcon = obj.optString("thumbnail", null);
                        }
                    } catch (Exception ignored) {
                    }
                }
                File scriptFile = new File(child, entryScript);
                if (hasJson || scriptFile.isFile()) {
                    String iconPath = resolveLocalIconPath(child, explicitIcon);
                    out.add(new ModEntry(
                            id,
                            name,
                            version,
                            author,
                            description,
                            entryScript,
                            ModEntry.Kind.FOLDER_LUA,
                            !disabled.contains(id),
                            fname,
                            hasJson,
                            "",
                            iconPath
                    ));
                }
            } else if (child.isFile() && fname.endsWith(".json")) {
                out.add(new ModEntry(
                        fname,
                        fname,
                        "-",
                        "JSON",
                        "Flat JSON item/recipe pack",
                        fname,
                        ModEntry.Kind.FLAT_JSON,
                        !disabled.contains(fname),
                        fname,
                        true,
                        "",
                        null
                ));
            }
        }
        return out;
    }

    public String readModPreview(ModEntry mod) {
        if (mod == null) {
            return "";
        }
        if (mod.kind == ModEntry.Kind.FLAT_JSON) {
            File jsonFile = new File(modsRoot, mod.storageName);
            return jsonFile.isFile() ? readTextFile(jsonFile) : "";
        }
        File modDir = new File(modsRoot, mod.storageName);
        StringBuilder preview = new StringBuilder();
        File jsonFile = new File(modDir, "mod.json");
        if (jsonFile.isFile()) {
            preview.append(readTextFile(jsonFile));
        }
        File scriptFile = new File(modDir, mod.entryScript);
        if (scriptFile.isFile()) {
            if (preview.length() > 0) {
                preview.append("\n\n--- ").append(mod.entryScript).append(" ---\n");
            }
            preview.append(readTextFile(scriptFile));
        }
        return preview.toString();
    }

    public void setEnabled(String modId, boolean enabled) {
        Set<String> disabled = getDisabledSet();
        if (enabled) {
            disabled.remove(modId);
        } else {
            disabled.add(modId);
        }
        saveDisabledSet(disabled);
    }

    public void deleteMod(ModEntry mod) {
        File target = new File(modsRoot, mod.storageName);
        deleteRecursively(target);
        Set<String> disabled = getDisabledSet();
        disabled.remove(mod.id);
        saveDisabledSet(disabled);
    }

    public String importModStream(String displayName, InputStream rawStream) throws IOException {
        String lower = displayName.toLowerCase();
        if (lower.endsWith(".json")) {
            byte[] data = readAllBytes(rawStream);
            try {
                new JSONObject(new String(data, StandardCharsets.UTF_8));
            } catch (Exception e) {
                throw new IOException("Invalid JSON file: " + e.getMessage());
            }
            String safeName = sanitizeFilename(displayName);
            if (!safeName.endsWith(".json")) {
                safeName = safeName + ".json";
            }
            if ("mod_index.json".equals(safeName)) {
                safeName = "custom_pack.json";
            }
            try (FileOutputStream fos = new FileOutputStream(new File(modsRoot, safeName))) {
                fos.write(data);
            }
            setEnabled(safeName, true);
            return safeName;
        }
        if (lower.endsWith(".zip")) {
            return importZipMod(displayName, rawStream);
        }
        throw new IOException("Unsupported mod format (select a .zip folder mod or .json pack)");
    }

    private String importZipMod(String displayName, InputStream rawStream) throws IOException {
        File stage = new File(context.getCacheDir(), "mod_import_" + System.currentTimeMillis());
        if (!stage.mkdirs()) {
            throw new IOException("Failed to create temp staging directory");
        }
        try {
            String stageCanonical = stage.getCanonicalPath() + File.separator;
            try (ZipInputStream zis = new ZipInputStream(rawStream)) {
                ZipEntry entry;
                while ((entry = zis.getNextEntry()) != null) {
                    String name = entry.getName().replace('\\', '/');
                    if (name.startsWith("__MACOSX/") || name.endsWith("/.DS_Store") || name.equals(".DS_Store")) {
                        continue;
                    }
                    File out = new File(stage, name);
                    String outCanonical = out.getCanonicalPath();
                    if (!outCanonical.startsWith(stageCanonical)) {
                        throw new IOException("Blocked unsafe zip path: " + name);
                    }
                    if (entry.isDirectory()) {
                        //noinspection ResultOfMethodCallIgnored
                        out.mkdirs();
                    } else {
                        File parent = out.getParentFile();
                        if (parent != null && !parent.exists()) {
                            //noinspection ResultOfMethodCallIgnored
                            parent.mkdirs();
                        }
                        try (FileOutputStream fos = new FileOutputStream(out)) {
                            copyStream(zis, fos);
                        }
                    }
                }
            }

            File sourceDir = locateExtractedModRoot(stage);
            if (sourceDir == null) {
                throw new IOException("Zip must contain mod.json or init.lua at root or in one top-level folder");
            }

            String modId = null;
            File modJson = new File(sourceDir, "mod.json");
            if (modJson.isFile()) {
                try {
                    JSONObject obj = new JSONObject(readTextFile(modJson));
                    modId = obj.optString("id", "").trim();
                } catch (Exception ignored) {
                }
            }
            if (modId == null || modId.isEmpty()) {
                if (!sourceDir.equals(stage)) {
                    modId = sourceDir.getName();
                } else {
                    modId = displayName.replaceFirst("\\.[^.]+$", "");
                }
            }
            modId = sanitizeId(modId);
            if (modId.isEmpty()) {
                modId = "custom_mod_" + (System.currentTimeMillis() % 10000);
            }

            cleanupLegacySupersededMod(modId);
            File destDir = new File(modsRoot, modId);
            deleteRecursively(destDir);
            copyDirRecursive(sourceDir, destDir);
            setEnabled(modId, true);
            return modId;
        } finally {
            deleteRecursively(stage);
        }
    }

    private void cleanupLegacySupersededMod(String modId) {
        if ("geiger_loot_ui_framework".equals(modId)) {
            File legacyDir = new File(modsRoot, "dayr_loot_ui_framework");
            if (legacyDir.exists()) {
                deleteRecursively(legacyDir);
            }
            setEnabled("dayr_loot_ui_framework", false);
        }
    }

    public String installFolderFromDir(String rawModId, File sourceDir) throws IOException {
        if (sourceDir == null || !sourceDir.isDirectory()) {
            throw new IOException("Source mod directory missing");
        }
        String modId = sanitizeId(rawModId != null ? rawModId.trim() : "");
        if (modId.isEmpty()) {
            modId = "custom_mod_" + (System.currentTimeMillis() % 10000);
        }
        File modJson = new File(sourceDir, "mod.json");
        File initLua = new File(sourceDir, "init.lua");
        if (!modJson.isFile() && !initLua.isFile()) {
            throw new IOException("Downloaded mod folder missing mod.json and init.lua");
        }
        cleanupLegacySupersededMod(modId);
        File destDir = new File(modsRoot, modId);
        deleteRecursively(destDir);
        copyDirRecursive(sourceDir, destDir);
        setEnabled(modId, true);
        return modId;
    }

    public static boolean isSafeRelativePath(String rel) {
        if (rel == null) return false;
        String trimmed = rel.trim();
        if (trimmed.isEmpty() || trimmed.startsWith("/") || trimmed.startsWith("\\") || trimmed.contains(":")) {
            return false;
        }
        for (int i = 0; i < trimmed.length(); i++) {
            if (trimmed.charAt(i) < 32) return false;
        }
        String[] parts = trimmed.replace('\\', '/').split("/");
        for (String seg : parts) {
            if (seg.isEmpty() || ".".equals(seg) || "..".equals(seg)) {
                return false;
            }
        }
        return true;
    }

    public static String resolveLocalIconPath(File modDir, String explicitIcon) {
        if (modDir == null || !modDir.isDirectory()) return null;
        if (explicitIcon != null && isSafeRelativePath(explicitIcon)) {
            String norm = explicitIcon.trim().replace('\\', '/');
            File candidate = new File(modDir, norm);
            if (candidate.isFile()) {
                return candidate.getAbsolutePath();
            }
        }
        String[] rootCandidates = {"icon.png", "thumbnail.png", "thumb.png", "icon.jpg", "thumbnail.jpg"};
        for (String cand : rootCandidates) {
            File f = new File(modDir, cand);
            if (f.isFile()) {
                return f.getAbsolutePath();
            }
        }
        File assetsDir = new File(modDir, "assets");
        File[] assets = assetsDir.isDirectory() ? assetsDir.listFiles() : null;
        if (assets != null) {
            Arrays.sort(assets, Comparator.comparing(File::getName));
            for (File f : assets) {
                if (!f.isFile()) continue;
                String lower = f.getName().toLowerCase(java.util.Locale.ROOT);
                if (lower.endsWith(".png") && !lower.contains("_battle")) {
                    return f.getAbsolutePath();
                }
            }
        }
        return null;
    }

    private File locateExtractedModRoot(File stage) {
        if (new File(stage, "mod.json").isFile() || new File(stage, "init.lua").isFile()) {
            return stage;
        }
        File[] children = stage.listFiles();
        if (children != null) {
            List<File> dirs = new ArrayList<>();
            for (File f : children) {
                if (f.isDirectory() && !"__MACOSX".equals(f.getName())) {
                    dirs.add(f);
                }
            }
            if (dirs.size() == 1) {
                File single = dirs.get(0);
                if (new File(single, "mod.json").isFile() || new File(single, "init.lua").isFile()) {
                    return single;
                }
            }
        }
        return null;
    }

    private static final String[] DECLARATIVE_PAYLOAD_KEYS = new String[]{
            "items", "armor", "ammo", "transport", "battle_weapons", "recipes",
            "events", "code_puzzles", "collections", "sounds",
            "strings_en", "strings", "append", "patch_by_id"
    };

    public static final class SyncSnapshot {
        public final String manifestJson;
        public final String manifestHash;
        public final boolean highRamMode;

        public SyncSnapshot(String manifestJson, String manifestHash, boolean highRamMode) {
            this.manifestJson = manifestJson;
            this.manifestHash = manifestHash;
            this.highRamMode = highRamMode;
        }
    }

    public String writeIndexAndBuildManifestJson() throws IOException {
        return buildSyncSnapshot().manifestJson;
    }

    public SyncSnapshot buildSyncSnapshot() throws IOException {
        try {
            List<ModEntry> all = listMods();
            JSONArray modsArray = new JSONArray();
            JSONArray filesArray = new JSONArray();
            MessageDigest md = MessageDigest.getInstance("SHA-256");

            boolean highRam = Strings.getHighRamModeOption(context);
            md.update((highRam ? "hr1\n" : "hr0\n").getBytes(StandardCharsets.UTF_8));

            for (ModEntry m : all) {
                if (!m.enabled) {
                    continue;
                }
                JSONObject item = new JSONObject();
                item.put("id", m.id);
                if (m.kind == ModEntry.Kind.FOLDER_LUA) {
                    item.put("kind", "folder");
                    item.put("entry", m.entryScript);
                    item.put("has_json", m.hasJson);
                    item.put("name", m.name);
                    item.put("version", m.version);

                    File modDir = new File(modsRoot, m.storageName);
                    boolean entryExists = new File(modDir, m.entryScript).isFile();
                    item.put("entry_exists", entryExists);

                    boolean hasPayload = false;
                    File jsonFile = new File(modDir, "mod.json");
                    if (jsonFile.isFile()) {
                        try {
                            JSONObject metaObj = new JSONObject(readTextFile(jsonFile));
                            if (metaObj.has("dependencies") && !metaObj.isNull("dependencies")) {
                                item.put("dependencies", metaObj.get("dependencies"));
                            }
                            if (metaObj.has("strict_dependencies")) {
                                item.put("strict_dependencies", metaObj.optBoolean("strict_dependencies", false));
                            }
                            for (String pk : DECLARATIVE_PAYLOAD_KEYS) {
                                if (metaObj.has(pk) && !metaObj.isNull(pk)) {
                                    hasPayload = true;
                                    break;
                                }
                            }
                        } catch (Exception ignored) {
                            hasPayload = true;
                        }
                    }
                    item.put("has_payload", hasPayload);
                    modsArray.put(item);

                    collectRelativeFiles(modDir, m.id, filesArray, md);
                } else {
                    item.put("kind", "json");
                    item.put("file", m.storageName);
                    modsArray.put(item);

                    File jsonFile = new File(modsRoot, m.storageName);
                    JSONObject fItem = new JSONObject();
                    fItem.put("path", m.storageName);
                    fItem.put("url", "/file/" + m.storageName);
                    if (jsonFile.isFile()) {
                        long sz = jsonFile.length();
                        long mt = jsonFile.lastModified();
                        fItem.put("size", sz);
                        fItem.put("mtime", mt);
                        md.update((m.storageName + ":" + sz + ":" + mt + "\n").getBytes(StandardCharsets.UTF_8));
                    }
                    filesArray.put(fItem);
                }
            }

            JSONObject indexObj = new JSONObject();
            indexObj.put("schema", 2);
            indexObj.put("high_ram_mode", highRam);
            indexObj.put("mods", modsArray);
            byte[] indexBytes = indexObj.toString().replace("\\/", "/").getBytes(StandardCharsets.UTF_8);
            File idxFile = new File(modsRoot, "mod_index.json");
            byte[] existingIdx = null;
            if (idxFile.isFile() && idxFile.length() == indexBytes.length) {
                try (FileInputStream fis = new FileInputStream(idxFile)) {
                    existingIdx = readAllBytes(fis);
                } catch (IOException ignored) {
                }
            }
            if (!Arrays.equals(existingIdx, indexBytes)) {
                try (FileOutputStream fos = new FileOutputStream(idxFile)) {
                    fos.write(indexBytes);
                }
            }
            md.update(indexBytes);

            JSONObject idxFileItem = new JSONObject();
            idxFileItem.put("path", "mod_index.json");
            idxFileItem.put("url", "/file/mod_index.json");
            idxFileItem.put("size", idxFile.length());
            idxFileItem.put("mtime", idxFile.lastModified());

            JSONArray allFiles = new JSONArray();
            allFiles.put(idxFileItem);
            for (int i = 0; i < filesArray.length(); i++) {
                allFiles.put(filesArray.get(i));
            }

            byte[] digest = md.digest();
            StringBuilder hex = new StringBuilder(digest.length * 2);
            for (byte b : digest) {
                hex.append(String.format(Locale.US, "%02x", b & 0xFF));
            }
            String manifestHash = hex.toString();

            JSONObject manifest = new JSONObject();
            manifest.put("schema", 2);
            manifest.put("high_ram_mode", highRam);
            manifest.put("manifest_hash", manifestHash);
            manifest.put("mods", modsArray);
            manifest.put("files", allFiles);
            String manifestJson = manifest.toString().replace("\\/", "/");
            return new SyncSnapshot(manifestJson, manifestHash, highRam);
        } catch (IOException e) {
            throw e;
        } catch (Exception e) {
            throw new IOException("Failed to build mod manifest: " + e.getMessage(), e);
        }
    }

    private void collectRelativeFiles(File dir, String relPrefix, JSONArray filesArray, MessageDigest md) throws Exception {
        File[] list = dir.listFiles();
        if (list == null) {
            return;
        }
        Arrays.sort(list, Comparator.comparing(File::getName));
        for (File f : list) {
            if (f.getName().startsWith(".")) {
                continue;
            }
            String rel = relPrefix + "/" + f.getName();
            if (f.isDirectory()) {
                collectRelativeFiles(f, rel, filesArray, md);
            } else if (f.isFile()) {
                long sz = f.length();
                long mt = f.lastModified();
                JSONObject obj = new JSONObject();
                obj.put("path", rel);
                obj.put("url", "/file/" + rel);
                obj.put("size", sz);
                obj.put("mtime", mt);
                filesArray.put(obj);
                md.update((rel + ":" + sz + ":" + mt + "\n").getBytes(StandardCharsets.UTF_8));
            }
        }
    }

    private static String sanitizeId(String raw) {
        return raw.replaceAll("[^A-Za-z0-9_\\-]", "_");
    }

    private static String sanitizeFilename(String raw) {
        String base = raw.replace('\\', '/');
        int slash = base.lastIndexOf('/');
        if (slash >= 0) {
            base = base.substring(slash + 1);
        }
        return base.replaceAll("[^A-Za-z0-9._\\-]", "_");
    }

    private static void copyDirRecursive(File src, File dst) throws IOException {
        if (!dst.exists() && !dst.mkdirs()) {
            throw new IOException("Failed to create dir " + dst);
        }
        File[] list = src.listFiles();
        if (list == null) {
            return;
        }
        for (File f : list) {
            File target = new File(dst, f.getName());
            if (f.isDirectory()) {
                copyDirRecursive(f, target);
            } else if (f.isFile()) {
                try (FileInputStream fis = new FileInputStream(f);
                     FileOutputStream fos = new FileOutputStream(target)) {
                    copyStream(fis, fos);
                }
            }
        }
    }

    private static void deleteRecursively(File f) {
        if (f == null || !f.exists()) {
            return;
        }
        if (f.isDirectory()) {
            File[] children = f.listFiles();
            if (children != null) {
                for (File c : children) {
                    deleteRecursively(c);
                }
            }
        }
        //noinspection ResultOfMethodCallIgnored
        f.delete();
    }

    private static void copyStream(InputStream in, FileOutputStream out) throws IOException {
        byte[] buf = new byte[8192];
        int n;
        while ((n = in.read(buf)) > 0) {
            out.write(buf, 0, n);
        }
    }

    private static byte[] readAllBytes(InputStream in) throws IOException {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int n;
        while ((n = in.read(buf)) > 0) {
            bos.write(buf, 0, n);
        }
        return bos.toByteArray();
    }

    private static String readTextFile(File f) {
        try (FileInputStream fis = new FileInputStream(f)) {
            return new String(readAllBytes(fis), StandardCharsets.UTF_8);
        } catch (IOException e) {
            return "";
        }
    }
}

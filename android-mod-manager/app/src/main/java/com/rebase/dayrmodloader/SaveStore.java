package com.rebase.dayrmodloader;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Date;
import java.util.Enumeration;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Pattern;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipInputStream;
import java.util.zip.ZipOutputStream;

public final class SaveStore {
    public static final String META_FILE = "dayr_save_meta.json";
    private static final String PREFS_NAME = "dayr_save_prefs";
    private static final String KEY_LAST_RESULT = "last_save_result";
    private static final long MAX_IMPORT_BYTES = 32L * 1024L * 1024L;

    private static final Pattern SAVE_PATTERN = Pattern.compile(
            "^(data_[0-9]+(_backup)?\\.txt|profile(_backup)?\\.txt|setting\\.lua|config\\.cfg|settings\\.json|moddata_[A-Za-z0-9_-]{1,64}\\.json)$"
    );

    public static final class SavedModRef {
        public final String id;
        public final String name;
        public final String version;

        public SavedModRef(String id, String name, String version) {
            this.id = id != null ? id : "";
            this.name = (name != null && !name.isEmpty()) ? name : this.id;
            this.version = version != null ? version : "";
        }
    }

    public static final class SaveSnapshot {
        public final String fileName;
        public final long lastModifiedMs;
        public final int fileCount;
        public final long totalBytes;
        public final List<String> fileNames;
        public final List<SavedModRef> requiredMods;
        public final boolean hasModMeta;

        public SaveSnapshot(String fileName, long lastModifiedMs, int fileCount, long totalBytes, List<String> fileNames) {
            this(fileName, lastModifiedMs, fileCount, totalBytes, fileNames, Collections.emptyList(), false);
        }

        public SaveSnapshot(
                String fileName,
                long lastModifiedMs,
                int fileCount,
                long totalBytes,
                List<String> fileNames,
                List<SavedModRef> requiredMods,
                boolean hasModMeta
        ) {
            this.fileName = fileName;
            this.lastModifiedMs = lastModifiedMs;
            this.fileCount = fileCount;
            this.totalBytes = totalBytes;
            this.fileNames = fileNames;
            this.requiredMods = requiredMods != null ? requiredMods : Collections.emptyList();
            this.hasModMeta = hasModMeta;
        }
    }

    private final Context context;
    private final File savesRoot;

    public SaveStore(Context context) {
        this.context = context.getApplicationContext();
        this.savesRoot = new File(this.context.getFilesDir(), "saves");
        if (!savesRoot.exists()) {
            //noinspection ResultOfMethodCallIgnored
            savesRoot.mkdirs();
        }
    }

    public static boolean isAllowedSaveFile(String name) {
        if (name == null || name.isEmpty()) {
            return false;
        }
        if (name.contains("/") || name.contains("\\") || name.contains("..")) {
            return false;
        }
        return SAVE_PATTERN.matcher(name).matches();
    }

    public void setLastResult(String message) {
        SharedPreferences sp = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        sp.edit().putString(KEY_LAST_RESULT, message).apply();
    }

    public String getLastResult() {
        SharedPreferences sp = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        return sp.getString(KEY_LAST_RESULT, "");
    }

    public List<SaveSnapshot> listSnapshots() {
        List<SaveSnapshot> out = new ArrayList<>();
        File[] files = savesRoot.listFiles();
        if (files == null) {
            return out;
        }
        Arrays.sort(files, (a, b) -> Long.compare(b.lastModified(), a.lastModified()));

        for (File f : files) {
            if (!f.isFile() || !f.getName().endsWith(".zip")) {
                continue;
            }
            List<String> entryNames = new ArrayList<>();
            long totalSize = 0;
            List<SavedModRef> reqMods = Collections.emptyList();
            boolean hasMeta = false;
            try (ZipFile zf = new ZipFile(f)) {
                Enumeration<? extends ZipEntry> en = zf.entries();
                while (en.hasMoreElements()) {
                    ZipEntry ze = en.nextElement();
                    if (ze.isDirectory()) {
                        continue;
                    }
                    if (META_FILE.equals(ze.getName())) {
                        hasMeta = true;
                        reqMods = parseMetaJsonBytes(readZipEntryBytes(zf, ze));
                    } else if (isAllowedSaveFile(ze.getName())) {
                        entryNames.add(ze.getName());
                        long sz = ze.getSize();
                        if (sz > 0) {
                            totalSize += sz;
                        }
                    }
                }
            } catch (IOException ignored) {
                continue;
            }
            if (totalSize == 0) {
                totalSize = f.length();
            }
            out.add(new SaveSnapshot(f.getName(), f.lastModified(), entryNames.size(), totalSize, entryNames, reqMods, hasMeta));
        }
        return out;
    }

    public static byte[] encodeActiveModsMeta(List<ModEntry> activeMods) throws IOException {
        try {
            JSONObject root = new JSONObject();
            root.put("schema", 1);
            JSONArray arr = new JSONArray();
            if (activeMods != null) {
                for (ModEntry m : activeMods) {
                    if (m == null || m.id == null || m.id.isEmpty()) continue;
                    JSONObject o = new JSONObject();
                    o.put("id", m.id);
                    o.put("name", m.name != null ? m.name : m.id);
                    o.put("version", m.version != null ? m.version : "");
                    arr.put(o);
                }
            }
            root.put("mods", arr);
            return root.toString(2).getBytes(StandardCharsets.UTF_8);
        } catch (Exception e) {
            throw new IOException("Failed to serialize " + META_FILE, e);
        }
    }

    public static List<SavedModRef> parseMetaJsonBytes(byte[] raw) {
        List<SavedModRef> out = new ArrayList<>();
        if (raw == null || raw.length == 0) {
            return out;
        }
        try {
            JSONObject root = new JSONObject(new String(raw, StandardCharsets.UTF_8));
            JSONArray arr = root.optJSONArray("mods");
            if (arr != null) {
                for (int i = 0; i < arr.length(); i++) {
                    JSONObject o = arr.optJSONObject(i);
                    if (o == null) continue;
                    String id = o.optString("id", "");
                    if (id.isEmpty()) continue;
                    out.add(new SavedModRef(id, o.optString("name", id), o.optString("version", "")));
                }
            }
        } catch (Exception ignored) {
        }
        return out;
    }

    private static byte[] readZipEntryBytes(ZipFile zf, ZipEntry ze) throws IOException {
        try (InputStream is = zf.getInputStream(ze);
             ByteArrayOutputStream bos = new ByteArrayOutputStream()) {
            byte[] buf = new byte[4096];
            int n;
            while ((n = is.read(buf)) > 0) {
                bos.write(buf, 0, n);
                if (bos.size() > 1024 * 1024) break;
            }
            return bos.toByteArray();
        }
    }

    public String createSnapshotFromMap(String prefix, Map<String, byte[]> files) throws IOException {
        return createSnapshotFromMap(prefix, files, null);
    }

    public String createSnapshotFromMap(String prefix, Map<String, byte[]> files, List<ModEntry> activeMods) throws IOException {
        byte[] metaBytes = activeMods != null ? encodeActiveModsMeta(activeMods) : null;
        return writeSnapshotArchive(prefix, files, metaBytes);
    }

    private String writeSnapshotArchive(String prefix, Map<String, byte[]> files, byte[] metaBytes) throws IOException {
        LinkedHashMap<String, byte[]> valid = new LinkedHashMap<>();
        for (Map.Entry<String, byte[]> e : files.entrySet()) {
            if (isAllowedSaveFile(e.getKey()) && e.getValue() != null) {
                valid.put(e.getKey(), e.getValue());
            }
        }
        if (valid.isEmpty()) {
            throw new IOException("No valid Day R save files to archive");
        }
        String stamp = new SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(new Date());
        String cleanPrefix = prefix.replaceAll("[^A-Za-z0-9_\\-]", "_");
        String zipName = "dayr_" + cleanPrefix + "_" + stamp + ".zip";
        File outFile = safeSnapshotFile(zipName);
        int suffix = 1;
        while (outFile.exists()) {
            zipName = "dayr_" + cleanPrefix + "_" + stamp + "_" + suffix + ".zip";
            outFile = safeSnapshotFile(zipName);
            suffix++;
        }

        try (FileOutputStream fos = new FileOutputStream(outFile);
             ZipOutputStream zos = new ZipOutputStream(fos)) {
            for (Map.Entry<String, byte[]> e : valid.entrySet()) {
                ZipEntry ze = new ZipEntry(e.getKey());
                zos.putNextEntry(ze);
                zos.write(e.getValue());
                zos.closeEntry();
            }
            if (metaBytes != null) {
                ZipEntry me = new ZipEntry(META_FILE);
                zos.putNextEntry(me);
                zos.write(metaBytes);
                zos.closeEntry();
            }
        }
        return zipName;
    }

    public String importSaveZip(String displayName, InputStream rawStream) throws IOException {
        LinkedHashMap<String, byte[]> extracted = new LinkedHashMap<>();
        byte[] importedMetaBytes = null;
        long totalRead = 0;

        try (ZipInputStream zis = new ZipInputStream(rawStream)) {
            ZipEntry ze;
            while ((ze = zis.getNextEntry()) != null) {
                if (ze.isDirectory()) {
                    continue;
                }
                String rawName = ze.getName().replace('\\', '/');
                if (rawName.contains("..") || rawName.startsWith("/")) {
                    throw new IOException("Unsafe zip path: " + rawName);
                }
                // Accept root file ("data_1.txt") or one-level folder ("Documents/data_1.txt")
                String leaf = rawName;
                int slash = rawName.indexOf('/');
                if (slash >= 0) {
                    if (rawName.indexOf('/', slash + 1) >= 0) {
                        continue;
                    }
                    leaf = rawName.substring(slash + 1);
                }
                boolean isMeta = META_FILE.equals(leaf);
                if (!isMeta && !isAllowedSaveFile(leaf)) {
                    continue;
                }
                ByteArrayOutputStream bos = new ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = zis.read(buf)) > 0) {
                    totalRead += n;
                    if (totalRead > MAX_IMPORT_BYTES) {
                        throw new IOException("Save zip exceeds 32 MB limit");
                    }
                    bos.write(buf, 0, n);
                }
                if (isMeta) {
                    importedMetaBytes = bos.toByteArray();
                } else {
                    extracted.put(leaf, bos.toByteArray());
                }
            }
        }

        if (extracted.isEmpty()) {
            throw new IOException("No valid Day R save files found in zip (expected data_*.txt, profile.txt, config.cfg, or setting.lua)");
        }

        String baseLabel = displayName != null
                ? displayName.replaceFirst("\\.[^.]+$", "").replaceAll("[^A-Za-z0-9_\\-]", "_")
                : "imported";
        if (baseLabel.length() > 24) {
            baseLabel = baseLabel.substring(0, 24);
        }
        if (baseLabel.isEmpty()) {
            baseLabel = "imported";
        }
        return writeSnapshotArchive(baseLabel, extracted, importedMetaBytes);
    }

    public LinkedHashMap<String, byte[]> readSnapshotFiles(String fileName) throws IOException {
        File f = safeSnapshotFile(fileName);
        if (!f.isFile()) {
            throw new IOException("Save snapshot not found: " + fileName);
        }
        LinkedHashMap<String, byte[]> out = new LinkedHashMap<>();
        try (ZipInputStream zis = new ZipInputStream(new FileInputStream(f))) {
            ZipEntry ze;
            while ((ze = zis.getNextEntry()) != null) {
                if (ze.isDirectory()) {
                    continue;
                }
                String name = ze.getName();
                if (!isAllowedSaveFile(name)) {
                    continue;
                }
                ByteArrayOutputStream bos = new ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = zis.read(buf)) > 0) {
                    bos.write(buf, 0, n);
                }
                out.put(name, bos.toByteArray());
            }
        }
        return out;
    }

    public void exportSnapshotToStream(String fileName, OutputStream out) throws IOException {
        File f = safeSnapshotFile(fileName);
        if (!f.isFile()) {
            throw new IOException("Save snapshot not found: " + fileName);
        }
        try (FileInputStream fis = new FileInputStream(f)) {
            byte[] buf = new byte[8192];
            int n;
            while ((n = fis.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
        }
    }

    public boolean deleteSnapshot(String fileName) {
        try {
            File f = safeSnapshotFile(fileName);
            return f.isFile() && f.delete();
        } catch (IOException e) {
            return false;
        }
    }

    private File safeSnapshotFile(String fileName) throws IOException {
        if (fileName == null || fileName.isEmpty() || fileName.contains("/") || fileName.contains("\\") || fileName.contains("..") || !fileName.endsWith(".zip")) {
            throw new IOException("Invalid snapshot filename: " + fileName);
        }
        File cand = new File(savesRoot, fileName);
        String rootCanon = savesRoot.getCanonicalPath() + File.separator;
        if (!cand.getCanonicalPath().startsWith(rootCanon)) {
            throw new IOException("Blocked path escape");
        }
        return cand;
    }
}

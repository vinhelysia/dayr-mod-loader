package com.rebase.dayrmodloader;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipInputStream;

/**
 * Pure-Java Split-APK merger, AXML standalone manifest patcher, ARSC resource table merger,
 * and CAR patcher that creates an installable Offline No-GPGS Day R Base APK directly on Android.
 */
public final class OnDeviceApkBuilder {
    public interface ProgressCallback {
        void onProgress(int pct, String message);
    }

    public static final class BuildReport {
        public final File outputApk;
        public final String gameVersion;
        public final int modulesPatched;
        public final long apkBytes;

        public BuildReport(File outputApk, String gameVersion, int modulesPatched, long apkBytes) {
            this.outputApk = outputApk;
            this.gameVersion = gameVersion;
            this.modulesPatched = modulesPatched;
            this.apkBytes = apkBytes;
        }
    }

    private OnDeviceApkBuilder() {}

    public static BuildReport buildFromApkList(
            File baseApk,
            List<File> splitApks,
            byte[] modloaderLu,
            byte[] mainNoGpgsLu,
            File workDir,
            File outSignedApk,
            ApkSignerV2.SigningMaterial signingMaterial,
            ProgressCallback cb
    ) throws Exception {
        if (!workDir.exists()) {
            //noinspection ResultOfMethodCallIgnored
            workDir.mkdirs();
        }
        cb.onProgress(8, "Reading resource.car...");
        byte[] rawCar = findResourceCar(baseApk, splitApks);
        if (rawCar == null) {
            throw new IOException("assets/resource.car not found in selected Day R package");
        }

        cb.onProgress(22, "Patching game scripts (Offline No-GPGS + ModLoader v2)...");
        CarPatcher.PatchResult patchRes = CarPatcher.patchCarBytes(rawCar, modloaderLu, mainNoGpgsLu);
        rawCar = null; // allow GC before streaming APK entries

        cb.onProgress(40, "Merging split manifests & resources...");
        File unsignedApk = new File(workDir, "unsigned_merged.apk");
        try {
            try (ZipFile zBase = new ZipFile(baseApk);
                 ApkSignerV2.AlignedZipWriter zOut = new ApkSignerV2.AlignedZipWriter(unsignedApk)) {

                List<ZipFile> zSplits = new ArrayList<>();
                try {
                    for (File sp : splitApks) {
                        if (sp != null && sp.isFile() && !sp.equals(baseApk)) {
                            zSplits.add(new ZipFile(sp));
                        }
                    }

                    ZipEntry manEntry = zBase.getEntry("AndroidManifest.xml");
                    if (manEntry == null) {
                        throw new IOException("AndroidManifest.xml missing from base APK");
                    }
                    byte[] patchedManifest = patchManifestStandalone(readEntryBytes(zBase, manEntry));

                    byte[] mergedArsc = null;
                    ZipEntry baseArscEntry = zBase.getEntry("resources.arsc");
                    if (baseArscEntry != null) {
                        List<byte[]> splitArscs = new ArrayList<>();
                        for (ZipFile zs : zSplits) {
                            ZipEntry sa = zs.getEntry("resources.arsc");
                            if (sa != null) {
                                splitArscs.add(readEntryBytes(zs, sa));
                            }
                        }
                        mergedArsc = mergeArsc(readEntryBytes(zBase, baseArscEntry), splitArscs);
                    }

                    Set<String> seen = new HashSet<>();
                    byte[] emptyModIndex = "{\n  \"schema\": 2,\n  \"mods\": []\n}\n".getBytes(StandardCharsets.UTF_8);
                    seen.add("assets/mods/mod_index.json");

                    cb.onProgress(55, "Writing aligned base entries...");
                    writeApkEntriesFiltered(zBase, seen, zOut, workDir, patchedManifest, mergedArsc, patchRes.patchedCar);

                    for (int idx = 0; idx < zSplits.size(); idx++) {
                        cb.onProgress(65 + (idx * 15) / Math.max(1, zSplits.size()), "Merging split " + (idx + 1) + "/" + zSplits.size() + "...");
                        writeApkEntriesFiltered(zSplits.get(idx), seen, zOut, workDir, null, null, null);
                    }

                    zOut.writeEntryBytes("assets/mods/mod_index.json", emptyModIndex, true);
                } finally {
                    for (ZipFile zs : zSplits) {
                        try { zs.close(); } catch (IOException ignored) {}
                    }
                }
            }

            cb.onProgress(85, "Signing Offline Base APK (APK Sig Block v2)...");
            File tmpSigned = new File(outSignedApk.getParentFile(), outSignedApk.getName() + ".tmp");
            ApkSignerV2.signApkV2(unsignedApk, tmpSigned, signingMaterial);
            if (outSignedApk.exists()) {
                //noinspection ResultOfMethodCallIgnored
                outSignedApk.delete();
            }
            if (!tmpSigned.renameTo(outSignedApk)) {
                throw new IOException("Failed to finalize signed APK at " + outSignedApk);
            }
            cb.onProgress(100, "Ready: Offline Base APK v" + patchRes.gameVersion);
            return new BuildReport(outSignedApk, patchRes.gameVersion, patchRes.modulesPatched, outSignedApk.length());
        } finally {
            //noinspection ResultOfMethodCallIgnored
            unsignedApk.delete();
        }
    }

    public static BuildReport buildFromXapkOrApkFile(
            File sourceFile,
            String[] preferredAbis,
            byte[] modloaderLu,
            byte[] mainNoGpgsLu,
            File workDir,
            File outSignedApk,
            ApkSignerV2.SigningMaterial signingMaterial,
            ProgressCallback cb
    ) throws Exception {
        if (!workDir.exists()) {
            //noinspection ResultOfMethodCallIgnored
            workDir.mkdirs();
        }
        File stage = new File(workDir, "src_stage_" + System.currentTimeMillis());
        //noinspection ResultOfMethodCallIgnored
        stage.mkdirs();
        try {
            cb.onProgress(4, "Scanning package archive...");
            boolean isXapk = false;
            try (ZipFile zf = new ZipFile(sourceFile)) {
                if (zf.getEntry("com.gm_shaber.dayr.apk") != null) {
                    isXapk = true;
                }
                if (!isXapk) {
                    return buildFromApkList(sourceFile, Collections.emptyList(), modloaderLu, mainNoGpgsLu, workDir, outSignedApk, signingMaterial, cb);
                }

                // Extract base APK + matching splits from XAPK cleanly
                List<String> want = new ArrayList<>();
                want.add("com.gm_shaber.dayr.apk");
                String abiSplit = pickBestAbiSplit(zf, preferredAbis);
                if (abiSplit != null) want.add(abiSplit);
                if (zf.getEntry("config.en.apk") != null) want.add("config.en.apk");
                if (zf.getEntry("config.mdpi.apk") != null) want.add("config.mdpi.apk");
                if (zf.getEntry("preloadedAssets.apk") != null) want.add("preloadedAssets.apk");

                File baseApk = null;
                List<File> splits = new ArrayList<>();
                byte[] buf = new byte[65536];
                for (String entryName : want) {
                    ZipEntry ze = zf.getEntry(entryName);
                    if (ze == null) continue;
                    File dst = new File(stage, entryName);
                    try (InputStream in = zf.getInputStream(ze);
                         FileOutputStream fos = new FileOutputStream(dst)) {
                        int n;
                        while ((n = in.read(buf)) > 0) fos.write(buf, 0, n);
                    }
                    if ("com.gm_shaber.dayr.apk".equals(entryName)) {
                        baseApk = dst;
                    } else {
                        splits.add(dst);
                    }
                }
                if (baseApk == null) {
                    throw new IOException("com.gm_shaber.dayr.apk missing inside XAPK");
                }
                return buildFromApkList(baseApk, splits, modloaderLu, mainNoGpgsLu, workDir, outSignedApk, signingMaterial, cb);
            }
        } finally {
            deleteRecursively(stage);
        }
    }

    private static String pickBestAbiSplit(ZipFile zf, String[] abis) {
        if (abis != null) {
            for (String abi : abis) {
                String normalized = "config." + abi.replace('-', '_') + ".apk";
                if (zf.getEntry(normalized) != null) return normalized;
            }
        }
        for (String fallback : new String[]{"config.arm64_v8a.apk", "config.armeabi_v7a.apk", "config.x86_64.apk"}) {
            if (zf.getEntry(fallback) != null) return fallback;
        }
        return null;
    }

    private static byte[] findResourceCar(File baseApk, List<File> splitApks) throws IOException {
        List<File> search = new ArrayList<>();
        search.add(baseApk);
        search.addAll(splitApks);
        for (File f : search) {
            if (f == null || !f.isFile()) continue;
            try (ZipFile zf = new ZipFile(f)) {
                ZipEntry ze = zf.getEntry("assets/resource.car");
                if (ze != null) {
                    return readEntryBytes(zf, ze);
                }
            }
        }
        return null;
    }

    private static void writeApkEntriesFiltered(
            ZipFile srcZip,
            Set<String> seen,
            ApkSignerV2.AlignedZipWriter zOut,
            File workDir,
            byte[] overrideManifest,
            byte[] overrideArsc,
            byte[] overrideCar
    ) throws IOException {
        Enumeration<? extends ZipEntry> en = srcZip.entries();
        while (en.hasMoreElements()) {
            ZipEntry ze = en.nextElement();
            if (ze.isDirectory()) continue;
            String name = ze.getName();
            if (isSigEntry(name) || seen.contains(name)) {
                continue;
            }
            seen.add(name);

            if (overrideManifest != null && "AndroidManifest.xml".equals(name)) {
                zOut.writeEntryBytes(name, overrideManifest, false);
            } else if (overrideArsc != null && "resources.arsc".equals(name)) {
                zOut.writeEntryBytes(name, overrideArsc, true);
            } else if (overrideCar != null && "assets/resource.car".equals(name)) {
                zOut.writeEntryBytes(name, overrideCar, ze.getMethod() == ZipEntry.STORED);
            } else if ("AndroidManifest.xml".equals(name) || "resources.arsc".equals(name)) {
                // Skip split manifests/arscs when iterating split zips
                continue;
            } else {
                boolean mustStore = ze.getMethod() == ZipEntry.STORED || name.endsWith(".so");
                if (mustStore && ze.getSize() >= 0 && ze.getCrc() >= 0 && ze.getMethod() == ZipEntry.STORED) {
                    try (InputStream in = srcZip.getInputStream(ze)) {
                        zOut.writeStoredStream(name, in, ze.getSize(), (int) ze.getCrc());
                    }
                } else {
                    try (InputStream in = srcZip.getInputStream(ze)) {
                        zOut.writeStreamEntry(name, in, mustStore, workDir);
                    }
                }
            }
        }
    }

    private static boolean isSigEntry(String name) {
        if ("stamp-cert-sha256".equals(name)) return true;
        if (name.startsWith("META-INF/")) {
            String u = name.toUpperCase(Locale.US);
            return "META-INF/MANIFEST.MF".equals(u) || u.endsWith(".SF") || u.endsWith(".RSA") || u.endsWith(".DSA") || u.endsWith(".EC");
        }
        return false;
    }

    // --- AXML standalone manifest patcher (ports patch_manifest_standalone) ---
    public static byte[] patchManifestStandalone(byte[] axml) throws IOException {
        ByteBuffer bb = ByteBuffer.wrap(axml).order(ByteOrder.LITTLE_ENDIAN);
        int rtype = bb.getShort(0) & 0xFFFF;
        int rhsz = bb.getShort(2) & 0xFFFF;
        int rcsz = bb.getInt(4);
        if (rtype != 0x0003 || rhsz != 8 || rcsz != axml.length) {
            throw new IOException("Invalid AXML header");
        }

        ByteArrayOutputStream out = new ByteArrayOutputStream(axml.length);
        out.write(axml, 0, 8);
        List<String> strings = Collections.emptyList();
        int[] resIds = new int[0];
        int pos = 8;
        boolean skipNextEndMetadata = false;

        Set<String> stripAttrs = new HashSet<>(Arrays.asList("requiredSplitTypes", "splitTypes", "isSplitRequired"));
        Set<Integer> stripRids = new HashSet<>(Arrays.asList(0x0101064E, 0x0101064F, 0x01010591));
        Set<String> stripMetaNames = new HashSet<>(Arrays.asList(
                "com.android.vending.splits.required",
                "com.android.vending.splits",
                "com.android.vending.derived.apk.id"
        ));

        while (pos + 8 <= axml.length) {
            int ctype = bb.getShort(pos) & 0xFFFF;
            int hsz = bb.getShort(pos + 2) & 0xFFFF;
            int csz = bb.getInt(pos + 4);

            if (skipNextEndMetadata) {
                if (ctype != 0x0103) {
                    throw new IOException("Expected END_ELEMENT after stripped meta-data, got 0x" + Integer.toHexString(ctype));
                }
                skipNextEndMetadata = false;
                pos += csz;
                continue;
            }

            if (ctype == 0x0001) {
                strings = readStringPool(axml, pos);
                out.write(axml, pos, csz);
            } else if (ctype == 0x0180) {
                int cnt = (csz - hsz) / 4;
                resIds = new int[cnt];
                for (int i = 0; i < cnt; i++) {
                    resIds[i] = bb.getInt(pos + hsz + 4 * i);
                }
                out.write(axml, pos, csz);
            } else if (ctype == 0x0102) {
                int nameIdx = bb.getInt(pos + 20);
                int attrStart = bb.getShort(pos + 24) & 0xFFFF;
                int attrSz = bb.getShort(pos + 26) & 0xFFFF;
                int attrCnt = bb.getShort(pos + 28) & 0xFFFF;
                String tag = strings.get(nameIdx);

                if ("manifest".equals(tag)) {
                    ByteArrayOutputStream keptAttrs = new ByteArrayOutputStream();
                    int keptCnt = 0;
                    for (int i = 0; i < attrCnt; i++) {
                        int ao = pos + 16 + attrStart + i * attrSz;
                        int anameIdx = bb.getInt(ao + 4);
                        String aname = strings.get(anameIdx);
                        int rid = anameIdx < resIds.length ? resIds[anameIdx] : 0;
                        if (stripAttrs.contains(aname) || stripRids.contains(rid)) {
                            continue;
                        }
                        keptAttrs.write(axml, ao, attrSz);
                        keptCnt++;
                    }
                    int headLen = 16 + attrStart;
                    int tailOff = pos + headLen + attrCnt * attrSz;
                    int tailLen = (pos + csz) - tailOff;
                    ByteArrayOutputStream newChunk = new ByteArrayOutputStream(headLen + keptAttrs.size() + tailLen);
                    newChunk.write(axml, pos, headLen);
                    newChunk.write(keptAttrs.toByteArray());
                    newChunk.write(axml, tailOff, tailLen);
                    byte[] ncBytes = newChunk.toByteArray();
                    ByteBuffer ncBb = ByteBuffer.wrap(ncBytes).order(ByteOrder.LITTLE_ENDIAN);
                    ncBb.putInt(4, ncBytes.length);
                    ncBb.putShort(28, (short) keptCnt);
                    out.write(ncBytes);
                } else if ("meta-data".equals(tag)) {
                    boolean drop = false;
                    for (int i = 0; i < attrCnt; i++) {
                        int ao = pos + 16 + attrStart + i * attrSz;
                        int anameIdx = bb.getInt(ao + 4);
                        int atype = (bb.get(ao + 15) & 0xFF);
                        int adata = bb.getInt(ao + 16);
                        if ("name".equals(strings.get(anameIdx)) && atype == 3 && adata >= 0 && adata < strings.size()
                                && stripMetaNames.contains(strings.get(adata))) {
                            drop = true;
                            break;
                        }
                    }
                    if (drop) {
                        skipNextEndMetadata = true;
                    } else {
                        out.write(axml, pos, csz);
                    }
                } else {
                    out.write(axml, pos, csz);
                }
            } else {
                out.write(axml, pos, csz);
            }
            pos += csz;
        }
        byte[] result = out.toByteArray();
        ByteBuffer.wrap(result).order(ByteOrder.LITTLE_ENDIAN).putInt(4, result.length);
        return result;
    }

    private static List<String> readStringPool(byte[] buf, int pos) {
        ByteBuffer bb = ByteBuffer.wrap(buf).order(ByteOrder.LITTLE_ENDIAN);
        int hsz = bb.getShort(pos + 2) & 0xFFFF;
        int scount = bb.getInt(pos + 8);
        int flags = bb.getInt(pos + 16);
        int sstart = bb.getInt(pos + 20);
        boolean utf8 = (flags & 0x100) != 0;
        int base = pos + sstart;
        List<String> out = new ArrayList<>(scount);
        for (int i = 0; i < scount; i++) {
            int o = bb.getInt(pos + hsz + 4 * i);
            int p = base + o;
            if (utf8) {
                int b0 = buf[p] & 0xFF;
                p += ((b0 & 0x80) != 0) ? 2 : 1;
                int b1 = buf[p] & 0xFF;
                int slen;
                if ((b1 & 0x80) != 0) {
                    slen = ((b1 & 0x7F) << 8) | (buf[p + 1] & 0xFF);
                    p += 2;
                } else {
                    slen = b1;
                    p += 1;
                }
                out.add(new String(buf, p, slen, StandardCharsets.UTF_8));
            } else {
                int ulen = bb.getShort(p) & 0xFFFF;
                p += 2;
                if ((ulen & 0x8000) != 0) {
                    ulen = ((ulen & 0x7FFF) << 16) | (bb.getShort(p) & 0xFFFF);
                    p += 2;
                }
                out.add(new String(buf, p, ulen * 2, StandardCharsets.UTF_16LE));
            }
        }
        return out;
    }

    // --- ARSC Merger (ports merge_arsc) ---
    private static final class ParsedArsc {
        byte[] tableHdr;
        List<String> gstrs;
        int gflags;
        byte[] pkgHdr;
        byte[] typeStrsRaw;
        List<String> kstrs;
        int kflags;
        List<byte[]> chunks = new ArrayList<>();
    }

    private static ParsedArsc parseArscPackage(byte[] arsc) throws IOException {
        ByteBuffer bb = ByteBuffer.wrap(arsc).order(ByteOrder.LITTLE_ENDIAN);
        int ttype = bb.getShort(0) & 0xFFFF;
        int thsz = bb.getShort(2) & 0xFFFF;
        int tcsz = bb.getInt(4);
        int pkgCnt = bb.getInt(8);
        if (ttype != 0x0002 || tcsz != arsc.length || pkgCnt != 1) {
            throw new IOException("Unsupported resources.arsc table header");
        }
        int pos = thsz;
        ParsedArsc pa = new ParsedArsc();
        pa.tableHdr = Arrays.copyOfRange(arsc, 0, thsz);
        pa.gstrs = readStringPool(arsc, pos);
        pa.gflags = bb.getInt(pos + 16);
        pos += bb.getInt(pos + 4);

        int ptype = bb.getShort(pos) & 0xFFFF;
        int phsz = bb.getShort(pos + 2) & 0xFFFF;
        int pcsz = bb.getInt(pos + 4);
        if (ptype != 0x0200 || pos + pcsz != arsc.length) {
            throw new IOException("Unsupported resources.arsc package chunk");
        }
        pa.pkgHdr = Arrays.copyOfRange(arsc, pos, pos + phsz);
        int p2 = pos + phsz;
        int tcszPool = bb.getInt(p2 + 4);
        pa.typeStrsRaw = Arrays.copyOfRange(arsc, p2, p2 + tcszPool);
        p2 += tcszPool;
        pa.kstrs = readStringPool(arsc, p2);
        pa.kflags = bb.getInt(p2 + 16);
        p2 += bb.getInt(p2 + 4);

        while (p2 + 8 <= pos + pcsz) {
            int s2 = bb.getInt(p2 + 4);
            pa.chunks.add(Arrays.copyOfRange(arsc, p2, p2 + s2));
            p2 += s2;
        }
        return pa;
    }

    public static byte[] mergeArsc(byte[] baseArsc, List<byte[]> splitArscs) throws IOException {
        if (splitArscs == null || splitArscs.isEmpty()) {
            return baseArsc;
        }
        ParsedArsc base = parseArscPackage(baseArsc);
        List<String> baseG = new ArrayList<>(base.gstrs);
        List<String> baseK = new ArrayList<>(base.kstrs);
        Map<String, Integer> gMap = new HashMap<>(baseG.size() * 2);
        for (int i = 0; i < baseG.size(); i++) gMap.put(baseG.get(i), i);
        Map<String, Integer> kMap = new HashMap<>(baseK.size() * 2);
        for (int i = 0; i < baseK.size(); i++) kMap.put(baseK.get(i), i);

        Map<Integer, Integer> specEcntByTid = new HashMap<>();
        Map<Integer, byte[]> specBufByTid = new HashMap<>();
        List<byte[]> outChunks = new ArrayList<>();
        for (byte[] raw : base.chunks) {
            byte[] mut = raw.clone();
            outChunks.add(mut);
            int ctype = ByteBuffer.wrap(mut).order(ByteOrder.LITTLE_ENDIAN).getShort(0) & 0xFFFF;
            if (ctype == 0x0202) {
                int tid = mut[8] & 0xFF;
                int ecnt = ByteBuffer.wrap(mut).order(ByteOrder.LITTLE_ENDIAN).getInt(12);
                specEcntByTid.put(tid, ecnt);
                specBufByTid.put(tid, mut);
            }
        }

        for (byte[] spBytes : splitArscs) {
            ParsedArsc sp = parseArscPackage(spBytes);
            int[] gRemap = new int[sp.gstrs.size()];
            for (int i = 0; i < sp.gstrs.size(); i++) gRemap[i] = getOrAdd(baseG, gMap, sp.gstrs.get(i));
            int[] kRemap = new int[sp.kstrs.size()];
            for (int i = 0; i < sp.kstrs.size(); i++) kRemap[i] = getOrAdd(baseK, kMap, sp.kstrs.get(i));

            for (byte[] raw : sp.chunks) {
                ByteBuffer bb = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN);
                int ctype = bb.getShort(0) & 0xFFFF;
                int hsz = bb.getShort(2) & 0xFFFF;
                if (ctype == 0x0202) {
                    int tid = raw[8] & 0xFF;
                    int spEcnt = bb.getInt(12);
                    byte[] baseSpec = specBufByTid.get(tid);
                    if (baseSpec == null) continue;
                    ByteBuffer baseBb = ByteBuffer.wrap(baseSpec).order(ByteOrder.LITTLE_ENDIAN);
                    for (int i = 0; i < spEcnt; i++) {
                        int bf = baseBb.getInt(16 + 4 * i);
                        int sf = bb.getInt(16 + 4 * i);
                        baseBb.putInt(16 + 4 * i, bf | sf);
                    }
                } else if (ctype == 0x0201) {
                    int tid = raw[8] & 0xFF;
                    int tflags = raw[9] & 0xFF;
                    int spEcnt = bb.getInt(12);
                    int entriesStart = bb.getInt(16);
                    Integer baseEcntObj = specEcntByTid.get(tid);
                    if (baseEcntObj == null) {
                        outChunks.add(raw.clone());
                        continue;
                    }
                    int baseEcnt = baseEcntObj;
                    byte[] edata = Arrays.copyOfRange(raw, entriesStart, raw.length);
                    ByteBuffer edBb = ByteBuffer.wrap(edata).order(ByteOrder.LITTLE_ENDIAN);

                    if ((tflags & 0x01) != 0) {
                        // Sparse type chunk: array of (u16 idx, u16 off4)
                        int[] sparseOffs = new int[spEcnt];
                        for (int i = 0; i < spEcnt; i++) {
                            int pair = bb.getInt(hsz + 4 * i);
                            int off4 = (pair >>> 16) & 0xFFFF;
                            sparseOffs[i] = off4 * 4;
                        }
                        for (int off : sparseOffs) {
                            remapArscEntry(edBb, off, kRemap, gRemap);
                        }
                        byte[] nc = raw.clone();
                        System.arraycopy(edata, 0, nc, entriesStart, edata.length);
                        outChunks.add(nc);
                    } else {
                        int[] offs = new int[spEcnt];
                        for (int i = 0; i < spEcnt; i++) {
                            offs[i] = bb.getInt(hsz + 4 * i);
                            if (offs[i] != -1) {
                                remapArscEntry(edBb, offs[i], kRemap, gRemap);
                            }
                        }
                        int newEntriesStart = hsz + 4 * baseEcnt;
                        byte[] newChunk = new byte[newEntriesStart + edata.length];
                        System.arraycopy(raw, 0, newChunk, 0, hsz);
                        ByteBuffer ncBb = ByteBuffer.wrap(newChunk).order(ByteOrder.LITTLE_ENDIAN);
                        for (int i = 0; i < baseEcnt; i++) {
                            ncBb.putInt(hsz + 4 * i, i < spEcnt ? offs[i] : -1);
                        }
                        System.arraycopy(edata, 0, newChunk, newEntriesStart, edata.length);
                        ncBb.putInt(4, newChunk.length);
                        ncBb.putInt(12, baseEcnt);
                        ncBb.putInt(16, newEntriesStart);
                        outChunks.add(newChunk);
                    }
                } else {
                    outChunks.add(raw.clone());
                }
            }
        }

        byte[] newGpool = serializeResStringPool(baseG, base.gflags);
        byte[] newKpool = serializeResStringPool(baseK, base.kflags);

        ByteArrayOutputStream pkgBody = new ByteArrayOutputStream();
        pkgBody.write(base.typeStrsRaw);
        pkgBody.write(newKpool);
        for (byte[] ch : outChunks) pkgBody.write(ch);
        byte[] pkgBodyBytes = pkgBody.toByteArray();

        byte[] pkgHdr = base.pkgHdr.clone();
        int pkgTotal = pkgHdr.length + pkgBodyBytes.length;
        ByteBuffer.wrap(pkgHdr).order(ByteOrder.LITTLE_ENDIAN).putInt(4, pkgTotal);

        byte[] tableHdr = base.tableHdr.clone();
        int totalSz = tableHdr.length + newGpool.length + pkgTotal;
        ByteBuffer.wrap(tableHdr).order(ByteOrder.LITTLE_ENDIAN).putInt(4, totalSz);

        ByteArrayOutputStream finalOut = new ByteArrayOutputStream(totalSz);
        finalOut.write(tableHdr);
        finalOut.write(newGpool);
        finalOut.write(pkgHdr);
        finalOut.write(pkgBodyBytes);
        return finalOut.toByteArray();
    }

    private static void remapArscEntry(ByteBuffer edBb, int off, int[] kRemap, int[] gRemap) {
        int esize = edBb.getShort(off) & 0xFFFF;
        int eflags = edBb.getShort(off + 2) & 0xFFFF;
        int keyIdx = edBb.getInt(off + 4);
        if (keyIdx >= 0 && keyIdx < kRemap.length) {
            edBb.putInt(off + 4, kRemap[keyIdx]);
        }
        if ((eflags & 0x0001) == 0) {
            int dtype = edBb.get(off + esize + 3) & 0xFF;
            int vdata = edBb.getInt(off + esize + 4);
            if (dtype == 0x03 && vdata >= 0 && vdata < gRemap.length) {
                edBb.putInt(off + esize + 4, gRemap[vdata]);
            }
        } else {
            int count = edBb.getInt(off + 12);
            int mpos = off + esize;
            for (int i = 0; i < count; i++) {
                int dtype = edBb.get(mpos + 7) & 0xFF;
                int vdata = edBb.getInt(mpos + 8);
                if (dtype == 0x03 && vdata >= 0 && vdata < gRemap.length) {
                    edBb.putInt(mpos + 8, gRemap[vdata]);
                }
                mpos += 12;
            }
        }
    }

    private static int getOrAdd(List<String> list, Map<String, Integer> map, String s) {
        Integer idx = map.get(s);
        if (idx == null) {
            idx = list.size();
            list.add(s);
            map.put(s, idx);
        }
        return idx;
    }

    private static byte[] serializeResStringPool(List<String> strs, int flags) throws IOException {
        int[] offs = new int[strs.size()];
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        for (int i = 0; i < strs.size(); i++) {
            offs[i] = data.size();
            String s = strs.get(i);
            byte[] u8 = s.getBytes(StandardCharsets.UTF_8);
            int u16Len = s.getBytes(StandardCharsets.UTF_16LE).length / 2;
            writeEncLenUtf8(data, u16Len);
            writeEncLenUtf8(data, u8.length);
            data.write(u8);
            data.write(0);
        }
        while (data.size() % 4 != 0) data.write(0);
        int hsz = 28;
        int sstart = hsz + 4 * strs.size();
        int csz = sstart + data.size();
        byte[] hdr = new byte[sstart];
        ByteBuffer bb = ByteBuffer.wrap(hdr).order(ByteOrder.LITTLE_ENDIAN);
        bb.putShort((short) 0x0001);
        bb.putShort((short) hsz);
        bb.putInt(csz);
        bb.putInt(strs.size());
        bb.putInt(0);
        bb.putInt(flags);
        bb.putInt(sstart);
        bb.putInt(0);
        for (int i = 0; i < offs.length; i++) {
            bb.putInt(hsz + 4 * i, offs[i]);
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream(csz);
        out.write(hdr);
        out.write(data.toByteArray());
        return out.toByteArray();
    }

    private static void writeEncLenUtf8(ByteArrayOutputStream bos, int n) {
        if (n < 0x80) {
            bos.write(n);
        } else {
            bos.write(((n >>> 8) & 0x7F) | 0x80);
            bos.write(n & 0xFF);
        }
    }

    private static byte[] readEntryBytes(ZipFile zf, ZipEntry ze) throws IOException {
        try (InputStream in = zf.getInputStream(ze)) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream((int) Math.max(4096, ze.getSize()));
            byte[] buf = new byte[16384];
            int n;
            while ((n = in.read(buf)) > 0) bos.write(buf, 0, n);
            return bos.toByteArray();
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

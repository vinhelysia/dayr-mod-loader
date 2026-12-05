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
    public static final String OFFICIAL_PACKAGE = "com.gm_shaber.dayr";
    public static final String OFFICIAL_PREMIUM_PACKAGE = "com.gm_shaber.dayrpremium";
    public static final String CLONE_PACKAGE = "com.gm_shaber.dayr.offline";
    public static final String CLONE_APP_LABEL = "Geiger Offline";

    public interface ProgressCallback {
        void onProgress(int pct, String message);
    }

    public static final class PairipProtectedException extends IOException {
        public final String reason;

        public PairipProtectedException(String reason) {
            super("Google Play Pairip protection detected (" + reason
                    + "). Use the free survival package (com.gm_shaber.dayr) and enable Unlock Premium (Basic + Extra).");
            this.reason = reason;
        }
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
        return buildFromApkList(baseApk, splitApks, modloaderLu, mainNoGpgsLu, false, false, workDir, outSignedApk, signingMaterial, cb);
    }

    public static BuildReport buildFromApkList(
            File baseApk,
            List<File> splitApks,
            byte[] modloaderLu,
            byte[] mainNoGpgsLu,
            boolean infiniteCaps,
            File workDir,
            File outSignedApk,
            ApkSignerV2.SigningMaterial signingMaterial,
            ProgressCallback cb
    ) throws Exception {
        return buildFromApkList(baseApk, splitApks, modloaderLu, mainNoGpgsLu, infiniteCaps, false, workDir, outSignedApk, signingMaterial, cb);
    }

    public static BuildReport buildFromApkList(
            File baseApk,
            List<File> splitApks,
            byte[] modloaderLu,
            byte[] mainNoGpgsLu,
            boolean infiniteCaps,
            boolean unlockPremium,
            File workDir,
            File outSignedApk,
            ApkSignerV2.SigningMaterial signingMaterial,
            ProgressCallback cb
    ) throws Exception {
        return buildFromApkList(baseApk, splitApks, modloaderLu, mainNoGpgsLu, infiniteCaps, unlockPremium, null, workDir, outSignedApk, signingMaterial, cb);
    }

    public static BuildReport buildFromApkList(
            File baseApk,
            List<File> splitApks,
            byte[] modloaderLu,
            byte[] mainNoGpgsLu,
            boolean infiniteCaps,
            boolean unlockPremium,
            Map<String, byte[]> extraNativeLibs,
            File workDir,
            File outSignedApk,
            ApkSignerV2.SigningMaterial signingMaterial,
            ProgressCallback cb
    ) throws Exception {
        if (!workDir.exists()) {
            //noinspection ResultOfMethodCallIgnored
            workDir.mkdirs();
        }
        String pairipHit = detectPairipProtection(baseApk, splitApks);
        if (pairipHit != null) {
            throw new PairipProtectedException(pairipHit);
        }
        cb.onProgress(8, "Reading resource.car...");
        byte[] rawCar = findResourceCar(baseApk, splitApks);
        if (rawCar == null) {
            throw new IOException("assets/resource.car not found in selected game package");
        }

        StringBuilder patchLabel = new StringBuilder("Preparing Geiger Offline (ModLoader v4.0");
        if (infiniteCaps) patchLabel.append(" + Unlimited Caps");
        if (unlockPremium) patchLabel.append(" + Premium");
        patchLabel.append(")...");
        cb.onProgress(22, patchLabel.toString());
        CarPatcher.PatchResult patchRes = CarPatcher.patchCarBytes(rawCar, modloaderLu, mainNoGpgsLu, infiniteCaps, unlockPremium);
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
                    byte[] patchedManifest = patchManifestStandalone(readEntryBytes(zBase, manEntry), CLONE_PACKAGE);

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
                        mergedArsc = mergeArsc(readEntryBytes(zBase, baseArscEntry), splitArscs, CLONE_PACKAGE, CLONE_APP_LABEL);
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

                    if (extraNativeLibs != null) {
                        for (Map.Entry<String, byte[]> ne : extraNativeLibs.entrySet()) {
                            String abi = ne.getKey();
                            byte[] soBytes = ne.getValue();
                            if (abi == null || soBytes == null || soBytes.length == 0) continue;
                            String targetEntry = "lib/" + abi + "/libplugin.dayr_native.so";
                            boolean hasCoronaAbi = seen.contains("lib/" + abi + "/libcorona.so")
                                    || seen.contains("lib/" + abi + "/liblua.so");
                            if (hasCoronaAbi && !seen.contains(targetEntry)) {
                                seen.add(targetEntry);
                                zOut.writeEntryBytes(targetEntry, soBytes, true);
                            }
                        }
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
        return buildFromXapkOrApkFile(sourceFile, preferredAbis, modloaderLu, mainNoGpgsLu, false, false, workDir, outSignedApk, signingMaterial, cb);
    }

    public static BuildReport buildFromXapkOrApkFile(
            File sourceFile,
            String[] preferredAbis,
            byte[] modloaderLu,
            byte[] mainNoGpgsLu,
            boolean infiniteCaps,
            File workDir,
            File outSignedApk,
            ApkSignerV2.SigningMaterial signingMaterial,
            ProgressCallback cb
    ) throws Exception {
        return buildFromXapkOrApkFile(sourceFile, preferredAbis, modloaderLu, mainNoGpgsLu, infiniteCaps, false, workDir, outSignedApk, signingMaterial, cb);
    }

    public static BuildReport buildFromXapkOrApkFile(
            File sourceFile,
            String[] preferredAbis,
            byte[] modloaderLu,
            byte[] mainNoGpgsLu,
            boolean infiniteCaps,
            boolean unlockPremium,
            File workDir,
            File outSignedApk,
            ApkSignerV2.SigningMaterial signingMaterial,
            ProgressCallback cb
    ) throws Exception {
        return buildFromXapkOrApkFile(sourceFile, preferredAbis, modloaderLu, mainNoGpgsLu, infiniteCaps, unlockPremium, null, workDir, outSignedApk, signingMaterial, cb);
    }

    public static BuildReport buildFromXapkOrApkFile(
            File sourceFile,
            String[] preferredAbis,
            byte[] modloaderLu,
            byte[] mainNoGpgsLu,
            boolean infiniteCaps,
            boolean unlockPremium,
            Map<String, byte[]> extraNativeLibs,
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
            try (ZipFile zf = new ZipFile(sourceFile)) {
                String baseEntryName = null;
                for (String candidate : new String[]{"com.gm_shaber.dayr.apk", "com.gm_shaber.dayrpremium.apk", "base.apk"}) {
                    if (zf.getEntry(candidate) != null) {
                        baseEntryName = candidate;
                        break;
                    }
                }
                if (baseEntryName == null) {
                    return buildFromApkList(sourceFile, Collections.emptyList(), modloaderLu, mainNoGpgsLu, infiniteCaps, unlockPremium, extraNativeLibs, workDir, outSignedApk, signingMaterial, cb);
                }

                // Extract base APK + matching splits from XAPK cleanly
                List<String> want = new ArrayList<>();
                want.add(baseEntryName);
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
                    if (baseEntryName.equals(entryName)) {
                        baseApk = dst;
                    } else {
                        splits.add(dst);
                    }
                }
                if (baseApk == null) {
                    throw new IOException(baseEntryName + " missing inside XAPK");
                }
                return buildFromApkList(baseApk, splits, modloaderLu, mainNoGpgsLu, infiniteCaps, unlockPremium, extraNativeLibs, workDir, outSignedApk, signingMaterial, cb);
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

    public static boolean hasPairipProtection(String sourceDir, String[] splitSourceDirs) {
        if (sourceDir == null || sourceDir.isEmpty()) {
            return false;
        }
        File base = new File(sourceDir);
        if (!base.isFile() || !base.canRead()) {
            return false;
        }
        List<File> splits = new ArrayList<>();
        if (splitSourceDirs != null) {
            for (String sp : splitSourceDirs) {
                if (sp != null && !sp.isEmpty()) {
                    File f = new File(sp);
                    if (f.isFile() && f.canRead()) {
                        splits.add(f);
                    }
                }
            }
        }
        try {
            return detectPairipProtection(base, splits) != null;
        } catch (IOException e) {
            return false;
        }
    }

    public static String detectPairipProtection(File baseApk, List<File> splitApks) throws IOException {
        List<File> apks = new ArrayList<>();
        if (baseApk != null && baseApk.isFile()) {
            apks.add(baseApk);
        }
        if (splitApks != null) {
            for (File f : splitApks) {
                if (f != null && f.isFile() && !f.equals(baseApk)) {
                    apks.add(f);
                }
            }
        }
        for (File apk : apks) {
            try (ZipFile zf = new ZipFile(apk)) {
                Enumeration<? extends ZipEntry> en = zf.entries();
                while (en.hasMoreElements()) {
                    ZipEntry ze = en.nextElement();
                    if (ze.isDirectory()) continue;
                    String lower = ze.getName().toLowerCase(Locale.US);
                    if (lower.contains("libpairipcore.so")
                            || lower.startsWith("assets/pairip/")
                            || lower.contains("/pairip/")) {
                        return "native/asset marker: " + ze.getName();
                    }
                }
                ZipEntry man = zf.getEntry("AndroidManifest.xml");
                if (man != null) {
                    String hit = findPairipManifestMarker(readEntryBytes(zf, man));
                    if (hit != null) {
                        return "manifest marker: " + hit;
                    }
                }
            }
        }
        return null;
    }

    private static String findPairipManifestMarker(byte[] axml) {
        if (axml == null || axml.length < 16) {
            return null;
        }
        ByteBuffer bb = ByteBuffer.wrap(axml).order(ByteOrder.LITTLE_ENDIAN);
        int rtype = bb.getShort(0) & 0xFFFF;
        int rhsz = bb.getShort(2) & 0xFFFF;
        int rcsz = bb.getInt(4);
        if (rtype != 0x0003 || rhsz != 8 || rcsz != axml.length) {
            return null;
        }
        int pos = 8;
        while (pos + 8 <= axml.length) {
            int ctype = bb.getShort(pos) & 0xFFFF;
            int csz = bb.getInt(pos + 4);
            if (csz < 8 || pos + csz > axml.length) {
                break;
            }
            if (ctype == 0x0001) {
                List<String> strs = readStringPool(axml, pos);
                for (String s : strs) {
                    if (s == null || s.isEmpty()) continue;
                    String lower = s.toLowerCase(Locale.US);
                    if (OFFICIAL_PREMIUM_PACKAGE.equals(s)
                            || lower.startsWith("com.pairip.")
                            || lower.contains("pairip")
                            || s.contains("LicenseActivity")) {
                        return s;
                    }
                }
                break;
            }
            pos += csz;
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

    // --- AXML standalone manifest patcher + package cloner ---
    public static byte[] patchManifestStandalone(byte[] axml) throws IOException {
        return patchManifestStandalone(axml, null);
    }

    public static byte[] patchManifestStandalone(byte[] axml, String targetPackage) throws IOException {
        ByteBuffer bb = ByteBuffer.wrap(axml).order(ByteOrder.LITTLE_ENDIAN);
        int rtype = bb.getShort(0) & 0xFFFF;
        int rhsz = bb.getShort(2) & 0xFFFF;
        int rcsz = bb.getInt(4);
        if (rtype != 0x0003 || rhsz != 8 || rcsz != axml.length) {
            throw new IOException("Invalid AXML header");
        }

        List<String> origStrings = Collections.emptyList();
        int poolFlags = 0;
        int[] resIds = new int[0];
        String origPackage = null;
        int pos = 8;

        while (pos + 8 <= axml.length) {
            int ctype = bb.getShort(pos) & 0xFFFF;
            int hsz = bb.getShort(pos + 2) & 0xFFFF;
            int csz = bb.getInt(pos + 4);
            if (ctype == 0x0001) {
                origStrings = readStringPool(axml, pos);
                poolFlags = bb.getInt(pos + 16);
            } else if (ctype == 0x0180) {
                int cnt = (csz - hsz) / 4;
                resIds = new int[cnt];
                for (int i = 0; i < cnt; i++) {
                    resIds[i] = bb.getInt(pos + hsz + 4 * i);
                }
            } else if (ctype == 0x0102) {
                int nameIdx = bb.getInt(pos + 20);
                String tag = nameIdx >= 0 && nameIdx < origStrings.size() ? origStrings.get(nameIdx) : "";
                if ("manifest".equals(tag)) {
                    int attrStart = bb.getShort(pos + 24) & 0xFFFF;
                    int attrSz = bb.getShort(pos + 26) & 0xFFFF;
                    int attrCnt = bb.getShort(pos + 28) & 0xFFFF;
                    for (int i = 0; i < attrCnt; i++) {
                        int ao = pos + 16 + attrStart + i * attrSz;
                        int anameIdx = bb.getInt(ao + 4);
                        String aname = anameIdx >= 0 && anameIdx < origStrings.size() ? origStrings.get(anameIdx) : "";
                        int atype = bb.get(ao + 15) & 0xFF;
                        int adata = bb.getInt(ao + 16);
                        if ("package".equals(aname) && atype == 0x03 && adata >= 0 && adata < origStrings.size()) {
                            origPackage = origStrings.get(adata);
                            break;
                        }
                    }
                    break;
                }
            }
            pos += csz;
        }

        boolean doClone = targetPackage != null
                && !targetPackage.isEmpty()
                && origPackage != null
                && !origPackage.isEmpty()
                && !origPackage.equals(targetPackage);
        List<String> newStrings = new ArrayList<>(origStrings);
        Map<String, Integer> appendedIdxByVal = new HashMap<>();

        ByteArrayOutputStream chunksAfterPool = new ByteArrayOutputStream(axml.length);
        byte[] rebuiltPool = null;
        pos = 8;
        boolean skipNextEndMetadata = false;

        Set<String> stripAttrs = new HashSet<>(Arrays.asList("requiredSplitTypes", "splitTypes", "isSplitRequired"));
        Set<Integer> stripRids = new HashSet<>(Arrays.asList(0x0101064E, 0x0101064F, 0x01010591));
        Set<String> stripMetaNames = new HashSet<>(Arrays.asList(
                "com.android.vending.splits.required",
                "com.android.vending.splits",
                "com.android.vending.derived.apk.id"
        ));
        Set<String> stripProviderNames = new HashSet<>(Arrays.asList(
                "com.google.android.gms.games.provider.PlayGamesInitProvider",
                "com.my.target.common.MyTargetContentProvider",
                "com.yandex.mobile.ads.core.initializer.MobileAdsInitializeProvider",
                "com.facebook.internal.FacebookInitProvider",
                "com.applovin.sdk.AppLovinInitProvider",
                "io.appmetrica.analytics.internal.PreloadInfoContentProvider",
                "com.google.android.gms.ads.MobileAdsInitProvider",
                "com.adjust.sdk.SystemLifecycleContentProvider"
        ));

        final int RID_LARGE_HEAP = 0x0101035A;
        int largeHeapIdx = -1;
        boolean poolMutated = doClone;
        for (int i = 0; i < resIds.length; i++) {
            if (resIds[i] == RID_LARGE_HEAP) {
                largeHeapIdx = i;
                break;
            }
        }
        if (largeHeapIdx < 0) {
            for (int i = 0; i < resIds.length && i < newStrings.size(); i++) {
                if (stripRids.contains(resIds[i])) {
                    largeHeapIdx = i;
                    resIds[i] = RID_LARGE_HEAP;
                    newStrings.set(i, "largeHeap");
                    poolMutated = true;
                    break;
                }
            }
        }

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
                if (!poolMutated) {
                    rebuiltPool = Arrays.copyOfRange(axml, pos, pos + csz);
                }
            } else if (ctype == 0x0180) {
                byte[] resChunk = Arrays.copyOfRange(axml, pos, pos + csz);
                ByteBuffer rbb = ByteBuffer.wrap(resChunk).order(ByteOrder.LITTLE_ENDIAN);
                for (int i = 0; i < resIds.length && (hsz + 4 * i + 4) <= resChunk.length; i++) {
                    rbb.putInt(hsz + 4 * i, resIds[i]);
                }
                chunksAfterPool.write(resChunk);
            } else if (ctype == 0x0102) {
                int nameIdx = bb.getInt(pos + 20);
                int attrStart = bb.getShort(pos + 24) & 0xFFFF;
                int attrSz = bb.getShort(pos + 26) & 0xFFFF;
                int attrCnt = bb.getShort(pos + 28) & 0xFFFF;
                String tag = origStrings.get(nameIdx);

                if ("meta-data".equals(tag) || "provider".equals(tag)) {
                    boolean drop = false;
                    Set<String> targetSet = "meta-data".equals(tag) ? stripMetaNames : stripProviderNames;
                    for (int i = 0; i < attrCnt; i++) {
                        int ao = pos + 16 + attrStart + i * attrSz;
                        int anameIdx = bb.getInt(ao + 4);
                        int atype = (bb.get(ao + 15) & 0xFF);
                        int adata = bb.getInt(ao + 16);
                        if ("name".equals(origStrings.get(anameIdx)) && atype == 3 && adata >= 0 && adata < origStrings.size()
                                && targetSet.contains(origStrings.get(adata))) {
                            int nextOff = pos + csz;
                            if (nextOff + 8 <= axml.length && (bb.getShort(nextOff) & 0xFFFF) == 0x0103) {
                                drop = true;
                            }
                            break;
                        }
                    }
                    if (drop) {
                        skipNextEndMetadata = true;
                        pos += csz;
                        continue;
                    }
                }

                boolean isAppTag = "application".equals(tag) && attrSz == 20 && largeHeapIdx >= 0;
                int androidNsIdx = -1;
                boolean hasLargeHeapAttr = false;
                if (isAppTag) {
                    for (int i = 0; i < attrCnt; i++) {
                        int ao = pos + 16 + attrStart + i * attrSz;
                        int ns = bb.getInt(ao);
                        int anIdx = bb.getInt(ao + 4);
                        int rid = (anIdx >= 0 && anIdx < resIds.length) ? resIds[anIdx] : 0;
                        if (rid != 0 && ns >= 0 && androidNsIdx < 0) {
                            androidNsIdx = ns;
                        }
                        if (rid == RID_LARGE_HEAP) {
                            hasLargeHeapAttr = true;
                        }
                    }
                }
                boolean insertedLargeHeap = false;

                ByteArrayOutputStream keptAttrs = new ByteArrayOutputStream((attrCnt + 1) * attrSz);
                int keptCnt = 0;
                for (int i = 0; i < attrCnt; i++) {
                    int ao = pos + 16 + attrStart + i * attrSz;
                    int anameIdx = bb.getInt(ao + 4);
                    String aname = origStrings.get(anameIdx);
                    int rid = anameIdx < resIds.length ? resIds[anameIdx] : 0;
                    if ("manifest".equals(tag) && (stripAttrs.contains(aname) || stripRids.contains(rid))) {
                        continue;
                    }
                    if (isAppTag && !hasLargeHeapAttr && !insertedLargeHeap && androidNsIdx >= 0
                            && (rid == 0 || (rid & 0xFFFFFFFFL) > (RID_LARGE_HEAP & 0xFFFFFFFFL))) {
                        byte[] lhAttr = new byte[20];
                        ByteBuffer lhb = ByteBuffer.wrap(lhAttr).order(ByteOrder.LITTLE_ENDIAN);
                        lhb.putInt(0, androidNsIdx);
                        lhb.putInt(4, largeHeapIdx);
                        lhb.putInt(8, -1);
                        lhb.putShort(12, (short) 8);
                        lhb.put(14, (byte) 0);
                        lhb.put(15, (byte) 0x12);
                        lhb.putInt(16, -1);
                        keptAttrs.write(lhAttr);
                        keptCnt++;
                        insertedLargeHeap = true;
                    }
                    byte[] attrBytes = Arrays.copyOfRange(axml, ao, ao + attrSz);
                    if (isAppTag && rid == RID_LARGE_HEAP) {
                        ByteBuffer lhb = ByteBuffer.wrap(attrBytes).order(ByteOrder.LITTLE_ENDIAN);
                        lhb.putInt(8, -1);
                        lhb.put(15, (byte) 0x12);
                        lhb.putInt(16, -1);
                    }
                    if (doClone && attrSz >= 20) {
                        ByteBuffer ab = ByteBuffer.wrap(attrBytes).order(ByteOrder.LITTLE_ENDIAN);
                        int atype = ab.get(15) & 0xFF;
                        int adata = ab.getInt(16);
                        if (atype == 0x03 && adata >= 0 && adata < origStrings.size()) {
                            String curVal = origStrings.get(adata);
                            String nextVal = rewriteManifestAttrValue(tag, aname, rid, curVal, origPackage, targetPackage);
                            if (nextVal != null && !nextVal.equals(curVal)) {
                                Integer nIdx = appendedIdxByVal.get(nextVal);
                                if (nIdx == null) {
                                    nIdx = newStrings.size();
                                    newStrings.add(nextVal);
                                    appendedIdxByVal.put(nextVal, nIdx);
                                }
                                if (ab.getInt(8) != -1) {
                                    ab.putInt(8, nIdx);
                                }
                                ab.putInt(16, nIdx);
                            }
                        }
                    }
                    keptAttrs.write(attrBytes);
                    keptCnt++;
                }
                if (isAppTag && !hasLargeHeapAttr && !insertedLargeHeap && androidNsIdx >= 0) {
                    byte[] lhAttr = new byte[20];
                    ByteBuffer lhb = ByteBuffer.wrap(lhAttr).order(ByteOrder.LITTLE_ENDIAN);
                    lhb.putInt(0, androidNsIdx);
                    lhb.putInt(4, largeHeapIdx);
                    lhb.putInt(8, -1);
                    lhb.putShort(12, (short) 8);
                    lhb.put(14, (byte) 0);
                    lhb.put(15, (byte) 0x12);
                    lhb.putInt(16, -1);
                    keptAttrs.write(lhAttr);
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
                chunksAfterPool.write(ncBytes);
            } else {
                chunksAfterPool.write(axml, pos, csz);
            }
            pos += csz;
        }

        if (poolMutated) {
            rebuiltPool = serializeResStringPool(newStrings, poolFlags & ~0x01);
        }
        if (rebuiltPool == null) {
            throw new IOException("AXML string pool missing");
        }

        byte[] rest = chunksAfterPool.toByteArray();
        byte[] result = new byte[8 + rebuiltPool.length + rest.length];
        System.arraycopy(axml, 0, result, 0, 8);
        System.arraycopy(rebuiltPool, 0, result, 8, rebuiltPool.length);
        System.arraycopy(rest, 0, result, 8 + rebuiltPool.length, rest.length);
        ByteBuffer.wrap(result).order(ByteOrder.LITTLE_ENDIAN).putInt(4, result.length);
        return result;
    }

    private static String rewriteManifestAttrValue(
            String tag,
            String aname,
            int rid,
            String val,
            String origPackage,
            String targetPackage
    ) {
        if ("manifest".equals(tag) && "package".equals(aname)) {
            return targetPackage;
        }
        if ("application".equals(tag) || "activity".equals(tag) || "activity-alias".equals(tag)
                || "service".equals(tag) || "receiver".equals(tag) || "provider".equals(tag)) {
            if ((rid == 0x01010003 || "name".equals(aname)) && val.startsWith(".")) {
                return origPackage + val;
            }
            if ("activity-alias".equals(tag) && (rid == 0x01010402 || "targetActivity".equals(aname))
                    && val.startsWith(".")) {
                return origPackage + val;
            }
            if ("provider".equals(tag) && (rid == 0x01010018 || "authorities".equals(aname))) {
                String[] parts = val.split(";");
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < parts.length; i++) {
                    if (i > 0) sb.append(';');
                    String p = parts[i].trim();
                    if (p.contains(origPackage)) {
                        sb.append(p.replace(origPackage, targetPackage));
                    } else if (!p.isEmpty()) {
                        sb.append(targetPackage).append('.').append(p);
                    }
                }
                return sb.toString();
            }
            return null;
        }
        if (("permission".equals(tag) || "uses-permission".equals(tag)
                || "uses-permission-sdk-23".equals(tag) || "permission-tree".equals(tag)
                || "permission-group".equals(tag))
                && (rid == 0x01010003 || "name".equals(aname))) {
            if (val.equals(origPackage)) {
                return targetPackage;
            }
            if (val.startsWith(origPackage + ".")) {
                return targetPackage + val.substring(origPackage.length());
            }
            return null;
        }
        if ("data".equals(tag) && (rid == 0x01010028 || "host".equals(aname))) {
            if (val.equals(origPackage) || val.endsWith("." + origPackage) || val.startsWith(origPackage + ".")) {
                return val.replace(origPackage, targetPackage);
            }
        }
        return null;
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
        return mergeArsc(baseArsc, splitArscs, null, null);
    }

    public static byte[] mergeArsc(
            byte[] baseArsc,
            List<byte[]> splitArscs,
            String targetPackage,
            String targetAppLabel
    ) throws IOException {
        boolean hasSplits = splitArscs != null && !splitArscs.isEmpty();
        boolean hasClone = (targetPackage != null && !targetPackage.isEmpty())
                || (targetAppLabel != null && !targetAppLabel.isEmpty());
        if (!hasSplits && !hasClone) {
            return baseArsc;
        }
        ParsedArsc base = parseArscPackage(baseArsc);
        List<String> baseG = new ArrayList<>(base.gstrs);
        if (targetAppLabel != null && !targetAppLabel.isEmpty()) {
            for (int i = 0; i < baseG.size(); i++) {
                String g = baseG.get(i);
                if ("Day R Survival".equals(g) || "Day R Premium".equals(g)) {
                    baseG.set(i, targetAppLabel);
                }
            }
        }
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

        if (splitArscs != null) {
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
        }

        byte[] newGpool = serializeResStringPool(baseG, base.gflags & ~0x01);
        byte[] newKpool = serializeResStringPool(baseK, base.kflags);

        ByteArrayOutputStream pkgBody = new ByteArrayOutputStream();
        pkgBody.write(base.typeStrsRaw);
        pkgBody.write(newKpool);
        for (byte[] ch : outChunks) pkgBody.write(ch);
        byte[] pkgBodyBytes = pkgBody.toByteArray();

        byte[] pkgHdr = base.pkgHdr.clone();
        if (targetPackage != null && !targetPackage.isEmpty() && pkgHdr.length >= 268) {
            byte[] pkgNameU16 = targetPackage.getBytes(StandardCharsets.UTF_16LE);
            if (pkgNameU16.length > 254) {
                throw new IOException("Target package name exceeds ARSC 127-char limit: " + targetPackage);
            }
            Arrays.fill(pkgHdr, 12, 268, (byte) 0);
            System.arraycopy(pkgNameU16, 0, pkgHdr, 12, pkgNameU16.length);
        }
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
        boolean utf8 = (flags & 0x100) != 0;
        int[] offs = new int[strs.size()];
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        for (int i = 0; i < strs.size(); i++) {
            offs[i] = data.size();
            String s = strs.get(i);
            byte[] u16 = s.getBytes(StandardCharsets.UTF_16LE);
            int u16Len = u16.length / 2;
            if (utf8) {
                byte[] u8 = s.getBytes(StandardCharsets.UTF_8);
                writeEncLenUtf8(data, u16Len);
                writeEncLenUtf8(data, u8.length);
                data.write(u8);
                data.write(0);
            } else {
                writeEncLenUtf16(data, u16Len);
                data.write(u16);
                data.write(0);
                data.write(0);
            }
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

    private static void writeEncLenUtf16(ByteArrayOutputStream bos, int n) {
        if (n < 0x8000) {
            bos.write(n & 0xFF);
            bos.write((n >>> 8) & 0xFF);
        } else {
            int hi = ((n >>> 16) & 0x7FFF) | 0x8000;
            bos.write(hi & 0xFF);
            bos.write((hi >>> 8) & 0xFF);
            bos.write(n & 0xFF);
            bos.write((n >>> 8) & 0xFF);
        }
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

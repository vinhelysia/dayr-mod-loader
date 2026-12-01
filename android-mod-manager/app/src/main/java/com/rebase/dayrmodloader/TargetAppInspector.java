package com.rebase.dayrmodloader;

import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.content.pm.SigningInfo;
import android.os.Build;

import java.io.File;
import java.security.MessageDigest;
import java.util.zip.ZipFile;

public final class TargetAppInspector {
    public static final String OFFICIAL_PACKAGE = "com.gm_shaber.dayr";
    public static final String OFFICIAL_PREMIUM_PACKAGE = "com.gm_shaber.dayrpremium";
    public static final String OFFLINE_PACKAGE = "com.gm_shaber.dayr.offline";
    public static final String TARGET_PACKAGE = OFFLINE_PACKAGE;
    public static final String OFFICIAL_TLT_CERT_SHA256 =
            "856CD183E971F55FBBA57D5F63A31A0FA9C712FFDEF16A8C2387CE988BD1D57C";

    public enum Status {
        OFFLINE_BASE_OK,
        OFFICIAL_OR_UNKNOWN_BAN_RISK,
        NOT_INSTALLED
    }

    public static final class InspectionResult {
        public final Status status;
        public final String targetPackage;
        public final String versionName;
        public final String certSha256;
        public final String sourceDir;
        public final String[] splitSourceDirs;
        public final boolean officialInstalled;
        public final String officialVersionName;
        public final boolean premiumOnlyInstalled;
        public final boolean cloneHasPairip;

        public InspectionResult(Status status, String versionName, String certSha256) {
            this(status, OFFLINE_PACKAGE, versionName, certSha256, "", null, false, "", false, false);
        }

        public InspectionResult(
                Status status,
                String versionName,
                String certSha256,
                String sourceDir,
                String[] splitSourceDirs) {
            this(status, OFFLINE_PACKAGE, versionName, certSha256, sourceDir, splitSourceDirs, false, "", false, false);
        }

        public InspectionResult(
                Status status,
                String targetPackage,
                String versionName,
                String certSha256,
                String sourceDir,
                String[] splitSourceDirs,
                boolean officialInstalled,
                String officialVersionName) {
            this(status, targetPackage, versionName, certSha256, sourceDir, splitSourceDirs, officialInstalled, officialVersionName, false, false);
        }

        public InspectionResult(
                Status status,
                String targetPackage,
                String versionName,
                String certSha256,
                String sourceDir,
                String[] splitSourceDirs,
                boolean officialInstalled,
                String officialVersionName,
                boolean premiumOnlyInstalled) {
            this(status, targetPackage, versionName, certSha256, sourceDir, splitSourceDirs, officialInstalled, officialVersionName, premiumOnlyInstalled, false);
        }

        public InspectionResult(
                Status status,
                String targetPackage,
                String versionName,
                String certSha256,
                String sourceDir,
                String[] splitSourceDirs,
                boolean officialInstalled,
                String officialVersionName,
                boolean premiumOnlyInstalled,
                boolean cloneHasPairip) {
            this.status = status;
            this.targetPackage = targetPackage != null ? targetPackage : "";
            this.versionName = versionName;
            this.certSha256 = certSha256;
            this.sourceDir = sourceDir != null ? sourceDir : "";
            this.splitSourceDirs = splitSourceDirs;
            this.officialInstalled = officialInstalled;
            this.officialVersionName = officialVersionName != null ? officialVersionName : "";
            this.premiumOnlyInstalled = premiumOnlyInstalled;
            this.cloneHasPairip = cloneHasPairip;
        }
    }

    private TargetAppInspector() {}

    private static final class PkgSnapshot {
        final boolean installed;
        final String versionName;
        final String certSha256;
        final boolean isOfficialCert;
        final String sourceDir;
        final String[] splitSourceDirs;

        PkgSnapshot(
                boolean installed,
                String versionName,
                String certSha256,
                boolean isOfficialCert,
                String sourceDir,
                String[] splitSourceDirs) {
            this.installed = installed;
            this.versionName = versionName;
            this.certSha256 = certSha256;
            this.isOfficialCert = isOfficialCert;
            this.sourceDir = sourceDir;
            this.splitSourceDirs = splitSourceDirs;
        }
    }

    @SuppressWarnings("deprecation")
    private static PkgSnapshot queryPackage(PackageManager pm, String pkg) {
        try {
            int flags = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P
                    ? PackageManager.GET_SIGNING_CERTIFICATES
                    : PackageManager.GET_SIGNATURES;
            PackageInfo info = pm.getPackageInfo(pkg, flags);
            String versionName = info.versionName != null ? info.versionName : "unknown";
            ApplicationInfo ai = info.applicationInfo;
            String sourceDir = (ai != null && ai.sourceDir != null) ? ai.sourceDir : "";
            String[] splitDirs = (ai != null) ? ai.splitSourceDirs : null;

            Signature[] sigs = null;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                SigningInfo si = info.signingInfo;
                if (si != null) {
                    sigs = si.hasMultipleSigners() ? si.getApkContentsSigners() : si.getSigningCertificateHistory();
                }
            } else {
                sigs = info.signatures;
            }

            if (sigs != null && sigs.length > 0) {
                String firstSha = sha256Hex(sigs[0].toByteArray());
                for (Signature sig : sigs) {
                    String sha = sha256Hex(sig.toByteArray());
                    if (OFFICIAL_TLT_CERT_SHA256.equalsIgnoreCase(sha)) {
                        return new PkgSnapshot(true, versionName, sha, true, sourceDir, splitDirs);
                    }
                }
                return new PkgSnapshot(true, versionName, firstSha, firstSha.isEmpty(), sourceDir, splitDirs);
            }
            return new PkgSnapshot(true, versionName, "", true, sourceDir, splitDirs);
        } catch (PackageManager.NameNotFoundException e) {
            return new PkgSnapshot(false, "", "", false, "", null);
        } catch (Exception e) {
            return new PkgSnapshot(false, "", "", false, "", null);
        }
    }

    private static boolean hasModloaderMarker(String sourceDir) {
        if (sourceDir == null || sourceDir.isEmpty()) {
            return false;
        }
        File apk = new File(sourceDir);
        if (!apk.isFile() || !apk.canRead()) {
            return false;
        }
        try (ZipFile zf = new ZipFile(apk)) {
            return zf.getEntry("assets/mods/mod_index.json") != null;
        } catch (Exception e) {
            return false;
        }
    }

    public static InspectionResult inspect(Context context) {
        PackageManager pm = context.getPackageManager();
        PkgSnapshot officialFree = queryPackage(pm, OFFICIAL_PACKAGE);
        PkgSnapshot officialPremium = queryPackage(pm, OFFICIAL_PREMIUM_PACKAGE);
        PkgSnapshot clone = queryPackage(pm, OFFLINE_PACKAGE);

        boolean cloneHasPairip = clone.installed
                && OnDeviceApkBuilder.hasPairipProtection(clone.sourceDir, clone.splitSourceDirs);

        // Source priority: free official -> paid premium (Pairip stripped during build) -> existing clone.
        PkgSnapshot source = null;
        if (officialFree.installed && !officialFree.sourceDir.isEmpty()) {
            source = officialFree;
        } else if (officialPremium.installed && !officialPremium.sourceDir.isEmpty()) {
            source = officialPremium;
        } else if (clone.installed && !clone.sourceDir.isEmpty()) {
            source = clone;
        }
        String buildSourceDir = source != null ? source.sourceDir : "";
        String[] buildSplitDirs = source != null ? source.splitSourceDirs : null;

        if (clone.installed) {
            if (cloneHasPairip) {
                return new InspectionResult(
                        Status.NOT_INSTALLED,
                        "",
                        clone.versionName,
                        clone.certSha256,
                        buildSourceDir,
                        buildSplitDirs,
                        officialFree.installed,
                        officialFree.installed ? officialFree.versionName : officialPremium.versionName,
                        !officialFree.installed && officialPremium.installed,
                        true);
            }
            return new InspectionResult(
                    Status.OFFLINE_BASE_OK,
                    OFFLINE_PACKAGE,
                    clone.versionName,
                    clone.certSha256,
                    buildSourceDir,
                    buildSplitDirs,
                    officialFree.installed,
                    officialFree.versionName,
                    false,
                    false);
        }
        if (officialFree.installed
                && !officialFree.isOfficialCert
                && !officialFree.certSha256.isEmpty()
                && hasModloaderMarker(officialFree.sourceDir)) {
            return new InspectionResult(
                    Status.OFFLINE_BASE_OK,
                    OFFICIAL_PACKAGE,
                    officialFree.versionName,
                    officialFree.certSha256,
                    officialFree.sourceDir,
                    officialFree.splitSourceDirs,
                    false,
                    "",
                    false);
        }
        if (officialFree.installed) {
            return new InspectionResult(
                    Status.OFFICIAL_OR_UNKNOWN_BAN_RISK,
                    "",
                    officialFree.versionName,
                    officialFree.certSha256,
                    officialFree.sourceDir,
                    officialFree.splitSourceDirs,
                    true,
                    officialFree.versionName,
                    false);
        }
        if (officialPremium.installed) {
            return new InspectionResult(
                    Status.NOT_INSTALLED,
                    "",
                    "",
                    "",
                    buildSourceDir,
                    buildSplitDirs,
                    true,
                    officialPremium.versionName,
                    true);
        }
        return new InspectionResult(Status.NOT_INSTALLED, "", "", "", buildSourceDir, buildSplitDirs, false, "", false, cloneHasPairip);
    }

    private static String sha256Hex(byte[] data) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] digest = md.digest(data);
            StringBuilder sb = new StringBuilder(digest.length * 2);
            for (byte b : digest) {
                sb.append(String.format("%02X", b & 0xFF));
            }
            return sb.toString();
        } catch (Exception e) {
            return "";
        }
    }
}

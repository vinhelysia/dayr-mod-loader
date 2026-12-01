package com.rebase.dayrmodloader;

import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.content.pm.SigningInfo;
import android.os.Build;

import java.security.MessageDigest;

public final class TargetAppInspector {
    public static final String OFFICIAL_PACKAGE = "com.gm_shaber.dayr";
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

        public InspectionResult(Status status, String versionName, String certSha256) {
            this(status, OFFLINE_PACKAGE, versionName, certSha256, "", null, false, "");
        }

        public InspectionResult(
                Status status,
                String versionName,
                String certSha256,
                String sourceDir,
                String[] splitSourceDirs) {
            this(status, OFFLINE_PACKAGE, versionName, certSha256, sourceDir, splitSourceDirs, false, "");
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
            this.status = status;
            this.targetPackage = targetPackage != null ? targetPackage : "";
            this.versionName = versionName;
            this.certSha256 = certSha256;
            this.sourceDir = sourceDir != null ? sourceDir : "";
            this.splitSourceDirs = splitSourceDirs;
            this.officialInstalled = officialInstalled;
            this.officialVersionName = officialVersionName != null ? officialVersionName : "";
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

    public static InspectionResult inspect(Context context) {
        PackageManager pm = context.getPackageManager();
        PkgSnapshot official = queryPackage(pm, OFFICIAL_PACKAGE);
        PkgSnapshot clone = queryPackage(pm, OFFLINE_PACKAGE);

        String bestSourceDir = official.installed && !official.sourceDir.isEmpty()
                ? official.sourceDir
                : clone.sourceDir;
        String[] bestSplitDirs = official.installed && !official.sourceDir.isEmpty()
                ? official.splitSourceDirs
                : clone.splitSourceDirs;

        if (clone.installed) {
            return new InspectionResult(
                    Status.OFFLINE_BASE_OK,
                    OFFLINE_PACKAGE,
                    clone.versionName,
                    clone.certSha256,
                    bestSourceDir,
                    bestSplitDirs,
                    official.installed,
                    official.versionName);
        }
        if (official.installed && !official.isOfficialCert && !official.certSha256.isEmpty()) {
            return new InspectionResult(
                    Status.OFFLINE_BASE_OK,
                    OFFICIAL_PACKAGE,
                    official.versionName,
                    official.certSha256,
                    official.sourceDir,
                    official.splitSourceDirs,
                    false,
                    "");
        }
        if (official.installed) {
            return new InspectionResult(
                    Status.OFFICIAL_OR_UNKNOWN_BAN_RISK,
                    "",
                    official.versionName,
                    official.certSha256,
                    official.sourceDir,
                    official.splitSourceDirs,
                    true,
                    official.versionName);
        }
        return new InspectionResult(Status.NOT_INSTALLED, "", "", "", "", null, false, "");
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

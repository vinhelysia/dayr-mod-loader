package com.rebase.dayrmodloader;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.content.pm.SigningInfo;
import android.os.Build;

import java.security.MessageDigest;

public final class TargetAppInspector {
    public static final String TARGET_PACKAGE = "com.gm_shaber.dayr";
    public static final String EXPECTED_OFFLINE_CERT_SHA256 =
            "3345ACD50878017CFBC2DD817343B66EB8D574E8A1D16FA6D93DC5295A503BCB";

    public enum Status {
        OFFLINE_BASE_OK,
        OFFICIAL_OR_UNKNOWN_BAN_RISK,
        NOT_INSTALLED
    }

    public static final class InspectionResult {
        public final Status status;
        public final String versionName;
        public final String certSha256;

        public InspectionResult(Status status, String versionName, String certSha256) {
            this.status = status;
            this.versionName = versionName;
            this.certSha256 = certSha256;
        }
    }

    private TargetAppInspector() {}

    @SuppressWarnings("deprecation")
    public static InspectionResult inspect(Context context) {
        PackageManager pm = context.getPackageManager();
        try {
            int flags = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P
                    ? PackageManager.GET_SIGNING_CERTIFICATES
                    : PackageManager.GET_SIGNATURES;
            PackageInfo info = pm.getPackageInfo(TARGET_PACKAGE, flags);
            String versionName = info.versionName != null ? info.versionName : "unknown";

            Signature[] sigs = null;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                SigningInfo si = info.signingInfo;
                if (si != null) {
                    sigs = si.hasMultipleSigners() ? si.getApkContentsSigners() : si.getSigningCertificateHistory();
                }
            } else {
                sigs = info.signatures;
            }

            if (sigs != null) {
                for (Signature sig : sigs) {
                    String sha = sha256Hex(sig.toByteArray());
                    if (EXPECTED_OFFLINE_CERT_SHA256.equalsIgnoreCase(sha)) {
                        return new InspectionResult(Status.OFFLINE_BASE_OK, versionName, sha);
                    }
                }
                if (sigs.length > 0) {
                    String firstSha = sha256Hex(sigs[0].toByteArray());
                    return new InspectionResult(Status.OFFICIAL_OR_UNKNOWN_BAN_RISK, versionName, firstSha);
                }
            }
            return new InspectionResult(Status.OFFICIAL_OR_UNKNOWN_BAN_RISK, versionName, "");
        } catch (PackageManager.NameNotFoundException e) {
            return new InspectionResult(Status.NOT_INSTALLED, "", "");
        } catch (Exception e) {
            return new InspectionResult(Status.OFFICIAL_OR_UNKNOWN_BAN_RISK, "unknown", "");
        }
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

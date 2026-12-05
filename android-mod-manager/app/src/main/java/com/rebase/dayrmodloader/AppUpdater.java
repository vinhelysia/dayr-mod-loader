package com.rebase.dayrmodloader;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

public final class AppUpdater {
    public static final String GITHUB_LATEST_RELEASE_API =
            "https://api.github.com/repos/vinhelysia/geiger-mod-loader/releases/latest";
    public static final String GITHUB_RELEASES_URL =
            "https://github.com/vinhelysia/geiger-mod-loader/releases";
    public static final String ANDROID_ASSET_NAME = "GeigerModManager.apk";

    private static final long MIN_APK_BYTES = 64L * 1024L;
    private static final long MAX_APK_BYTES = 128L * 1024L * 1024L;
    private static final int MAX_REDIRECTS = 5;

    private AppUpdater() {}

    public enum Status {
        UP_TO_DATE,
        UPDATE_AVAILABLE,
        UNAVAILABLE
    }

    public static final class ReleaseInfo {
        public final String tag;
        public final String version;
        public final String name;
        public final String htmlUrl;
        public final String notes;
        public final String assetName;
        public final String downloadUrl;
        public final long assetSize;
        public final String expectedSha256;

        public ReleaseInfo(
                String tag,
                String version,
                String name,
                String htmlUrl,
                String notes,
                String assetName,
                String downloadUrl,
                long assetSize,
                String expectedSha256) {
            this.tag = tag;
            this.version = version;
            this.name = name;
            this.htmlUrl = htmlUrl;
            this.notes = notes;
            this.assetName = assetName;
            this.downloadUrl = downloadUrl;
            this.assetSize = assetSize;
            this.expectedSha256 = expectedSha256;
        }
    }

    public static final class CheckResult {
        public final Status status;
        public final String currentVersion;
        public final ReleaseInfo release;
        public final String error;

        private CheckResult(Status status, String currentVersion, ReleaseInfo release, String error) {
            this.status = status;
            this.currentVersion = currentVersion;
            this.release = release;
            this.error = error;
        }

        public static CheckResult upToDate(String currentVersion, ReleaseInfo release) {
            return new CheckResult(Status.UP_TO_DATE, currentVersion, release, null);
        }

        public static CheckResult updateAvailable(String currentVersion, ReleaseInfo release) {
            return new CheckResult(Status.UPDATE_AVAILABLE, currentVersion, release, null);
        }

        public static CheckResult unavailable(String currentVersion, String error) {
            return new CheckResult(Status.UNAVAILABLE, currentVersion, null, error);
        }
    }

    public interface ProgressCallback {
        void onProgress(int pct, String message);
    }

    public static String normalizeVersion(String raw) {
        if (raw == null) return "";
        String s = raw.trim();
        while (!s.isEmpty() && (s.charAt(0) == 'v' || s.charAt(0) == 'V')) {
            s = s.substring(1);
        }
        return s;
    }

    public static List<Long> parseVersionTuple(String raw) {
        List<Long> out = new ArrayList<>();
        String norm = normalizeVersion(raw);
        if (norm.isEmpty()) {
            return out;
        }
        String[] parts = norm.split("\\.");
        for (String part : parts) {
            StringBuilder digits = new StringBuilder();
            for (int i = 0; i < part.length(); i++) {
                char ch = part.charAt(i);
                if (ch >= '0' && ch <= '9') {
                    digits.append(ch);
                } else {
                    break;
                }
            }
            if (digits.length() > 0) {
                try {
                    out.add(Long.parseLong(digits.toString()));
                } catch (NumberFormatException ignored) {
                }
            }
        }
        return out;
    }

    public static boolean isVersionNewer(String candidate, String current) {
        List<Long> a = parseVersionTuple(candidate);
        List<Long> b = parseVersionTuple(current);
        if (a.isEmpty() || b.isEmpty()) {
            return false;
        }
        int maxLen = Math.max(a.size(), b.size());
        for (int i = 0; i < maxLen; i++) {
            long va = i < a.size() ? a.get(i) : 0L;
            long vb = i < b.size() ? b.get(i) : 0L;
            if (va > vb) return true;
            if (va < vb) return false;
        }
        return false;
    }

    private static String parseSha256Digest(String raw) {
        if (raw == null) return null;
        String s = raw.trim();
        if (s.regionMatches(true, 0, "sha256:", 0, 7)) {
            s = s.substring(7);
        }
        if (s.length() != 64) {
            return null;
        }
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            boolean hex = (c >= '0' && c <= '9')
                    || (c >= 'a' && c <= 'f')
                    || (c >= 'A' && c <= 'F');
            if (!hex) return null;
        }
        return s.toLowerCase(Locale.ROOT);
    }

    public static ReleaseInfo parseReleaseJson(String jsonText) throws Exception {
        JSONObject obj = new JSONObject(jsonText);
        String tag = obj.optString("tag_name", "").trim();
        if (tag.isEmpty()) {
            throw new IOException("Release metadata missing tag_name");
        }
        String version = normalizeVersion(tag);
        if (parseVersionTuple(version).isEmpty()) {
            throw new IOException("Release tag has no valid version: " + tag);
        }
        String name = obj.optString("name", "").trim();
        if (name.isEmpty()) {
            name = tag;
        }
        String htmlUrl = obj.optString("html_url", "").trim();
        if (!htmlUrl.startsWith("https://")) {
            htmlUrl = GITHUB_RELEASES_URL;
        }
        String notes = obj.optString("body", "").trim();

        String matchedName = null;
        String matchedUrl = null;
        long matchedSize = -1L;
        String matchedSha256 = null;

        JSONArray assets = obj.optJSONArray("assets");
        if (assets != null) {
            JSONObject picked = null;
            for (int i = 0; i < assets.length(); i++) {
                JSONObject a = assets.optJSONObject(i);
                if (a == null) continue;
                String aName = a.optString("name", "").trim();
                if (ANDROID_ASSET_NAME.equalsIgnoreCase(aName)) {
                    picked = a;
                    break;
                }
            }
            if (picked == null) {
                for (int i = 0; i < assets.length(); i++) {
                    JSONObject a = assets.optJSONObject(i);
                    if (a == null) continue;
                    String lower = a.optString("name", "").trim().toLowerCase(Locale.ROOT);
                    if (lower.endsWith(".apk") && (lower.contains("manager") || lower.contains("geiger"))) {
                        picked = a;
                        break;
                    }
                }
            }
            if (picked != null) {
                String url = picked.optString("browser_download_url", "").trim();
                if (url.startsWith("https://")) {
                    matchedName = picked.optString("name", "").trim();
                    matchedUrl = url;
                    matchedSize = picked.optLong("size", -1L);
                    matchedSha256 = parseSha256Digest(picked.optString("digest", null));
                }
            }
        }

        return new ReleaseInfo(
                tag,
                version,
                name,
                htmlUrl,
                notes,
                matchedName,
                matchedUrl,
                matchedSize,
                matchedSha256);
    }

    public static CheckResult evaluateUpdate(String currentVersion, ReleaseInfo release) {
        String current = normalizeVersion(currentVersion);
        if (isVersionNewer(release.version, current)) {
            return CheckResult.updateAvailable(current, release);
        }
        return CheckResult.upToDate(current, release);
    }

    public static CheckResult checkLatestRelease(String currentVersion) {
        String current = normalizeVersion(currentVersion);
        HttpURLConnection conn = null;
        try {
            URL url = new URL(GITHUB_LATEST_RELEASE_API);
            conn = (HttpURLConnection) url.openConnection();
            conn.setRequestMethod("GET");
            conn.setConnectTimeout(10_000);
            conn.setReadTimeout(15_000);
            conn.setRequestProperty("User-Agent", "GeigerModManager/" + (current.isEmpty() ? "1.7.0" : current));
            conn.setRequestProperty("Accept", "application/vnd.github+json");
            conn.setRequestProperty("X-GitHub-Api-Version", "2022-11-28");

            int code = conn.getResponseCode();
            if (code == 404) {
                return CheckResult.unavailable(current, "No GitHub releases published yet");
            }
            if (code == 403 || code == 429) {
                return CheckResult.unavailable(current, "GitHub API rate limit reached");
            }
            if (code < 200 || code >= 300) {
                return CheckResult.unavailable(current, "GitHub HTTP " + code);
            }

            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            try (InputStream is = new BufferedInputStream(conn.getInputStream())) {
                byte[] buf = new byte[8192];
                int n;
                int total = 0;
                while ((n = is.read(buf)) >= 0) {
                    total += n;
                    if (total > 1024 * 1024) {
                        return CheckResult.unavailable(current, "Release response too large");
                    }
                    if (n > 0) {
                        bos.write(buf, 0, n);
                    }
                }
            }
            String jsonText = new String(bos.toByteArray(), StandardCharsets.UTF_8);
            ReleaseInfo release = parseReleaseJson(jsonText);
            return evaluateUpdate(current, release);
        } catch (Exception e) {
            String msg = e.getMessage() != null ? e.getMessage() : e.getClass().getSimpleName();
            return CheckResult.unavailable(current, msg);
        } finally {
            if (conn != null) {
                conn.disconnect();
            }
        }
    }

    public static void cleanupStaleUpdateFiles(File destFile) {
        if (destFile == null) return;
        File tmp = new File(destFile.getParentFile(), destFile.getName() + ".tmp");
        if (tmp.isFile()) {
            //noinspection ResultOfMethodCallIgnored
            tmp.delete();
        }
    }

    public static void downloadUpdateApk(ReleaseInfo release, File destFile, ProgressCallback cb) throws Exception {
        if (release == null || release.downloadUrl == null || !release.downloadUrl.startsWith("https://")) {
            throw new IOException("Release has no HTTPS GeigerModManager.apk download URL");
        }
        File parent = destFile.getParentFile();
        if (parent != null && !parent.exists() && !parent.mkdirs()) {
            throw new IOException("Cannot create update directory: " + parent.getAbsolutePath());
        }
        File tmpFile = new File(parent, destFile.getName() + ".tmp");
        if (tmpFile.exists()) {
            //noinspection ResultOfMethodCallIgnored
            tmpFile.delete();
        }

        HttpURLConnection conn = openFollowingHttpsRedirects(release.downloadUrl);
        try {
            long contentLength = conn.getContentLengthLong();
            if (contentLength <= 0 && release.assetSize > 0) {
                contentLength = release.assetSize;
            }
            if (contentLength > MAX_APK_BYTES) {
                throw new IOException("APK exceeds 128 MB size limit (" + contentLength + " bytes)");
            }

            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] magic = new byte[4];
            int magicLen = 0;
            long total = 0L;

            try (InputStream is = new BufferedInputStream(conn.getInputStream());
                 FileOutputStream fos = new FileOutputStream(tmpFile)) {
                byte[] buf = new byte[32_768];
                int n;
                int lastPct = -1;
                while ((n = is.read(buf)) >= 0) {
                    if (n == 0) continue;
                    if (magicLen < 4) {
                        int take = Math.min(4 - magicLen, n);
                        System.arraycopy(buf, 0, magic, magicLen, take);
                        magicLen += take;
                    }
                    total += n;
                    if (total > MAX_APK_BYTES) {
                        throw new IOException("Downloaded APK exceeds 128 MB size limit");
                    }
                    fos.write(buf, 0, n);
                    md.update(buf, 0, n);

                    if (cb != null) {
                        int pct = contentLength > 0
                                ? (int) Math.min(99L, (total * 100L) / contentLength)
                                : 50;
                        if (pct != lastPct) {
                            lastPct = pct;
                            String mbDone = String.format(Locale.US, "%.1f MB", total / (1024.0 * 1024.0));
                            cb.onProgress(pct, mbDone);
                        }
                    }
                }
                fos.getFD().sync();
            }

            if (total < MIN_APK_BYTES) {
                throw new IOException("Downloaded APK is too small (" + total + " bytes)");
            }
            if (magicLen < 4
                    || magic[0] != 0x50
                    || magic[1] != 0x4B
                    || magic[2] != 0x03
                    || magic[3] != 0x04) {
                throw new IOException("Downloaded file is not a valid APK/ZIP archive");
            }
            if (release.expectedSha256 != null) {
                String actual = toHex(md.digest());
                if (!actual.equalsIgnoreCase(release.expectedSha256)) {
                    throw new IOException("SHA-256 verification failed");
                }
            }

            if (destFile.exists() && !destFile.delete()) {
                throw new IOException("Failed to remove old staged APK");
            }
            if (!tmpFile.renameTo(destFile)) {
                throw new IOException("Failed to move downloaded APK to " + destFile.getAbsolutePath());
            }
            if (cb != null) {
                cb.onProgress(100, "100%");
            }
        } catch (Exception e) {
            if (tmpFile.exists()) {
                //noinspection ResultOfMethodCallIgnored
                tmpFile.delete();
            }
            throw e;
        } finally {
            conn.disconnect();
        }
    }

    private static HttpURLConnection openFollowingHttpsRedirects(String startUrl) throws IOException {
        String currentUrl = startUrl;
        for (int hop = 0; hop <= MAX_REDIRECTS; hop++) {
            if (!currentUrl.startsWith("https://")) {
                throw new IOException("Refusing non-HTTPS URL: " + currentUrl);
            }
            URL url = new URL(currentUrl);
            HttpURLConnection conn = (HttpURLConnection) url.openConnection();
            conn.setInstanceFollowRedirects(false);
            conn.setRequestMethod("GET");
            conn.setConnectTimeout(15_000);
            conn.setReadTimeout(30_000);
            conn.setRequestProperty("User-Agent", "GeigerModManager");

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
                URL next = new URL(url, loc.trim());
                currentUrl = next.toString();
                continue;
            }
            if (code < 200 || code >= 300) {
                conn.disconnect();
                throw new IOException("Download failed with HTTP " + code);
            }
            return conn;
        }
        throw new IOException("Too many HTTP redirects");
    }

    private static String toHex(byte[] bytes) {
        StringBuilder sb = new StringBuilder(bytes.length * 2);
        for (byte b : bytes) {
            sb.append(String.format(Locale.ROOT, "%02x", b & 0xff));
        }
        return sb.toString();
    }
}

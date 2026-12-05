package com.rebase.dayrmodloader;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicBoolean;

public final class ModSyncService extends Service {
    public static final int SYNC_PORT = 47891;
    public static final String EXTRA_SAVE_MODE = "save_mode";
    public static final String EXTRA_SNAPSHOT_FILE = "snapshot_file";
    public static final String SAVE_MODE_NONE = "none";
    public static final String SAVE_MODE_EXTRACT = "extract";
    public static final String SAVE_MODE_RESTORE = "restore";

    private static final String CHANNEL_ID = "dayr_mod_sync";
    private static final int NOTIF_ID = 47891;
    private static final long IDLE_TIMEOUT_MS = 90_000L;
    private static final long POST_ACK_GRACE_MS = 25_000L;
    private static final int MAX_POST_BYTES = 32 * 1024 * 1024;

    private final AtomicBoolean running = new AtomicBoolean(false);
    private volatile ServerSocket serverSocket;
    private Thread serverThread;
    private Handler mainHandler;
    private final Runnable stopSelfTask = this::stopSelf;

    private volatile String manifestJson = "{\"schema\":2,\"mods\":[],\"files\":[]}";
    private volatile String manifestHash = "";
    private volatile boolean manifestHighRam = false;
    private volatile File modsRoot;
    private SaveStore saveStore;
    private final ExecutorService prepExecutor = Executors.newSingleThreadExecutor();
    private volatile Future<?> pendingPrepFuture;

    private volatile String pendingSaveMode = SAVE_MODE_NONE;
    private final Map<String, byte[]> restoreFiles = Collections.synchronizedMap(new LinkedHashMap<>());
    private final Map<String, byte[]> extractUploads = Collections.synchronizedMap(new LinkedHashMap<>());
    private final Map<String, byte[]> preRestoreUploads = Collections.synchronizedMap(new LinkedHashMap<>());

    @Override
    public void onCreate() {
        super.onCreate();
        mainHandler = new Handler(Looper.getMainLooper());
        saveStore = new SaveStore(this);
        ensureNotificationChannel();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        final ModStore store = new ModStore(this);
        this.modsRoot = store.getModsRoot();
        pendingPrepFuture = prepExecutor.submit(() -> {
            try {
                ModStore.SyncSnapshot snapShot = store.buildSyncSnapshot();
                this.manifestJson = snapShot.manifestJson;
                this.manifestHash = snapShot.manifestHash;
                this.manifestHighRam = snapShot.highRamMode;
            } catch (IOException ignored) {
            }
        });

        extractUploads.clear();
        preRestoreUploads.clear();
        restoreFiles.clear();

        String mode = intent != null ? intent.getStringExtra(EXTRA_SAVE_MODE) : null;
        String snap = intent != null ? intent.getStringExtra(EXTRA_SNAPSHOT_FILE) : null;
        if (SAVE_MODE_EXTRACT.equals(mode)) {
            pendingSaveMode = SAVE_MODE_EXTRACT;
            saveStore.setLastResult("Extracting offline save from Geiger Offline...");
        } else if (SAVE_MODE_RESTORE.equals(mode) && snap != null && !snap.isEmpty()) {
            try {
                restoreFiles.putAll(saveStore.readSnapshotFiles(snap));
                if (!restoreFiles.isEmpty()) {
                    pendingSaveMode = SAVE_MODE_RESTORE;
                    saveStore.setLastResult("Loading `" + snap + "` into Geiger Offline (with auto-backup)...");
                } else {
                    pendingSaveMode = SAVE_MODE_NONE;
                    saveStore.setLastResult("Restore skipped: snapshot contained 0 save files.");
                }
            } catch (IOException e) {
                pendingSaveMode = SAVE_MODE_NONE;
                saveStore.setLastResult("Restore failed before launch: " + e.getMessage());
            }
        } else {
            pendingSaveMode = SAVE_MODE_NONE;
        }

        updateNotification("Geiger Mod & Save Sync Active", "Serving 127.0.0.1:" + SYNC_PORT + " (mode=" + pendingSaveMode + ")");
        startServerIfNeeded();
        rescheduleStop(IDLE_TIMEOUT_MS);
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        running.set(false);
        if (mainHandler != null) {
            mainHandler.removeCallbacks(stopSelfTask);
        }
        closeQuietly(serverSocket);
        if (serverThread != null) {
            serverThread.interrupt();
        }
        prepExecutor.shutdownNow();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private void ensureNotificationChannel() {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            NotificationChannel ch = new NotificationChannel(
                    CHANNEL_ID,
                    "Geiger Mod & Save Sync",
                    NotificationManager.IMPORTANCE_LOW
            );
            nm.createNotificationChannel(ch);
        }
    }

    private void updateNotification(String title, String text) {
        Notification notif = new Notification.Builder(this, CHANNEL_ID)
                .setContentTitle(title)
                .setContentText(text)
                .setSmallIcon(android.R.drawable.stat_sys_upload)
                .setOngoing(true)
                .build();

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        } else {
            startForeground(NOTIF_ID, notif);
        }
    }

    private void rescheduleStop(long delayMs) {
        if (mainHandler != null) {
            mainHandler.removeCallbacks(stopSelfTask);
            mainHandler.postDelayed(stopSelfTask, delayMs);
        }
    }

    private synchronized void startServerIfNeeded() {
        if (running.get() && serverSocket != null && !serverSocket.isClosed()) {
            return;
        }
        running.set(true);
        serverThread = new Thread(() -> {
            try {
                ServerSocket ss = new ServerSocket();
                ss.setReuseAddress(true);
                ss.bind(new InetSocketAddress(InetAddress.getByName("127.0.0.1"), SYNC_PORT), 16);
                serverSocket = ss;
                while (running.get() && !ss.isClosed()) {
                    try {
                        Socket client = ss.accept();
                        handleClient(client);
                    } catch (IOException e) {
                        if (!running.get()) {
                            break;
                        }
                    }
                }
            } catch (IOException ignored) {
            } finally {
                running.set(false);
            }
        }, "DayRModSyncLoopback");
        serverThread.start();
    }

    private void handleClient(Socket socket) {
        try (Socket s = socket;
             BufferedInputStream in = new BufferedInputStream(s.getInputStream());
             OutputStream out = s.getOutputStream()) {
            s.setSoTimeout(5000);

            // Read HTTP header block byte-by-byte so binary POST bodies remain intact in `in`.
            String headerBlock = readHttpHeaderBlock(in);
            if (headerBlock == null || headerBlock.isEmpty()) {
                return;
            }
            String[] lines = headerBlock.split("\r\n|\n");
            if (lines.length == 0) {
                return;
            }
            String[] parts = lines[0].split("\\s+");
            String method = parts.length >= 1 ? parts[0] : "";
            String fullTarget = parts.length >= 2 ? parts[1] : "/";

            int contentLength = 0;
            for (int i = 1; i < lines.length; i++) {
                int colon = lines[i].indexOf(':');
                if (colon > 0) {
                    String hName = lines[i].substring(0, colon).trim();
                    if ("Content-Length".equalsIgnoreCase(hName)) {
                        try {
                            contentLength = Integer.parseInt(lines[i].substring(colon + 1).trim());
                        } catch (NumberFormatException ignored) {
                        }
                    }
                }
            }
            if (contentLength < 0 || contentLength > MAX_POST_BYTES) {
                writeResponse(out, 413, "text/plain", "Payload Too Large".getBytes(StandardCharsets.UTF_8));
                return;
            }
            byte[] postBody = contentLength > 0 ? readExactBytes(in, contentLength) : new byte[0];

            String path = fullTarget;
            String query = "";
            int qIdx = fullTarget.indexOf('?');
            if (qIdx >= 0) {
                path = fullTarget.substring(0, qIdx);
                query = fullTarget.substring(qIdx + 1);
            }

            if ("GET".equals(method)) {
                handleGet(path, out);
            } else if ("POST".equals(method)) {
                handlePost(path, query, postBody, out);
            } else {
                writeResponse(out, 405, "text/plain", "Method Not Allowed".getBytes(StandardCharsets.UTF_8));
            }
        } catch (IOException ignored) {
        }
    }

    private void awaitSnapshotPrepared() {
        Future<?> f = pendingPrepFuture;
        if (f != null && !f.isDone()) {
            try {
                f.get();
            } catch (Exception ignored) {
            }
        }
    }

    private void handleGet(String path, OutputStream out) throws IOException {
        if ("/health".equals(path)) {
            writeResponse(out, 200, "application/json", "{\"ok\":true}".getBytes(StandardCharsets.UTF_8));
        } else if ("/sync_state".equals(path)) {
            rescheduleStop(IDLE_TIMEOUT_MS);
            awaitSnapshotPrepared();
            String body;
            try {
                JSONObject st = new JSONObject();
                st.put("schema", 2);
                st.put("save_action", pendingSaveMode);
                st.put("manifest_hash", manifestHash);
                st.put("high_ram_mode", manifestHighRam);
                body = st.toString();
            } catch (Exception e) {
                body = "{\"schema\":2,\"save_action\":\"" + pendingSaveMode + "\"}";
            }
            writeResponse(out, 200, "application/json", body.getBytes(StandardCharsets.UTF_8));
        } else if ("/save/action".equals(path)) {
            rescheduleStop(IDLE_TIMEOUT_MS);
            writeResponse(out, 200, "application/json", buildSaveActionJson().getBytes(StandardCharsets.UTF_8));
        } else if (path.startsWith("/save/file/")) {
            String fn = path.substring("/save/file/".length());
            if (!SaveStore.isAllowedSaveFile(fn)) {
                writeResponse(out, 403, "text/plain", "Forbidden".getBytes(StandardCharsets.UTF_8));
                return;
            }
            byte[] data = restoreFiles.get(fn);
            if (data == null) {
                writeResponse(out, 404, "text/plain", "Not Found".getBytes(StandardCharsets.UTF_8));
                return;
            }
            writeResponse(out, 200, "application/octet-stream", data);
        } else if ("/manifest.json".equals(path)) {
            rescheduleStop(IDLE_TIMEOUT_MS);
            awaitSnapshotPrepared();
            writeResponse(out, 200, "application/json", manifestJson.getBytes(StandardCharsets.UTF_8));
        } else if ("/ack".equals(path)) {
            writeResponse(out, 200, "application/json", "{\"acked\":true}".getBytes(StandardCharsets.UTF_8));
            rescheduleStop(POST_ACK_GRACE_MS);
        } else if (path.startsWith("/file/")) {
            String rel = path.substring("/file/".length());
            serveModFile(out, rel);
        } else {
            writeResponse(out, 404, "text/plain", "Not Found".getBytes(StandardCharsets.UTF_8));
        }
    }

    private void handlePost(String path, String query, byte[] body, OutputStream out) throws IOException {
        if ("/save/upload".equals(path)) {
            String name = extractQueryParam(query, "name");
            if (!SaveStore.isAllowedSaveFile(name)) {
                writeResponse(out, 403, "text/plain", "Forbidden filename".getBytes(StandardCharsets.UTF_8));
                return;
            }
            extractUploads.put(name, body);
            rescheduleStop(IDLE_TIMEOUT_MS);
            writeResponse(out, 200, "application/json", "{\"ok\":true}".getBytes(StandardCharsets.UTF_8));
        } else if ("/save/extract_done".equals(path)) {
            pendingSaveMode = SAVE_MODE_NONE;
            if (!extractUploads.isEmpty()) {
                Map<String, byte[]> copy;
                synchronized (extractUploads) {
                    copy = new LinkedHashMap<>(extractUploads);
                }
                String zipName = saveStore.createSnapshotFromMap("extracted", copy, listEnabledMods());
                saveStore.setLastResult("Extracted " + copy.size() + " save file(s) -> " + zipName);
                updateNotification("Geiger Save Extracted", copy.size() + " file(s) saved to " + zipName);
            } else {
                saveStore.setLastResult("No offline save files found inside Geiger Offline yet (create/save a game first).");
            }
            extractUploads.clear();
            writeResponse(out, 200, "application/json", "{\"ok\":true}".getBytes(StandardCharsets.UTF_8));
        } else if ("/save/pre_restore_backup".equals(path)) {
            String name = extractQueryParam(query, "name");
            if (!SaveStore.isAllowedSaveFile(name)) {
                writeResponse(out, 403, "text/plain", "Forbidden filename".getBytes(StandardCharsets.UTF_8));
                return;
            }
            preRestoreUploads.put(name, body);
            rescheduleStop(IDLE_TIMEOUT_MS);
            writeResponse(out, 200, "application/json", "{\"ok\":true}".getBytes(StandardCharsets.UTF_8));
        } else if ("/save/restore_done".equals(path)) {
            pendingSaveMode = SAVE_MODE_NONE;
            int loadedCount = restoreFiles.size();
            restoreFiles.clear();
            String backupMsg = "";
            if (!preRestoreUploads.isEmpty()) {
                Map<String, byte[]> copy;
                synchronized (preRestoreUploads) {
                    copy = new LinkedHashMap<>(preRestoreUploads);
                }
                String bkName = saveStore.createSnapshotFromMap("pre_restore", copy, listEnabledMods());
                backupMsg = " (auto-backup: " + bkName + ")";
            }
            preRestoreUploads.clear();
            saveStore.setLastResult("Loaded " + loadedCount + " save file(s) into Geiger Offline" + backupMsg);
            updateNotification("Geiger Save Loaded", "Loaded " + loadedCount + " save file(s)");
            writeResponse(out, 200, "application/json", "{\"ok\":true}".getBytes(StandardCharsets.UTF_8));
        } else if ("/save/restore_failed".equals(path)) {
            pendingSaveMode = SAVE_MODE_NONE;
            restoreFiles.clear();
            preRestoreUploads.clear();
            saveStore.setLastResult("Save load aborted safely (file validation failed; original saves untouched).");
            writeResponse(out, 200, "application/json", "{\"ok\":true}".getBytes(StandardCharsets.UTF_8));
        } else if ("/mod/report".equals(path)) {
            String reportText = new String(body, StandardCharsets.UTF_8);
            new ModStore(this).setLastModReport(reportText);
            rescheduleStop(IDLE_TIMEOUT_MS);
            writeResponse(out, 200, "application/json", "{\"ok\":true}".getBytes(StandardCharsets.UTF_8));
        } else if ("/bundle".equals(path)) {
            rescheduleStop(IDLE_TIMEOUT_MS);
            serveModBundle(out, body);
        } else {
            writeResponse(out, 404, "text/plain", "Not Found".getBytes(StandardCharsets.UTF_8));
        }
    }

    private List<ModEntry> listEnabledMods() {
        List<ModEntry> out = new ArrayList<>();
        for (ModEntry m : new ModStore(this).listMods()) {
            if (m.enabled) {
                out.add(m);
            }
        }
        return out;
    }

    private String buildSaveActionJson() {
        try {
            JSONObject obj = new JSONObject();
            if (SAVE_MODE_EXTRACT.equals(pendingSaveMode)) {
                obj.put("action", "extract");
            } else if (SAVE_MODE_RESTORE.equals(pendingSaveMode) && !restoreFiles.isEmpty()) {
                obj.put("action", "restore");
                obj.put("backup_first", true);
                JSONArray arr = new JSONArray();
                synchronized (restoreFiles) {
                    for (Map.Entry<String, byte[]> e : restoreFiles.entrySet()) {
                        JSONObject item = new JSONObject();
                        item.put("name", e.getKey());
                        item.put("size", e.getValue().length);
                        item.put("url", "/save/file/" + e.getKey());
                        arr.put(item);
                    }
                }
                obj.put("files", arr);
            } else {
                obj.put("action", "none");
            }
            return obj.toString();
        } catch (Exception e) {
            return "{\"action\":\"none\"}";
        }
    }

    private void serveModFile(OutputStream out, String relPath) throws IOException {
        File root = modsRoot;
        if (root == null || relPath.isEmpty() || relPath.contains("..") || relPath.startsWith("/")) {
            writeResponse(out, 403, "text/plain", "Forbidden".getBytes(StandardCharsets.UTF_8));
            return;
        }
        String rootCanonical = root.getCanonicalPath() + File.separator;
        File candidate = new File(root, relPath);
        String candCanonical = candidate.getCanonicalPath();
        if (!candCanonical.startsWith(rootCanonical) || !candidate.isFile()) {
            writeResponse(out, 404, "text/plain", "Not Found".getBytes(StandardCharsets.UTF_8));
            return;
        }
        byte[] bytes = new byte[(int) candidate.length()];
        try (FileInputStream fis = new FileInputStream(candidate)) {
            int off = 0;
            while (off < bytes.length) {
                int r = fis.read(bytes, off, bytes.length - off);
                if (r < 0) break;
                off += r;
            }
        }
        String contentType = relPath.endsWith(".json") ? "application/json" : "application/octet-stream";
        writeResponse(out, 200, contentType, bytes);
    }

    private void serveModBundle(OutputStream out, byte[] reqBody) throws IOException {
        File root = modsRoot;
        if (root == null) {
            writeResponse(out, 404, "text/plain", "Not Found".getBytes(StandardCharsets.UTF_8));
            return;
        }
        String rootCanonical = root.getCanonicalPath() + File.separator;
        String reqText = new String(reqBody, StandardCharsets.UTF_8);
        String[] lines = reqText.split("\r\n|\n");

        BufferedOutputStream bos = new BufferedOutputStream(out, 65536);
        String headers = "HTTP/1.0 200 OK\r\n"
                + "Content-Type: application/octet-stream\r\n"
                + "Connection: close\r\n\r\n";
        bos.write(headers.getBytes(StandardCharsets.US_ASCII));

        byte[] copyBuf = new byte[65536];
        for (String rawLine : lines) {
            String relPath = rawLine.trim();
            if (relPath.isEmpty() || relPath.contains("..") || relPath.startsWith("/") || relPath.startsWith("\\")) {
                continue;
            }
            File candidate = new File(root, relPath);
            String candCanonical = candidate.getCanonicalPath();
            if (!candCanonical.startsWith(rootCanonical) || !candidate.isFile()) {
                continue;
            }
            long fileLen = candidate.length();
            byte[] relBytes = relPath.getBytes(StandardCharsets.UTF_8);
            String recHdr = "FILE " + relBytes.length + " " + fileLen + "\n";
            bos.write(recHdr.getBytes(StandardCharsets.US_ASCII));
            bos.write(relBytes);
            long written = 0;
            try (FileInputStream fis = new FileInputStream(candidate)) {
                while (written < fileLen) {
                    int toRead = (int) Math.min(copyBuf.length, fileLen - written);
                    int r = fis.read(copyBuf, 0, toRead);
                    if (r < 0) {
                        break;
                    }
                    bos.write(copyBuf, 0, r);
                    written += r;
                }
            }
            while (written < fileLen) {
                int pad = (int) Math.min(copyBuf.length, fileLen - written);
                bos.write(new byte[pad], 0, pad);
                written += pad;
            }
        }
        bos.write("END\n".getBytes(StandardCharsets.US_ASCII));
        bos.flush();
    }

    private static String readHttpHeaderBlock(InputStream in) throws IOException {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        int state = 0; // tracks \r\n\r\n or \n\n
        int b;
        while (bos.size() < 16384 && (b = in.read()) != -1) {
            bos.write(b);
            if (b == '\r') {
                if (state == 0) state = 1;
                else if (state == 2) state = 3;
                else state = 1;
            } else if (b == '\n') {
                if (state == 1) state = 2;
                else if (state == 3) break;
                else if (state == 2) break;
                else state = 2;
            } else {
                state = 0;
            }
        }
        return bos.toString(StandardCharsets.US_ASCII.name());
    }

    private static byte[] readExactBytes(InputStream in, int len) throws IOException {
        byte[] buf = new byte[len];
        int off = 0;
        while (off < len) {
            int r = in.read(buf, off, len - off);
            if (r < 0) {
                throw new IOException("Unexpected EOF while reading POST body");
            }
            off += r;
        }
        return buf;
    }

    private static String extractQueryParam(String query, String key) {
        if (query == null || query.isEmpty()) {
            return "";
        }
        for (String pair : query.split("&")) {
            int eq = pair.indexOf('=');
            if (eq > 0 && key.equals(pair.substring(0, eq))) {
                try {
                    return URLDecoder.decode(pair.substring(eq + 1), StandardCharsets.UTF_8.name());
                } catch (Exception e) {
                    return pair.substring(eq + 1);
                }
            }
        }
        return "";
    }

    private static void writeResponse(OutputStream out, int code, String contentType, byte[] body) throws IOException {
        String reason = code == 200 ? "OK" : (code == 403 ? "Forbidden" : (code == 404 ? "Not Found" : "Error"));
        String headers = "HTTP/1.0 " + code + " " + reason + "\r\n"
                + "Content-Type: " + contentType + "\r\n"
                + "Content-Length: " + body.length + "\r\n"
                + "Connection: close\r\n\r\n";
        out.write(headers.getBytes(StandardCharsets.US_ASCII));
        out.write(body);
        out.flush();
    }

    private static void closeQuietly(ServerSocket ss) {
        if (ss != null) {
            try {
                ss.close();
            } catch (IOException ignored) {
            }
        }
    }
}

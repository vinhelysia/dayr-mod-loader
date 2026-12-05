package com.rebase.dayrmodloader;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;

public final class LocalApkProvider extends ContentProvider {
    public static final String AUTHORITY = "com.rebase.dayrmodloader.apkprovider";
    public static final String APK_FILENAME = "Geiger_offline_base_signed.apk";
    public static final String SELF_UPDATE_APK_FILENAME = "GeigerModManager_update.apk";

    public static Uri getApkUri(android.content.Context ctx) {
        return new Uri.Builder()
                .scheme("content")
                .authority(AUTHORITY)
                .appendPath(APK_FILENAME)
                .build();
    }

    public static File getApkFile(android.content.Context ctx) {
        File buildsDir = new File(ctx.getFilesDir(), "builds");
        File current = new File(buildsDir, APK_FILENAME);
        if (!current.isFile()) {
            File legacy = new File(buildsDir, "DayR_offline_base_signed.apk");
            if (legacy.isFile() && !legacy.renameTo(current)) {
                return legacy;
            }
        }
        return current;
    }

    public static Uri getSelfUpdateApkUri(android.content.Context ctx) {
        return new Uri.Builder()
                .scheme("content")
                .authority(AUTHORITY)
                .appendPath(SELF_UPDATE_APK_FILENAME)
                .build();
    }

    public static File getSelfUpdateApkFile(android.content.Context ctx) {
        return new File(new File(ctx.getFilesDir(), "updates"), SELF_UPDATE_APK_FILENAME);
    }

    private static final class ResolvedApk {
        final String displayName;
        final File file;

        ResolvedApk(String displayName, File file) {
            this.displayName = displayName;
            this.file = file;
        }
    }

    private static ResolvedApk resolveAllowedFile(android.content.Context ctx, Uri uri) throws FileNotFoundException {
        if (ctx == null) {
            throw new FileNotFoundException("No context");
        }
        String path = uri != null ? uri.getPath() : null;
        if (path == null) {
            throw new FileNotFoundException("Unsupported URI: " + uri);
        }
        if (("/" + APK_FILENAME).equals(path)) {
            return new ResolvedApk(APK_FILENAME, getApkFile(ctx));
        }
        if (("/" + SELF_UPDATE_APK_FILENAME).equals(path)) {
            return new ResolvedApk(SELF_UPDATE_APK_FILENAME, getSelfUpdateApkFile(ctx));
        }
        throw new FileNotFoundException("Unsupported URI: " + uri);
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        ResolvedApk resolved = resolveAllowedFile(getContext(), uri);
        if (!resolved.file.isFile()) {
            throw new FileNotFoundException("APK not ready: " + resolved.file.getAbsolutePath());
        }
        return ParcelFileDescriptor.open(resolved.file, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        return "application/vnd.android.package-archive";
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) {
        if (getContext() == null) {
            return null;
        }
        ResolvedApk resolved;
        try {
            resolved = resolveAllowedFile(getContext(), uri);
        } catch (FileNotFoundException e) {
            return null;
        }
        String[] cols = projection != null ? projection : new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        MatrixCursor cursor = new MatrixCursor(cols, 1);
        Object[] row = new Object[cols.length];
        for (int i = 0; i < cols.length; i++) {
            if (OpenableColumns.DISPLAY_NAME.equals(cols[i])) {
                row[i] = resolved.displayName;
            } else if (OpenableColumns.SIZE.equals(cols[i])) {
                row[i] = resolved.file.isFile() ? resolved.file.length() : 0L;
            }
        }
        cursor.addRow(row);
        return cursor;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        throw new UnsupportedOperationException();
    }
}

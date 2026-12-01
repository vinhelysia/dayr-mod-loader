package com.rebase.dayrmodloader;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.io.InputStream;
import java.io.OutputStream;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.List;
import java.util.Locale;

public final class MainActivity extends Activity {
    private static final int REQ_IMPORT_MOD = 9001;
    private static final int REQ_IMPORT_SAVE = 9002;
    private static final int REQ_EXPORT_SAVE = 9003;

    private static final int COL_BG = Color.parseColor("#121210");
    private static final int COL_PANEL = Color.parseColor("#1E1D19");
    private static final int COL_BORDER = Color.parseColor("#3B372C");
    private static final int COL_SAND = Color.parseColor("#C8A86B");
    private static final int COL_BONE = Color.parseColor("#EFEAD8");
    private static final int COL_MUTED = Color.parseColor("#9A9585");
    private static final int COL_OK = Color.parseColor("#6B9355");
    private static final int COL_WARN_BG = Color.parseColor("#3B1612");
    private static final int COL_WARN_BORDER = Color.parseColor("#C94A38");
    private static final int COL_WARN_TEXT = Color.parseColor("#F4B3A8");

    private enum Tab {
        MODS,
        SAVES
    }

    private Tab activeTab = Tab.MODS;
    private ModStore modStore;
    private SaveStore saveStore;
    private TargetAppInspector.InspectionResult lastInspection;

    private TextView targetStatusView;
    private TextView targetDetailView;

    private Button tabModsBtn;
    private Button tabSavesBtn;

    private LinearLayout modsTabContainer;
    private TextView diagSummaryView;
    private TextView modCountView;
    private LinearLayout modsListContainer;

    private LinearLayout savesTabContainer;
    private TextView saveStatusView;
    private LinearLayout savesListContainer;

    private String pendingExportSnapshot;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        modStore = new ModStore(this);
        saveStore = new SaveStore(this);
        buildUi();
        refreshAll();
    }

    @Override
    protected void onResume() {
        super.onResume();
        refreshAll();
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            return;
        }
        Uri uri = data.getData();
        if (requestCode == REQ_IMPORT_MOD) {
            handleImportModUri(uri);
        } else if (requestCode == REQ_IMPORT_SAVE) {
            handleImportSaveUri(uri);
        } else if (requestCode == REQ_EXPORT_SAVE) {
            handleExportSaveUri(uri);
        }
    }

    private void buildUi() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(COL_BG);
        root.setPadding(dp(14), dp(14), dp(14), dp(14));

        // Header
        TextView title = new TextView(this);
        title.setText("DAY R MOD & SAVE LOADER // ANDROID");
        title.setTextColor(COL_SAND);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 17.5f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        root.addView(title);

        TextView subtitle = new TextView(this);
        subtitle.setText("Dynamic Mod Sync + Offline Save Extract & Loader (Zero APK Rebuild)");
        subtitle.setTextColor(COL_MUTED);
        subtitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        subtitle.setPadding(0, dp(2), 0, dp(8));
        root.addView(subtitle);

        // Mandatory Account Ban Warning Banner
        LinearLayout banCard = makeBox(COL_WARN_BG, COL_WARN_BORDER);
        TextView banHead = new TextView(this);
        banHead.setText("ACCOUNT BAN WARNING");
        banHead.setTextColor(COL_WARN_BORDER);
        banHead.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        banHead.setTypeface(Typeface.DEFAULT_BOLD);
        banCard.addView(banHead);

        TextView banBody = new TextView(this);
        banBody.setText("Injecting mods into an account linked with Google Play Games or online saves WILL get your account banned. Use only the Offline No-GPGS Base APK for local saves.");
        banBody.setTextColor(COL_WARN_TEXT);
        banBody.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        banBody.setPadding(0, dp(2), 0, 0);
        banCard.addView(banBody);
        root.addView(banCard, lpWithBottomMargin(8));

        // Target Game Status Card
        LinearLayout targetCard = makeBox(COL_PANEL, COL_BORDER);
        LinearLayout targetTop = new LinearLayout(this);
        targetTop.setOrientation(LinearLayout.HORIZONTAL);
        targetTop.setGravity(Gravity.CENTER_VERTICAL);

        targetStatusView = new TextView(this);
        targetStatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        targetStatusView.setTypeface(Typeface.DEFAULT_BOLD);
        targetTop.addView(targetStatusView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button refreshBtn = makeSmallButton("REFRESH", COL_SAND);
        refreshBtn.setOnClickListener(v -> refreshAll());
        targetTop.addView(refreshBtn);
        targetCard.addView(targetTop);

        targetDetailView = new TextView(this);
        targetDetailView.setTextColor(COL_MUTED);
        targetDetailView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        targetDetailView.setPadding(0, dp(3), 0, 0);
        targetCard.addView(targetDetailView);
        root.addView(targetCard, lpWithBottomMargin(8));

        // Tab Switcher
        LinearLayout tabsRow = new LinearLayout(this);
        tabsRow.setOrientation(LinearLayout.HORIZONTAL);
        tabModsBtn = makeActionButton("MODS", COL_PANEL, COL_SAND);
        tabModsBtn.setOnClickListener(v -> switchTab(Tab.MODS));
        LinearLayout.LayoutParams tabLpL = new LinearLayout.LayoutParams(0, dp(38), 1f);
        tabLpL.rightMargin = dp(6);
        tabsRow.addView(tabModsBtn, tabLpL);

        tabSavesBtn = makeActionButton("OFFLINE SAVES", COL_PANEL, COL_MUTED);
        tabSavesBtn.setOnClickListener(v -> switchTab(Tab.SAVES));
        LinearLayout.LayoutParams tabLpR = new LinearLayout.LayoutParams(0, dp(38), 1f);
        tabsRow.addView(tabSavesBtn, tabLpR);
        root.addView(tabsRow, lpWithBottomMargin(8));

        // --- MODS TAB ---
        modsTabContainer = new LinearLayout(this);
        modsTabContainer.setOrientation(LinearLayout.VERTICAL);

        LinearLayout diagBox = makeBox(COL_PANEL, COL_BORDER);
        LinearLayout diagRow = new LinearLayout(this);
        diagRow.setOrientation(LinearLayout.HORIZONTAL);
        diagRow.setGravity(Gravity.CENTER_VERTICAL);

        diagSummaryView = new TextView(this);
        diagSummaryView.setTextColor(COL_MUTED);
        diagSummaryView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        diagRow.addView(diagSummaryView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button logBtn = makeSmallButton("VIEW LOG", COL_SAND);
        LinearLayout.LayoutParams logLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        logLp.leftMargin = dp(8);
        logBtn.setOnClickListener(v -> showModReportDialog());
        diagRow.addView(logBtn, logLp);
        diagBox.addView(diagRow);
        modsTabContainer.addView(diagBox, lpWithBottomMargin(8));

        modCountView = new TextView(this);
        modCountView.setTextColor(COL_SAND);
        modCountView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        modCountView.setTypeface(Typeface.DEFAULT_BOLD);
        modCountView.setPadding(0, 0, 0, dp(6));
        modsTabContainer.addView(modCountView);

        ScrollView modsScroll = new ScrollView(this);
        modsListContainer = new LinearLayout(this);
        modsListContainer.setOrientation(LinearLayout.VERTICAL);
        modsScroll.addView(modsListContainer);
        modsTabContainer.addView(modsScroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout modsBottom = new LinearLayout(this);
        modsBottom.setOrientation(LinearLayout.HORIZONTAL);
        modsBottom.setPadding(0, dp(10), 0, 0);
        Button importModBtn = makeActionButton("IMPORT MOD (.ZIP / .JSON)", Color.parseColor("#2A2822"), COL_BONE);
        importModBtn.setOnClickListener(v -> openFilePicker(REQ_IMPORT_MOD));
        LinearLayout.LayoutParams ml = new LinearLayout.LayoutParams(0, dp(46), 1f);
        ml.rightMargin = dp(8);
        modsBottom.addView(importModBtn, ml);

        Button launchBtn = makeActionButton("SYNC & LAUNCH DAY R", COL_SAND, Color.parseColor("#14130F"));
        launchBtn.setOnClickListener(v -> onLaunchModsClicked());
        modsBottom.addView(launchBtn, new LinearLayout.LayoutParams(0, dp(46), 1f));
        modsTabContainer.addView(modsBottom);
        root.addView(modsTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- OFFLINE SAVES TAB ---
        savesTabContainer = new LinearLayout(this);
        savesTabContainer.setOrientation(LinearLayout.VERTICAL);
        savesTabContainer.setVisibility(View.GONE);

        LinearLayout saveInfoBox = makeBox(COL_PANEL, COL_BORDER);
        TextView saveNote = new TextView(this);
        saveNote.setText("Extract or load offline Day R saves (data_*.txt, profile.txt, setting.lua, config.cfg). Compatible directly with PC %APPDATA%\\DayR\\Documents zips.");
        saveNote.setTextColor(COL_MUTED);
        saveNote.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        saveInfoBox.addView(saveNote);

        saveStatusView = new TextView(this);
        saveStatusView.setTextColor(COL_SAND);
        saveStatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        saveStatusView.setPadding(0, dp(4), 0, 0);
        saveInfoBox.addView(saveStatusView);
        savesTabContainer.addView(saveInfoBox, lpWithBottomMargin(8));

        ScrollView savesScroll = new ScrollView(this);
        savesListContainer = new LinearLayout(this);
        savesListContainer.setOrientation(LinearLayout.VERTICAL);
        savesScroll.addView(savesListContainer);
        savesTabContainer.addView(savesScroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout savesBottom = new LinearLayout(this);
        savesBottom.setOrientation(LinearLayout.HORIZONTAL);
        savesBottom.setPadding(0, dp(10), 0, 0);

        Button importSaveBtn = makeActionButton("IMPORT SAVE (.ZIP)", Color.parseColor("#2A2822"), COL_BONE);
        importSaveBtn.setOnClickListener(v -> openFilePicker(REQ_IMPORT_SAVE));
        LinearLayout.LayoutParams sl = new LinearLayout.LayoutParams(0, dp(46), 1f);
        sl.rightMargin = dp(8);
        savesBottom.addView(importSaveBtn, sl);

        Button extractBtn = makeActionButton("EXTRACT FROM DAY R", COL_SAND, Color.parseColor("#14130F"));
        extractBtn.setOnClickListener(v -> onExtractSaveClicked());
        savesBottom.addView(extractBtn, new LinearLayout.LayoutParams(0, dp(46), 1f));
        savesTabContainer.addView(savesBottom);

        root.addView(savesTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        setContentView(root);
        applyTabStyling();
    }

    private void switchTab(Tab tab) {
        activeTab = tab;
        modsTabContainer.setVisibility(tab == Tab.MODS ? View.VISIBLE : View.GONE);
        savesTabContainer.setVisibility(tab == Tab.SAVES ? View.VISIBLE : View.GONE);
        applyTabStyling();
        refreshAll();
    }

    private void applyTabStyling() {
        styleTabButton(tabModsBtn, activeTab == Tab.MODS);
        styleTabButton(tabSavesBtn, activeTab == Tab.SAVES);
    }

    private void styleTabButton(Button btn, boolean selected) {
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(selected ? Color.parseColor("#2B261C") : COL_PANEL);
        bg.setStroke(dp(1), selected ? COL_SAND : COL_BORDER);
        bg.setCornerRadius(dp(2));
        btn.setBackground(bg);
        btn.setTextColor(selected ? COL_SAND : COL_MUTED);
    }

    private void refreshAll() {
        lastInspection = TargetAppInspector.inspect(this);
        switch (lastInspection.status) {
            case OFFLINE_BASE_OK:
                targetStatusView.setText("OFFLINE NO-GPGS BASE APK READY (v" + lastInspection.versionName + ")");
                targetStatusView.setTextColor(COL_OK);
                targetDetailView.setText("Signed with Offline Mod Keystore (GPGS disabled). Local saves are safe.");
                break;
            case OFFICIAL_OR_UNKNOWN_BAN_RISK:
                targetStatusView.setText("OFFICIAL / GPGS APK DETECTED (BAN RISK!)");
                targetStatusView.setTextColor(COL_WARN_BORDER);
                targetDetailView.setText("Installed v" + lastInspection.versionName
                        + " is NOT signed with the Offline No-GPGS Base key. Do NOT inject mods into a Play Store account!");
                break;
            case NOT_INSTALLED:
            default:
                targetStatusView.setText("DAY R BASE APK NOT INSTALLED");
                targetStatusView.setTextColor(COL_SAND);
                targetDetailView.setText("Install DayR_1.920.1.2_offline_base_signed.apk from PC Day R Launcher first.");
                break;
        }

        renderModsList();
        renderSavesList();
    }

    private void renderModsList() {
        String report = modStore.getLastModReport();
        if (report == null || report.isEmpty()) {
            diagSummaryView.setText("Boot log: none yet. Swipe Day R closed if already running, then tap SYNC & LAUNCH.");
            diagSummaryView.setTextColor(COL_MUTED);
        } else {
            String firstLine = report.split("\n", 2)[0];
            diagSummaryView.setText("Last boot: " + firstLine);
            diagSummaryView.setTextColor(report.contains("Hooks fired (0)") ? COL_SAND : COL_OK);
        }

        List<ModEntry> mods = modStore.listMods();
        int enabledCount = 0;
        for (ModEntry m : mods) {
            if (m.enabled) enabledCount++;
        }
        modCountView.setText("INSTALLED MODS (" + enabledCount + " ENABLED / " + mods.size() + " TOTAL)");

        modsListContainer.removeAllViews();
        if (mods.isEmpty()) {
            TextView empty = new TextView(this);
            empty.setText("No mods installed yet. Tap IMPORT MOD (.ZIP / .JSON) to add one.");
            empty.setTextColor(COL_MUTED);
            empty.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
            empty.setPadding(dp(4), dp(12), dp(4), dp(12));
            modsListContainer.addView(empty);
            return;
        }

        for (ModEntry mod : mods) {
            LinearLayout card = makeBox(COL_PANEL, mod.enabled ? COL_SAND : COL_BORDER);
            LinearLayout top = new LinearLayout(this);
            top.setOrientation(LinearLayout.HORIZONTAL);
            top.setGravity(Gravity.CENTER_VERTICAL);

            TextView badge = new TextView(this);
            badge.setText(mod.kind == ModEntry.Kind.FOLDER_LUA ? "[LUA]" : "[JSON]");
            badge.setTextColor(mod.kind == ModEntry.Kind.FOLDER_LUA ? COL_SAND : COL_OK);
            badge.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            badge.setTypeface(Typeface.DEFAULT_BOLD);
            badge.setPadding(0, 0, dp(8), 0);
            top.addView(badge);

            TextView nameTv = new TextView(this);
            nameTv.setText(mod.name + "  v" + mod.version);
            nameTv.setTextColor(COL_BONE);
            nameTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
            nameTv.setTypeface(Typeface.DEFAULT_BOLD);
            top.addView(nameTv, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

            Switch sw = new Switch(this);
            sw.setChecked(mod.enabled);
            sw.setOnCheckedChangeListener((btn, checked) -> {
                modStore.setEnabled(mod.id, checked);
                refreshAll();
            });
            top.addView(sw);
            card.addView(top);

            if (!mod.description.isEmpty()) {
                TextView descTv = new TextView(this);
                descTv.setText(mod.description);
                descTv.setTextColor(COL_MUTED);
                descTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
                descTv.setPadding(0, dp(4), 0, dp(6));
                card.addView(descTv);
            }

            LinearLayout actions = new LinearLayout(this);
            actions.setOrientation(LinearLayout.HORIZONTAL);
            Button inspectBtn = makeSmallButton("INSPECT", COL_SAND);
            inspectBtn.setOnClickListener(v -> showModPreview(mod));
            actions.addView(inspectBtn);

            Button delBtn = makeSmallButton("DELETE", COL_WARN_BORDER);
            LinearLayout.LayoutParams delLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            delLp.leftMargin = dp(8);
            delBtn.setOnClickListener(v -> confirmDeleteMod(mod));
            actions.addView(delBtn, delLp);

            card.addView(actions);
            modsListContainer.addView(card, lpWithBottomMargin(8));
        }
    }

    private void renderSavesList() {
        String lastRes = saveStore.getLastResult();
        if (lastRes == null || lastRes.isEmpty()) {
            saveStatusView.setVisibility(View.GONE);
        } else {
            saveStatusView.setVisibility(View.VISIBLE);
            saveStatusView.setText("Status: " + lastRes);
        }

        List<SaveStore.SaveSnapshot> snaps = saveStore.listSnapshots();
        savesListContainer.removeAllViews();
        if (snaps.isEmpty()) {
            TextView empty = new TextView(this);
            empty.setText("No offline save snapshots stored yet. Tap EXTRACT FROM DAY R to back up your current phone save, or IMPORT SAVE (.ZIP) from PC.");
            empty.setTextColor(COL_MUTED);
            empty.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
            empty.setPadding(dp(4), dp(12), dp(4), dp(12));
            savesListContainer.addView(empty);
            return;
        }

        SimpleDateFormat sdf = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US);
        for (SaveStore.SaveSnapshot snap : snaps) {
            LinearLayout card = makeBox(COL_PANEL, COL_BORDER);
            TextView nameTv = new TextView(this);
            nameTv.setText(snap.fileName);
            nameTv.setTextColor(COL_BONE);
            nameTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
            nameTv.setTypeface(Typeface.DEFAULT_BOLD);
            card.addView(nameTv);

            String meta = sdf.format(new Date(snap.lastModifiedMs))
                    + "  |  " + snap.fileCount + " file(s)  |  "
                    + String.format(Locale.US, "%.1f KB", snap.totalBytes / 1024.0);
            TextView metaTv = new TextView(this);
            metaTv.setText(meta);
            metaTv.setTextColor(COL_SAND);
            metaTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            metaTv.setPadding(0, dp(2), 0, dp(2));
            card.addView(metaTv);

            TextView filesTv = new TextView(this);
            filesTv.setText("Files: " + String.join(", ", snap.fileNames));
            filesTv.setTextColor(COL_MUTED);
            filesTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            filesTv.setPadding(0, 0, 0, dp(8));
            card.addView(filesTv);

            LinearLayout actions = new LinearLayout(this);
            actions.setOrientation(LinearLayout.HORIZONTAL);

            Button loadBtn = makeSmallButton("LOAD INTO GAME", COL_OK);
            loadBtn.setOnClickListener(v -> onRestoreSaveClicked(snap));
            actions.addView(loadBtn);

            Button exportBtn = makeSmallButton("EXPORT .ZIP", COL_SAND);
            LinearLayout.LayoutParams exLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            exLp.leftMargin = dp(8);
            exportBtn.setOnClickListener(v -> startExportSnapshot(snap));
            actions.addView(exportBtn, exLp);

            Button delBtn = makeSmallButton("DELETE", COL_WARN_BORDER);
            LinearLayout.LayoutParams delLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            delLp.leftMargin = dp(8);
            delBtn.setOnClickListener(v -> confirmDeleteSnapshot(snap));
            actions.addView(delBtn, delLp);

            card.addView(actions);
            savesListContainer.addView(card, lpWithBottomMargin(8));
        }
    }

    private boolean ensureOfflineTargetReady() {
        refreshAll();
        if (lastInspection.status == TargetAppInspector.Status.NOT_INSTALLED) {
            new AlertDialog.Builder(this)
                    .setTitle("Base APK Not Installed")
                    .setMessage("Install DayR_1.920.1.2_offline_base_signed.apk (built by the PC Day R Launcher with Google Play Games disabled) first.")
                    .setPositiveButton("OK", null)
                    .show();
            return false;
        }
        if (lastInspection.status == TargetAppInspector.Status.OFFICIAL_OR_UNKNOWN_BAN_RISK) {
            new AlertDialog.Builder(this)
                    .setTitle("CRITICAL ACCOUNT BAN WARNING")
                    .setMessage("The installed Day R app (v" + lastInspection.versionName + ") does NOT match the Offline No-GPGS Base APK signature.\n\n"
                            + "Injecting mods or modified saves while Google Play Games / online authentication is active WILL get your Day R account banned!\n\n"
                            + "Install DayR_1.920.1.2_offline_base_signed.apk instead.")
                    .setPositiveButton("Cancel (Stay Safe)", null)
                    .show();
            return false;
        }
        return true;
    }

    private void onLaunchModsClicked() {
        if (!ensureOfflineTargetReady()) {
            return;
        }
        int enabledCount = 0;
        for (ModEntry m : modStore.listMods()) {
            if (m.enabled) enabledCount++;
        }
        final int activeMods = enabledCount;
        if (activeMods == 0) {
            startSyncAndLaunch(ModSyncService.SAVE_MODE_NONE, null, "Syncing 0 mods & launching Day R...");
            return;
        }

        new AlertDialog.Builder(this)
                .setTitle("ACCOUNT BAN WARNING")
                .setMessage("You are about to inject " + activeMods + " mod(s) into Offline Day R.\n\n"
                        + "WARNING: Never restore or link an online / Google Play Games account with modded builds, or your account WILL be banned.\n\n"
                        + "Continue offline with " + activeMods + " enabled mod(s)?")
                .setPositiveButton("Confirm Offline Launch", (d, w) ->
                        startSyncAndLaunch(ModSyncService.SAVE_MODE_NONE, null,
                                "Sync server active (" + activeMods + " mods) — launching Day R..."))
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void onExtractSaveClicked() {
        if (!ensureOfflineTargetReady()) {
            return;
        }
        new AlertDialog.Builder(this)
                .setTitle("Extract Offline Save")
                .setMessage("Day R will launch briefly to send its local save files (data_*.txt, profile.txt, setting.lua, config.cfg) to the Mod Loader Vault.\n\nProceed?")
                .setPositiveButton("Extract & Launch", (d, w) ->
                        startSyncAndLaunch(ModSyncService.SAVE_MODE_EXTRACT, null,
                                "Extracting save on Day R startup..."))
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void onRestoreSaveClicked(SaveStore.SaveSnapshot snap) {
        if (!ensureOfflineTargetReady()) {
            return;
        }
        new AlertDialog.Builder(this)
                .setTitle("Load Offline Save into Day R")
                .setMessage("This will overwrite Day R's active offline save with:\n" + snap.fileName + " (" + snap.fileCount + " file(s))\n\n"
                        + "Your current Day R save will be automatically backed up to the vault first before replacement.\n\n"
                        + "ACCOUNT BAN WARNING: Never restore offline/modded saves onto a Play Games online account.\n\nContinue?")
                .setPositiveButton("Auto-Backup & Load Save", (d, w) ->
                        startSyncAndLaunch(ModSyncService.SAVE_MODE_RESTORE, snap.fileName,
                                "Auto-backing up & loading `" + snap.fileName + "` into Day R..."))
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void startSyncAndLaunch(String saveMode, String snapshotFile, String toastMsg) {
        Intent svc = new Intent(this, ModSyncService.class);
        svc.putExtra(ModSyncService.EXTRA_SAVE_MODE, saveMode);
        if (snapshotFile != null) {
            svc.putExtra(ModSyncService.EXTRA_SNAPSHOT_FILE, snapshotFile);
        }
        startForegroundService(svc);

        Intent launch = getPackageManager().getLaunchIntentForPackage(TargetAppInspector.TARGET_PACKAGE);
        if (launch == null) {
            Toast.makeText(this, "Unable to open Day R package", Toast.LENGTH_LONG).show();
            return;
        }
        launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        Toast.makeText(this, toastMsg, Toast.LENGTH_SHORT).show();
        startActivity(launch);
    }

    private void openFilePicker(int reqCode) {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[]{"application/zip", "application/json", "text/plain", "application/octet-stream"});
        startActivityForResult(intent, reqCode);
    }

    private void startExportSnapshot(SaveStore.SaveSnapshot snap) {
        pendingExportSnapshot = snap.fileName;
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("application/zip");
        intent.putExtra(Intent.EXTRA_TITLE, snap.fileName);
        startActivityForResult(intent, REQ_EXPORT_SAVE);
    }

    private void handleImportModUri(Uri uri) {
        String name = resolveDisplayName(uri, "imported_mod.zip");
        try (InputStream is = getContentResolver().openInputStream(uri)) {
            if (is == null) throw new IllegalStateException("Cannot open selected file");
            String importedId = modStore.importModStream(name, is);
            Toast.makeText(this, "Imported mod: " + importedId, Toast.LENGTH_SHORT).show();
            refreshAll();
        } catch (Exception e) {
            showErrorDialog("Mod Import Failed", e.getMessage());
        }
    }

    private void handleImportSaveUri(Uri uri) {
        String name = resolveDisplayName(uri, "imported_save.zip");
        try (InputStream is = getContentResolver().openInputStream(uri)) {
            if (is == null) throw new IllegalStateException("Cannot open selected save zip");
            String zipName = saveStore.importSaveZip(name, is);
            saveStore.setLastResult("Imported save snapshot: " + zipName);
            Toast.makeText(this, "Imported save: " + zipName, Toast.LENGTH_SHORT).show();
            refreshAll();
        } catch (Exception e) {
            showErrorDialog("Save Import Failed", e.getMessage());
        }
    }

    private void handleExportSaveUri(Uri uri) {
        String snapName = pendingExportSnapshot;
        pendingExportSnapshot = null;
        if (snapName == null) return;
        try (OutputStream os = getContentResolver().openOutputStream(uri)) {
            if (os == null) throw new IllegalStateException("Cannot write destination zip");
            saveStore.exportSnapshotToStream(snapName, os);
            Toast.makeText(this, "Exported " + snapName, Toast.LENGTH_SHORT).show();
        } catch (Exception e) {
            showErrorDialog("Save Export Failed", e.getMessage());
        }
    }

    private void showErrorDialog(String title, String message) {
        new AlertDialog.Builder(this)
                .setTitle(title)
                .setMessage(message)
                .setPositiveButton("OK", null)
                .show();
    }

    private String resolveDisplayName(Uri uri, String fallback) {
        try (Cursor c = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (idx >= 0) {
                    String n = c.getString(idx);
                    if (n != null && !n.isEmpty()) return n;
                }
            }
        } catch (Exception ignored) {
        }
        String path = uri.getLastPathSegment();
        return path != null ? path : fallback;
    }

    private void showModPreview(ModEntry mod) {
        ScrollView sv = new ScrollView(this);
        TextView tv = new TextView(this);
        tv.setText(mod.preview.isEmpty() ? "(empty)" : mod.preview);
        tv.setTypeface(Typeface.MONOSPACE);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        tv.setPadding(dp(14), dp(10), dp(14), dp(10));
        sv.addView(tv);
        new AlertDialog.Builder(this)
                .setTitle(mod.name)
                .setView(sv)
                .setPositiveButton("Close", null)
                .show();
    }

    private void showModReportDialog() {
        String report = modStore.getLastModReport();
        ScrollView sv = new ScrollView(this);
        TextView tv = new TextView(this);
        tv.setText((report == null || report.isEmpty())
                ? "No diagnostic report received from Day R yet.\n\nMake sure Day R is fully closed (swipe away from Recents), then tap SYNC & LAUNCH DAY R."
                : report);
        tv.setTypeface(Typeface.MONOSPACE);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        tv.setPadding(dp(14), dp(10), dp(14), dp(10));
        sv.addView(tv);
        new AlertDialog.Builder(this)
                .setTitle("Mod Loader Runtime Log")
                .setView(sv)
                .setPositiveButton("Close", null)
                .show();
    }

    private void confirmDeleteMod(ModEntry mod) {
        new AlertDialog.Builder(this)
                .setTitle("Delete Mod")
                .setMessage("Remove `" + mod.name + "` from Mod Loader storage?")
                .setPositiveButton("Delete", (d, w) -> {
                    modStore.deleteMod(mod);
                    refreshAll();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void confirmDeleteSnapshot(SaveStore.SaveSnapshot snap) {
        new AlertDialog.Builder(this)
                .setTitle("Delete Save Snapshot")
                .setMessage("Delete `" + snap.fileName + "` from vault?")
                .setPositiveButton("Delete", (d, w) -> {
                    saveStore.deleteSnapshot(snap.fileName);
                    refreshAll();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private LinearLayout makeBox(int bgColor, int strokeColor) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(12), dp(10), dp(12), dp(10));
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(bgColor);
        bg.setStroke(dp(1), strokeColor);
        bg.setCornerRadius(dp(3));
        box.setBackground(bg);
        return box;
    }

    private Button makeSmallButton(String label, int textColor) {
        Button b = new Button(this);
        b.setText(label);
        b.setTextColor(textColor);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
        b.setMinHeight(0);
        b.setMinimumHeight(0);
        b.setPadding(dp(10), dp(6), dp(10), dp(6));
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(Color.parseColor("#2A2822"));
        bg.setStroke(dp(1), COL_BORDER);
        bg.setCornerRadius(dp(2));
        b.setBackground(bg);
        return b;
    }

    private Button makeActionButton(String label, int bgColor, int textColor) {
        Button b = new Button(this);
        b.setText(label);
        b.setTextColor(textColor);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(bgColor);
        bg.setStroke(dp(1), COL_SAND);
        bg.setCornerRadius(dp(3));
        b.setBackground(bg);
        return b;
    }

    private LinearLayout.LayoutParams lpWithBottomMargin(int bottomDp) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.bottomMargin = dp(bottomDp);
        return lp;
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }
}

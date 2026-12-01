package com.rebase.dayrmodloader;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

public final class MainActivity extends Activity {
    private static final int REQ_IMPORT_MOD = 9001;
    private static final int REQ_IMPORT_SAVE = 9002;
    private static final int REQ_EXPORT_SAVE = 9003;
    private static final int REQ_PICK_SOURCE_APK = 9004;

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
        SAVES,
        INSTALL
    }

    private Tab activeTab = Tab.MODS;
    private String lang = Strings.LANG_EN;
    private ModStore modStore;
    private SaveStore saveStore;
    private TargetAppInspector.InspectionResult lastInspection;

    private TextView targetStatusView;
    private TextView targetDetailView;
    private Button goInstallTabBtn;

    private Button tabModsBtn;
    private Button tabSavesBtn;
    private Button tabInstallBtn;

    private LinearLayout modsTabContainer;
    private TextView diagSummaryView;
    private TextView modCountView;
    private LinearLayout modsListContainer;

    private LinearLayout savesTabContainer;
    private TextView saveStatusView;
    private LinearLayout savesListContainer;

    private LinearLayout installTabContainer;
    private TextView installBuiltStatusView;
    private ProgressBar installProgressBar;
    private TextView installProgressView;
    private Switch infiniteCapsSwitch;
    private Switch unlockPremiumSwitch;
    private Button patchInstalledBtn;
    private Button buildFromFileBtn;
    private Button installOfflineBtn;

    private volatile boolean isBuildingApk = false;
    private volatile int lastInstallProgressPct = 0;
    private volatile String lastInstallProgressMsg = "";

    private String pendingExportSnapshot;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        lang = Strings.getLang(this);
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
        } else if (requestCode == REQ_PICK_SOURCE_APK) {
            handlePickSourceApkUri(uri);
        }
    }

    private void buildUi() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(COL_BG);
        root.setPadding(dp(14), dp(14), dp(14), dp(14));

        // Header + EN | VI pill
        LinearLayout headerRow = new LinearLayout(this);
        headerRow.setOrientation(LinearLayout.HORIZONTAL);
        headerRow.setGravity(Gravity.CENTER_VERTICAL);

        TextView title = new TextView(this);
        title.setText(Strings.headerTitle(lang));
        title.setTextColor(COL_SAND);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 17f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        headerRow.addView(title, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button langBtn = makeSmallButton(Strings.isVi(lang) ? "VI | en" : "EN | vi", COL_SAND);
        langBtn.setOnClickListener(v -> {
            String next = Strings.isVi(lang) ? Strings.LANG_EN : Strings.LANG_VI;
            Strings.setLang(this, next);
            lang = next;
            buildUi();
            refreshAll();
        });
        headerRow.addView(langBtn);
        root.addView(headerRow);

        TextView subtitle = new TextView(this);
        subtitle.setText(Strings.headerSubtitle(lang));
        subtitle.setTextColor(COL_MUTED);
        subtitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        subtitle.setPadding(0, dp(2), 0, dp(8));
        root.addView(subtitle);

        // Mandatory Account Ban Warning Banner
        LinearLayout banCard = makeBox(COL_WARN_BG, COL_WARN_BORDER);
        TextView banHead = new TextView(this);
        banHead.setText(Strings.banTitle(lang));
        banHead.setTextColor(COL_WARN_BORDER);
        banHead.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        banHead.setTypeface(Typeface.DEFAULT_BOLD);
        banCard.addView(banHead);

        TextView banBody = new TextView(this);
        banBody.setText(Strings.banBody(lang));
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

        Button refreshBtn = makeSmallButton(Strings.btnRefresh(lang), COL_SAND);
        refreshBtn.setOnClickListener(v -> refreshAll());
        targetTop.addView(refreshBtn);
        targetCard.addView(targetTop);

        targetDetailView = new TextView(this);
        targetDetailView.setTextColor(COL_MUTED);
        targetDetailView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        targetDetailView.setPadding(0, dp(3), 0, 0);
        targetCard.addView(targetDetailView);

        goInstallTabBtn = makeSmallButton(Strings.btnGoInstallTab(lang), COL_SAND);
        LinearLayout.LayoutParams goLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        goLp.topMargin = dp(6);
        goInstallTabBtn.setOnClickListener(v -> switchTab(Tab.INSTALL));
        goInstallTabBtn.setVisibility(View.GONE);
        targetCard.addView(goInstallTabBtn, goLp);
        root.addView(targetCard, lpWithBottomMargin(8));

        // Tab Switcher (MODS | OFFLINE SAVES | INSTALL BASE)
        LinearLayout tabsRow = new LinearLayout(this);
        tabsRow.setOrientation(LinearLayout.HORIZONTAL);
        tabModsBtn = makeActionButton(Strings.tabMods(lang), COL_PANEL, COL_SAND);
        tabModsBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        tabModsBtn.setOnClickListener(v -> switchTab(Tab.MODS));
        LinearLayout.LayoutParams tabLp1 = new LinearLayout.LayoutParams(0, dp(38), 1f);
        tabLp1.rightMargin = dp(5);
        tabsRow.addView(tabModsBtn, tabLp1);

        tabSavesBtn = makeActionButton(Strings.tabSaves(lang), COL_PANEL, COL_MUTED);
        tabSavesBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        tabSavesBtn.setOnClickListener(v -> switchTab(Tab.SAVES));
        LinearLayout.LayoutParams tabLp2 = new LinearLayout.LayoutParams(0, dp(38), 1f);
        tabLp2.rightMargin = dp(5);
        tabsRow.addView(tabSavesBtn, tabLp2);

        tabInstallBtn = makeActionButton(Strings.tabInstall(lang), COL_PANEL, COL_MUTED);
        tabInstallBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        tabInstallBtn.setOnClickListener(v -> switchTab(Tab.INSTALL));
        LinearLayout.LayoutParams tabLp3 = new LinearLayout.LayoutParams(0, dp(38), 1.15f);
        tabsRow.addView(tabInstallBtn, tabLp3);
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

        Button logBtn = makeSmallButton(Strings.btnViewLog(lang), COL_SAND);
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
        Button importModBtn = makeActionButton(Strings.btnImportMod(lang), Color.parseColor("#2A2822"), COL_BONE);
        importModBtn.setOnClickListener(v -> openFilePicker(REQ_IMPORT_MOD));
        LinearLayout.LayoutParams ml = new LinearLayout.LayoutParams(0, dp(46), 1f);
        ml.rightMargin = dp(8);
        modsBottom.addView(importModBtn, ml);

        Button launchBtn = makeActionButton(Strings.btnSyncLaunch(lang), COL_SAND, Color.parseColor("#14130F"));
        launchBtn.setOnClickListener(v -> onLaunchModsClicked());
        modsBottom.addView(launchBtn, new LinearLayout.LayoutParams(0, dp(46), 1f));
        modsTabContainer.addView(modsBottom);
        root.addView(modsTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- OFFLINE SAVES TAB ---
        savesTabContainer = new LinearLayout(this);
        savesTabContainer.setOrientation(LinearLayout.VERTICAL);

        LinearLayout saveInfoBox = makeBox(COL_PANEL, COL_BORDER);
        TextView saveNote = new TextView(this);
        saveNote.setText(Strings.saveInfoNote(lang));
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

        Button importSaveBtn = makeActionButton(Strings.btnImportSave(lang), Color.parseColor("#2A2822"), COL_BONE);
        importSaveBtn.setOnClickListener(v -> openFilePicker(REQ_IMPORT_SAVE));
        LinearLayout.LayoutParams sl = new LinearLayout.LayoutParams(0, dp(46), 1f);
        sl.rightMargin = dp(8);
        savesBottom.addView(importSaveBtn, sl);

        Button extractBtn = makeActionButton(Strings.btnExtractSave(lang), COL_SAND, Color.parseColor("#14130F"));
        extractBtn.setOnClickListener(v -> onExtractSaveClicked());
        savesBottom.addView(extractBtn, new LinearLayout.LayoutParams(0, dp(46), 1f));
        savesTabContainer.addView(savesBottom);
        root.addView(savesTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- INSTALL BASE TAB ---
        installTabContainer = new LinearLayout(this);
        installTabContainer.setOrientation(LinearLayout.VERTICAL);

        ScrollView installScroll = new ScrollView(this);
        LinearLayout installInner = new LinearLayout(this);
        installInner.setOrientation(LinearLayout.VERTICAL);

        LinearLayout installIntroBox = makeBox(COL_PANEL, COL_BORDER);
        TextView installIntroTitle = new TextView(this);
        installIntroTitle.setText(Strings.installIntroTitle(lang));
        installIntroTitle.setTextColor(COL_SAND);
        installIntroTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        installIntroTitle.setTypeface(Typeface.DEFAULT_BOLD);
        installIntroBox.addView(installIntroTitle);

        TextView installIntroBody = new TextView(this);
        installIntroBody.setText(Strings.installIntroBody(lang));
        installIntroBody.setTextColor(COL_BONE);
        installIntroBody.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        installIntroBody.setPadding(0, dp(4), 0, 0);
        installIntroBox.addView(installIntroBody);
        installInner.addView(installIntroBox, lpWithBottomMargin(8));

        LinearLayout progressBox = makeBox(COL_PANEL, COL_BORDER);
        installBuiltStatusView = new TextView(this);
        installBuiltStatusView.setTextColor(COL_OK);
        installBuiltStatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        installBuiltStatusView.setTypeface(Typeface.DEFAULT_BOLD);
        progressBox.addView(installBuiltStatusView);

        installProgressBar = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        installProgressBar.setMax(100);
        installProgressBar.setProgress(lastInstallProgressPct);
        LinearLayout.LayoutParams pbLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        pbLp.topMargin = dp(8);
        pbLp.bottomMargin = dp(4);
        progressBox.addView(installProgressBar, pbLp);

        installProgressView = new TextView(this);
        installProgressView.setTextColor(COL_MUTED);
        installProgressView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        installProgressView.setText(lastInstallProgressMsg);
        progressBox.addView(installProgressView);
        installInner.addView(progressBox, lpWithBottomMargin(8));

        LinearLayout optsBox = makeBox(COL_PANEL, COL_BORDER);
        TextView optsHeader = new TextView(this);
        optsHeader.setText(Strings.installOptionsTitle(lang));
        optsHeader.setTextColor(COL_SAND);
        optsHeader.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        optsHeader.setTypeface(Typeface.DEFAULT_BOLD);
        optsBox.addView(optsHeader);

        LinearLayout capsRow = new LinearLayout(this);
        capsRow.setOrientation(LinearLayout.HORIZONTAL);
        capsRow.setGravity(Gravity.CENTER_VERTICAL);
        capsRow.setPadding(0, dp(6), 0, 0);

        LinearLayout capsTextCol = new LinearLayout(this);
        capsTextCol.setOrientation(LinearLayout.VERTICAL);

        TextView capsTitle = new TextView(this);
        capsTitle.setText(Strings.optInfiniteCapsTitle(lang));
        capsTitle.setTextColor(COL_BONE);
        capsTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        capsTitle.setTypeface(Typeface.DEFAULT_BOLD);
        capsTextCol.addView(capsTitle);

        TextView capsDesc = new TextView(this);
        capsDesc.setText(Strings.optInfiniteCapsDesc(lang));
        capsDesc.setTextColor(COL_MUTED);
        capsDesc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
        capsTextCol.addView(capsDesc);

        capsRow.addView(capsTextCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        infiniteCapsSwitch = new Switch(this);
        infiniteCapsSwitch.setChecked(Strings.getInfiniteCapsOption(this));
        infiniteCapsSwitch.setOnCheckedChangeListener((btn, checked) -> Strings.setInfiniteCapsOption(this, checked));
        capsRow.addView(infiniteCapsSwitch);
        optsBox.addView(capsRow);

        View optsDivider = new View(this);
        optsDivider.setBackgroundColor(COL_BORDER);
        LinearLayout.LayoutParams divLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(1));
        divLp.topMargin = dp(8);
        divLp.bottomMargin = dp(6);
        optsBox.addView(optsDivider, divLp);

        LinearLayout premiumRow = new LinearLayout(this);
        premiumRow.setOrientation(LinearLayout.HORIZONTAL);
        premiumRow.setGravity(Gravity.CENTER_VERTICAL);

        LinearLayout premTextCol = new LinearLayout(this);
        premTextCol.setOrientation(LinearLayout.VERTICAL);

        TextView premTitle = new TextView(this);
        premTitle.setText(Strings.optUnlockPremiumTitle(lang));
        premTitle.setTextColor(COL_BONE);
        premTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        premTitle.setTypeface(Typeface.DEFAULT_BOLD);
        premTextCol.addView(premTitle);

        TextView premDesc = new TextView(this);
        premDesc.setText(Strings.optUnlockPremiumDesc(lang));
        premDesc.setTextColor(COL_MUTED);
        premDesc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
        premTextCol.addView(premDesc);

        premiumRow.addView(premTextCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        unlockPremiumSwitch = new Switch(this);
        unlockPremiumSwitch.setChecked(Strings.getUnlockPremiumOption(this));
        unlockPremiumSwitch.setOnCheckedChangeListener((btn, checked) -> Strings.setUnlockPremiumOption(this, checked));
        premiumRow.addView(unlockPremiumSwitch);
        optsBox.addView(premiumRow);

        installInner.addView(optsBox, lpWithBottomMargin(10));

        patchInstalledBtn = makeActionButton(Strings.btnPatchInstalled(lang), COL_SAND, Color.parseColor("#14130F"));
        patchInstalledBtn.setOnClickListener(v -> onPatchInstalledClicked());
        installInner.addView(patchInstalledBtn, makeButtonLp(48, 8));

        buildFromFileBtn = makeActionButton(Strings.btnBuildFromFile(lang), Color.parseColor("#2A2822"), COL_BONE);
        buildFromFileBtn.setOnClickListener(v -> openSourceApkPicker());
        installInner.addView(buildFromFileBtn, makeButtonLp(46, 12));

        installOfflineBtn = makeActionButton(Strings.btnInstallOffline(lang), COL_OK, Color.parseColor("#10140D"));
        installOfflineBtn.setOnClickListener(v -> onInstallOfflineClicked());
        installInner.addView(installOfflineBtn, makeButtonLp(48, 8));

        installScroll.addView(installInner);
        installTabContainer.addView(installScroll, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        root.addView(installTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        setContentView(root);
        applyActiveTabVisibility();
        updateBuildButtonsState();
    }

    private LinearLayout.LayoutParams makeButtonLp(int heightDp, int bottomMarginDp) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(heightDp));
        lp.bottomMargin = dp(bottomMarginDp);
        return lp;
    }

    private void switchTab(Tab tab) {
        activeTab = tab;
        applyActiveTabVisibility();
        refreshAll();
    }

    private void applyActiveTabVisibility() {
        modsTabContainer.setVisibility(activeTab == Tab.MODS ? View.VISIBLE : View.GONE);
        savesTabContainer.setVisibility(activeTab == Tab.SAVES ? View.VISIBLE : View.GONE);
        installTabContainer.setVisibility(activeTab == Tab.INSTALL ? View.VISIBLE : View.GONE);
        applyTabStyling();
    }

    private void applyTabStyling() {
        styleTabButton(tabModsBtn, activeTab == Tab.MODS);
        styleTabButton(tabSavesBtn, activeTab == Tab.SAVES);
        styleTabButton(tabInstallBtn, activeTab == Tab.INSTALL);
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
                targetStatusView.setText(Strings.targetOfflineReady(lang, lastInspection.versionName));
                targetStatusView.setTextColor(COL_OK);
                targetDetailView.setText(Strings.targetOfflineDetail(lang));
                goInstallTabBtn.setVisibility(View.GONE);
                break;
            case OFFICIAL_OR_UNKNOWN_BAN_RISK:
                targetStatusView.setText(Strings.targetOfficialRisk(lang, lastInspection.versionName));
                targetStatusView.setTextColor(COL_WARN_BORDER);
                targetDetailView.setText(Strings.targetOfficialDetail(lang, lastInspection.versionName));
                goInstallTabBtn.setVisibility(View.VISIBLE);
                break;
            case NOT_INSTALLED:
            default:
                if (lastInspection.cloneHasPairip) {
                    targetStatusView.setText(Strings.targetClonePairipTitle(lang));
                    targetStatusView.setTextColor(COL_WARN_BORDER);
                    targetDetailView.setText(Strings.targetClonePairipDetail(lang));
                } else if (lastInspection.premiumOnlyInstalled) {
                    targetStatusView.setText(Strings.targetPremiumOnlyTitle(lang, lastInspection.officialVersionName));
                    targetStatusView.setTextColor(COL_SAND);
                    targetDetailView.setText(Strings.targetPremiumOnlyDetail(lang));
                } else {
                    targetStatusView.setText(Strings.targetNotInstalled(lang));
                    targetStatusView.setTextColor(COL_SAND);
                    targetDetailView.setText(Strings.targetNotInstalledDetail(lang));
                }
                goInstallTabBtn.setVisibility(View.VISIBLE);
                break;
        }

        renderModsList();
        renderSavesList();
        renderInstallStatus();
    }

    private void renderModsList() {
        String report = modStore.getLastModReport();
        if (report == null || report.isEmpty()) {
            diagSummaryView.setText(Strings.modDiagNone(lang));
            diagSummaryView.setTextColor(COL_MUTED);
        } else {
            String firstLine = report.split("\n", 2)[0];
            diagSummaryView.setText(Strings.modDiagLast(lang, firstLine));
            diagSummaryView.setTextColor(report.contains("Hooks fired (0)") ? COL_SAND : COL_OK);
        }

        List<ModEntry> mods = modStore.listMods();
        int enabledCount = 0;
        for (ModEntry m : mods) {
            if (m.enabled) enabledCount++;
        }
        modCountView.setText(Strings.modsCount(lang, enabledCount, mods.size()));

        modsListContainer.removeAllViews();
        if (mods.isEmpty()) {
            TextView empty = new TextView(this);
            empty.setText(Strings.modsEmpty(lang));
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
            Button inspectBtn = makeSmallButton(Strings.btnInspect(lang), COL_SAND);
            inspectBtn.setOnClickListener(v -> showModPreview(mod));
            actions.addView(inspectBtn);

            Button delBtn = makeSmallButton(Strings.btnDelete(lang), COL_WARN_BORDER);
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
            saveStatusView.setText(lastRes);
        }

        List<SaveStore.SaveSnapshot> snaps = saveStore.listSnapshots();
        savesListContainer.removeAllViews();
        if (snaps.isEmpty()) {
            TextView empty = new TextView(this);
            empty.setText(Strings.savesEmpty(lang));
            empty.setTextColor(COL_MUTED);
            empty.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
            empty.setPadding(dp(4), dp(12), dp(4), dp(12));
            savesListContainer.addView(empty);
            return;
        }

        SimpleDateFormat sdf = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US);
        Map<String, ModEntry> installedById = buildInstalledModMap();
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

            TextView modsTv = new TextView(this);
            modsTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            modsTv.setPadding(0, dp(2), 0, dp(4));
            if (!snap.hasModMeta) {
                modsTv.setText(Strings.saveModsUnknown(lang));
                modsTv.setTextColor(COL_MUTED);
            } else if (snap.requiredMods.isEmpty()) {
                modsTv.setText(Strings.saveModsVanilla(lang));
                modsTv.setTextColor(COL_MUTED);
            } else {
                List<String> okNames = new ArrayList<>();
                List<String> badNames = new ArrayList<>();
                for (SaveStore.SavedModRef ref : snap.requiredMods) {
                    ModEntry cur = installedById.get(ref.id);
                    if (cur == null) {
                        badNames.add(ref.name + " [NOT INSTALLED]");
                    } else if (!cur.enabled) {
                        badNames.add(cur.name + " [DISABLED]");
                    } else {
                        okNames.add(cur.name);
                    }
                }
                if (!badNames.isEmpty()) {
                    modsTv.setText(Strings.saveModsMissingBadge(lang, String.join(", ", badNames)));
                    modsTv.setTextColor(COL_WARN_BORDER);
                } else {
                    modsTv.setText(Strings.saveModsOk(lang, String.join(", ", okNames)));
                    modsTv.setTextColor(COL_OK);
                }
            }
            card.addView(modsTv);

            TextView filesTv = new TextView(this);
            filesTv.setText("Files: " + String.join(", ", snap.fileNames));
            filesTv.setTextColor(COL_MUTED);
            filesTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            filesTv.setPadding(0, 0, 0, dp(8));
            card.addView(filesTv);

            LinearLayout actions = new LinearLayout(this);
            actions.setOrientation(LinearLayout.HORIZONTAL);

            Button loadBtn = makeSmallButton(Strings.btnLoadSave(lang), COL_OK);
            loadBtn.setOnClickListener(v -> onRestoreSaveClicked(snap));
            actions.addView(loadBtn);

            Button exportBtn = makeSmallButton(Strings.btnExportSave(lang), COL_SAND);
            LinearLayout.LayoutParams exLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            exLp.leftMargin = dp(8);
            exportBtn.setOnClickListener(v -> startExportSnapshot(snap));
            actions.addView(exportBtn, exLp);

            Button delBtn = makeSmallButton(Strings.btnDelete(lang), COL_WARN_BORDER);
            LinearLayout.LayoutParams delLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            delLp.leftMargin = dp(8);
            delBtn.setOnClickListener(v -> confirmDeleteSnapshot(snap));
            actions.addView(delBtn, delLp);

            card.addView(actions);
            savesListContainer.addView(card, lpWithBottomMargin(8));
        }
    }

    private void renderInstallStatus() {
        File builtApk = LocalApkProvider.getApkFile(this);
        if (builtApk.exists() && builtApk.length() > 0) {
            double mb = builtApk.length() / (1024.0 * 1024.0);
            String shaShort = readDeviceCertShaShort();
            installBuiltStatusView.setText(Strings.installBuiltReady(lang, mb, shaShort));
            installBuiltStatusView.setTextColor(COL_OK);
        } else {
            installBuiltStatusView.setText(Strings.installBuiltNone(lang));
            installBuiltStatusView.setTextColor(COL_MUTED);
        }
        installProgressBar.setProgress(lastInstallProgressPct);
        installProgressView.setText(lastInstallProgressMsg);
        updateBuildButtonsState();
    }

    private String readDeviceCertShaShort() {
        try {
            File ksDir = new File(getFilesDir(), "keystore");
            File certFile = new File(ksDir, "device_cert.der");
            if (certFile.exists()) {
                byte[] bytes = Files.readAllBytes(certFile.toPath());
                String hex = ApkSignerV2.sha256HexUpper(bytes);
                return hex.length() >= 8 ? hex.substring(0, 8) : hex;
            }
        } catch (Exception ignored) {
        }
        return "local";
    }

    private void updateBuildButtonsState() {
        boolean enabled = !isBuildingApk;
        if (patchInstalledBtn != null) {
            patchInstalledBtn.setEnabled(enabled);
            patchInstalledBtn.setAlpha(enabled ? 1f : 0.55f);
        }
        if (buildFromFileBtn != null) {
            buildFromFileBtn.setEnabled(enabled);
            buildFromFileBtn.setAlpha(enabled ? 1f : 0.55f);
        }
        if (infiniteCapsSwitch != null) {
            infiniteCapsSwitch.setEnabled(enabled);
        }
        if (unlockPremiumSwitch != null) {
            unlockPremiumSwitch.setEnabled(enabled);
        }
    }

    private boolean ensureOfflineTargetReady() {
        refreshAll();
        if (lastInspection.status == TargetAppInspector.Status.NOT_INSTALLED) {
            new AlertDialog.Builder(this)
                    .setTitle(Strings.dlgNotInstalledTitle(lang))
                    .setMessage(Strings.dlgNotInstalledMsg(lang))
                    .setPositiveButton(Strings.btnGoInstallTab(lang), (d, w) -> switchTab(Tab.INSTALL))
                    .setNegativeButton(Strings.dlgOk(lang), null)
                    .show();
            return false;
        }
        if (lastInspection.status == TargetAppInspector.Status.OFFICIAL_OR_UNKNOWN_BAN_RISK) {
            new AlertDialog.Builder(this)
                    .setTitle(Strings.dlgBanRiskTitle(lang))
                    .setMessage(Strings.dlgBanRiskMsg(lang, lastInspection.versionName))
                    .setPositiveButton(Strings.btnGoInstallTab(lang), (d, w) -> switchTab(Tab.INSTALL))
                    .setNegativeButton(Strings.dlgStaySafe(lang), null)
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
                .setTitle(Strings.banTitle(lang))
                .setMessage(Strings.dlgLaunchModsMsg(lang, activeMods))
                .setPositiveButton(Strings.dlgConfirmLaunch(lang), (d, w) ->
                        startSyncAndLaunch(ModSyncService.SAVE_MODE_NONE, null,
                                "Sync server active (" + activeMods + " mods) — launching Day R..."))
                .setNegativeButton(Strings.dlgCancel(lang), null)
                .show();
    }

    private void onExtractSaveClicked() {
        if (!ensureOfflineTargetReady()) {
            return;
        }
        new AlertDialog.Builder(this)
                .setTitle(Strings.dlgExtractTitle(lang))
                .setMessage(Strings.dlgExtractMsg(lang))
                .setPositiveButton(Strings.dlgExtractConfirm(lang), (d, w) ->
                        startSyncAndLaunch(ModSyncService.SAVE_MODE_EXTRACT, null,
                                "Extracting save on Day R startup..."))
                .setNegativeButton(Strings.dlgCancel(lang), null)
                .show();
    }

    private Map<String, ModEntry> buildInstalledModMap() {
        Map<String, ModEntry> map = new HashMap<>();
        for (ModEntry m : modStore.listMods()) {
            map.put(m.id, m);
        }
        return map;
    }

    private void onRestoreSaveClicked(SaveStore.SaveSnapshot snap) {
        if (!ensureOfflineTargetReady()) {
            return;
        }
        if (snap.hasModMeta && !snap.requiredMods.isEmpty()) {
            Map<String, ModEntry> installedById = buildInstalledModMap();
            List<SaveStore.SavedModRef> missing = new ArrayList<>();
            List<ModEntry> disabled = new ArrayList<>();
            StringBuilder details = new StringBuilder();
            for (SaveStore.SavedModRef ref : snap.requiredMods) {
                ModEntry cur = installedById.get(ref.id);
                if (cur == null) {
                    missing.add(ref);
                    details.append("• ").append(ref.name).append(" (").append(ref.id).append(") [NOT INSTALLED]\n");
                } else if (!cur.enabled) {
                    disabled.add(cur);
                    details.append("• ").append(cur.name).append(" (").append(cur.id).append(") [DISABLED]\n");
                }
            }
            if (!missing.isEmpty() || !disabled.isEmpty()) {
                AlertDialog.Builder dlg = new AlertDialog.Builder(this)
                        .setTitle(Strings.dlgMissingModsTitle(lang))
                        .setMessage(Strings.dlgMissingModsMsg(lang, snap.fileName, details.toString().trim()))
                        .setNeutralButton(Strings.dlgLoadAnywayRisk(lang), (d, w) -> showConfirmRestoreDialog(snap))
                        .setNegativeButton(Strings.dlgCancel(lang), null);
                if (missing.isEmpty()) {
                    dlg.setPositiveButton(Strings.dlgEnableModsAndLoad(lang), (d, w) -> {
                        for (ModEntry m : disabled) {
                            modStore.setEnabled(m.id, true);
                        }
                        refreshAll();
                        startSyncAndLaunch(ModSyncService.SAVE_MODE_RESTORE, snap.fileName,
                                "Enabled " + disabled.size() + " mod(s) & loading `" + snap.fileName + "`...");
                    });
                } else {
                    dlg.setPositiveButton(Strings.dlgOpenModsTab(lang), (d, w) -> switchTab(Tab.MODS));
                }
                dlg.show();
                return;
            }
        }
        showConfirmRestoreDialog(snap);
    }

    private void showConfirmRestoreDialog(SaveStore.SaveSnapshot snap) {
        new AlertDialog.Builder(this)
                .setTitle(Strings.dlgRestoreTitle(lang))
                .setMessage(Strings.dlgRestoreMsg(lang, snap.fileName, snap.fileCount))
                .setPositiveButton(Strings.dlgRestoreConfirm(lang), (d, w) ->
                        startSyncAndLaunch(ModSyncService.SAVE_MODE_RESTORE, snap.fileName,
                                "Auto-backing up & loading `" + snap.fileName + "` into Day R..."))
                .setNegativeButton(Strings.dlgCancel(lang), null)
                .show();
    }

    private void onPatchInstalledClicked() {
        if (isBuildingApk) return;
        TargetAppInspector.InspectionResult insp = TargetAppInspector.inspect(this);
        if (insp.cloneHasPairip && !insp.officialInstalled) {
            showErrorDialog(Strings.installIntroTitle(lang), Strings.installPairipBlockedError(lang));
            return;
        }
        if (insp.premiumOnlyInstalled) {
            showErrorDialog(Strings.installIntroTitle(lang), Strings.installPremiumOnlyError(lang));
            return;
        }
        if (insp.sourceDir.isEmpty() || !new File(insp.sourceDir).canRead()) {
            showErrorDialog(Strings.installIntroTitle(lang), Strings.installNeedSourceError(lang));
            return;
        }
        final boolean infiniteCaps = Strings.getInfiniteCapsOption(this);
        final boolean unlockPremium = Strings.getUnlockPremiumOption(this);
        final File baseApk = new File(insp.sourceDir);
        final List<File> splits = new ArrayList<>();
        if (insp.splitSourceDirs != null) {
            for (String p : insp.splitSourceDirs) {
                if (p != null && !p.isEmpty()) {
                    File f = new File(p);
                    if (f.isFile() && f.canRead()) {
                        splits.add(f);
                    }
                }
            }
        }
        setInstallProgress(2, Strings.installStartingInstalled(lang));
        runBuilderWorker(workDir -> {
            byte[] modBytes = readAssetBytes("modloader_bin/dayr_modloader.lu");
            byte[] mainBytes = readAssetBytes("modloader_bin/main_no_gpgs.lu");
            ApkSignerV2.SigningMaterial mat = ensureDeviceSigningMaterial();
            File outApk = LocalApkProvider.getApkFile(this);
            return OnDeviceApkBuilder.buildFromApkList(
                    baseApk, splits, modBytes, mainBytes, infiniteCaps, unlockPremium, workDir, outApk, mat, this::setInstallProgress);
        });
    }

    private void openSourceApkPicker() {
        if (isBuildingApk) return;
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        startActivityForResult(intent, REQ_PICK_SOURCE_APK);
    }

    private void handlePickSourceApkUri(Uri uri) {
        if (isBuildingApk) return;
        String rawName = resolveDisplayName(uri, "dayr_source.xapk").replaceAll("[^a-zA-Z0-9._-]", "_");
        if (!rawName.toLowerCase(Locale.US).endsWith(".xapk") && !rawName.toLowerCase(Locale.US).endsWith(".apk")) {
            rawName = rawName + ".xapk";
        }
        final String fileName = rawName;
        final boolean infiniteCaps = Strings.getInfiniteCapsOption(this);
        final boolean unlockPremium = Strings.getUnlockPremiumOption(this);
        setInstallProgress(2, Strings.installCopyingFile(lang));
        runBuilderWorker(workDir -> {
            File localCopy = new File(workDir, fileName);
            try (InputStream is = getContentResolver().openInputStream(uri);
                 FileOutputStream fos = new FileOutputStream(localCopy)) {
                if (is == null) throw new IOException("Cannot open selected .xapk / .apk");
                byte[] buf = new byte[64 * 1024];
                int n;
                while ((n = is.read(buf)) >= 0) {
                    if (n > 0) fos.write(buf, 0, n);
                }
            }
            byte[] modBytes = readAssetBytes("modloader_bin/dayr_modloader.lu");
            byte[] mainBytes = readAssetBytes("modloader_bin/main_no_gpgs.lu");
            ApkSignerV2.SigningMaterial mat = ensureDeviceSigningMaterial();
            File outApk = LocalApkProvider.getApkFile(this);
            return OnDeviceApkBuilder.buildFromXapkOrApkFile(
                    localCopy, Build.SUPPORTED_ABIS, modBytes, mainBytes, infiniteCaps, unlockPremium, workDir, outApk, mat, this::setInstallProgress);
        });
    }

    private interface BuildTask {
        OnDeviceApkBuilder.BuildReport run(File workDir) throws Exception;
    }

    private void runBuilderWorker(BuildTask task) {
        isBuildingApk = true;
        updateBuildButtonsState();
        new Thread(() -> {
            File workDir = new File(getCacheDir(), "apk_build_work");
            deleteRecursive(workDir);
            workDir.mkdirs();
            try {
                OnDeviceApkBuilder.BuildReport report = task.run(workDir);
                double mb = report.apkBytes / (1024.0 * 1024.0);
                String doneMsg = Strings.installDone(lang, report.gameVersion, report.modulesPatched, mb);
                runOnUiThread(() -> {
                    isBuildingApk = false;
                    lastInstallProgressPct = 100;
                    lastInstallProgressMsg = doneMsg;
                    refreshAll();
                    Toast.makeText(this, "Offline Day R v" + report.gameVersion + " ready", Toast.LENGTH_LONG).show();
                });
            } catch (OnDeviceApkBuilder.PairipProtectedException e) {
                final String friendly = Strings.installPairipBlockedError(lang);
                runOnUiThread(() -> {
                    isBuildingApk = false;
                    lastInstallProgressMsg = "Blocked: Google Play Pairip detected (use free Day R + Unlock Premium toggle)";
                    refreshAll();
                    showErrorDialog("Google Play Pairip Detected", friendly);
                });
            } catch (Exception e) {
                final String err = e.getMessage() != null ? e.getMessage() : e.getClass().getSimpleName();
                runOnUiThread(() -> {
                    isBuildingApk = false;
                    lastInstallProgressMsg = "Error: " + err;
                    refreshAll();
                    showErrorDialog("Offline APK Build Failed", err);
                });
            } finally {
                deleteRecursive(workDir);
            }
        }, "DayR-OnDeviceApkBuilder").start();
    }

    private void setInstallProgress(int pct, String msg) {
        lastInstallProgressPct = pct;
        lastInstallProgressMsg = msg;
        runOnUiThread(() -> {
            if (installProgressBar != null) installProgressBar.setProgress(pct);
            if (installProgressView != null) installProgressView.setText(msg);
        });
    }

    private ApkSignerV2.SigningMaterial ensureDeviceSigningMaterial() throws Exception {
        File ksDir = new File(getFilesDir(), "keystore");
        return ApkSignerV2.ensureSigningMaterial(
                new File(ksDir, "device_key.pk8"),
                new File(ksDir, "device_cert.der"),
                new File(ksDir, "device_spki.der"));
    }

    private byte[] readAssetBytes(String assetPath) throws IOException {
        try (InputStream is = getAssets().open(assetPath);
             ByteArrayOutputStream bos = new ByteArrayOutputStream()) {
            byte[] buf = new byte[16 * 1024];
            int n;
            while ((n = is.read(buf)) >= 0) {
                if (n > 0) bos.write(buf, 0, n);
            }
            return bos.toByteArray();
        }
    }

    private void onInstallOfflineClicked() {
        File outApk = LocalApkProvider.getApkFile(this);
        if (!outApk.exists() || outApk.length() == 0) {
            showErrorDialog(Strings.installIntroTitle(lang), Strings.installBuiltNone(lang));
            return;
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !getPackageManager().canRequestPackageInstalls()) {
            Toast.makeText(this, Strings.installUnknownSourcesPrompt(lang), Toast.LENGTH_LONG).show();
            Intent settings = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + getPackageName()));
            startActivity(settings);
            return;
        }
        Intent install = new Intent(Intent.ACTION_VIEW);
        install.setDataAndType(LocalApkProvider.getApkUri(this), "application/vnd.android.package-archive");
        install.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(install);
    }

    private static void deleteRecursive(File f) {
        if (f == null || !f.exists()) return;
        File[] children = f.listFiles();
        if (children != null) {
            for (File c : children) deleteRecursive(c);
        }
        //noinspection ResultOfMethodCallIgnored
        f.delete();
    }

    private void startSyncAndLaunch(String saveMode, String snapshotFile, String toastMsg) {
        Intent svc = new Intent(this, ModSyncService.class);
        svc.putExtra(ModSyncService.EXTRA_SAVE_MODE, saveMode);
        if (snapshotFile != null) {
            svc.putExtra(ModSyncService.EXTRA_SNAPSHOT_FILE, snapshotFile);
        }
        startForegroundService(svc);

        String targetPkg = (lastInspection != null && !lastInspection.targetPackage.isEmpty())
                ? lastInspection.targetPackage
                : TargetAppInspector.OFFLINE_PACKAGE;
        Intent launch = getPackageManager().getLaunchIntentForPackage(targetPkg);
        if (launch == null) {
            Toast.makeText(this, "Unable to open " + targetPkg, Toast.LENGTH_LONG).show();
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
                .setPositiveButton(Strings.dlgOk(lang), null)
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
                .setPositiveButton(Strings.dlgClose(lang), null)
                .show();
    }

    private void showModReportDialog() {
        String report = modStore.getLastModReport();
        ScrollView sv = new ScrollView(this);
        TextView tv = new TextView(this);
        tv.setText((report == null || report.isEmpty())
                ? Strings.dlgLogEmpty(lang)
                : report);
        tv.setTypeface(Typeface.MONOSPACE);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        tv.setPadding(dp(14), dp(10), dp(14), dp(10));
        sv.addView(tv);
        new AlertDialog.Builder(this)
                .setTitle(Strings.dlgLogTitle(lang))
                .setView(sv)
                .setPositiveButton(Strings.dlgClose(lang), null)
                .show();
    }

    private void confirmDeleteMod(ModEntry mod) {
        new AlertDialog.Builder(this)
                .setTitle(Strings.dlgDeleteModTitle(lang))
                .setMessage(Strings.dlgDeleteModMsg(lang, mod.name))
                .setPositiveButton(Strings.dlgDelete(lang), (d, w) -> {
                    modStore.deleteMod(mod);
                    refreshAll();
                })
                .setNegativeButton(Strings.dlgCancel(lang), null)
                .show();
    }

    private void confirmDeleteSnapshot(SaveStore.SaveSnapshot snap) {
        new AlertDialog.Builder(this)
                .setTitle(Strings.dlgDeleteSnapTitle(lang))
                .setMessage(Strings.dlgDeleteSnapMsg(lang, snap.fileName))
                .setPositiveButton(Strings.dlgDelete(lang), (d, w) -> {
                    saveStore.deleteSnapshot(snap.fileName);
                    refreshAll();
                })
                .setNegativeButton(Strings.dlgCancel(lang), null)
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

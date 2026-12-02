package com.rebase.dayrmodloader;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.database.Cursor;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.ImageView;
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
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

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

    private boolean banDrawerOpen = false;
    private final Set<String> expandedSaveFiles = new HashSet<>();

    private LinearLayout banDrawer;
    private LinearLayout targetCard;
    private ImageView targetStatusIcon;
    private TextView targetStatusView;
    private TextView targetDetailView;
    private TextView targetBadgeView;
    private Button goInstallTabBtn;

    private LinearLayout navModsItem;
    private LinearLayout navSavesItem;
    private LinearLayout navBuildItem;
    private ImageView navModsIcon;
    private ImageView navSavesIcon;
    private ImageView navBuildIcon;
    private TextView navModsLabel;
    private TextView navSavesLabel;
    private TextView navBuildLabel;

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
    private LinearLayout step3Box;
    private ImageView step3Icon;
    private TextView step3StatusView;
    private Button installOfflineBtn;

    private volatile boolean isBuildingApk = false;
    private volatile int lastInstallProgressPct = 0;
    private volatile String lastInstallProgressMsg = "";
    private volatile boolean isCheckingAppUpdate = false;
    private volatile boolean isDownloadingAppUpdate = false;
    private boolean initialUpdateCheckStarted = false;
    private boolean appUpdateDismissed = false;
    private AppUpdater.CheckResult appUpdateResult;
    private Button updatePillBtn;
    private LinearLayout appUpdateBanner;
    private TextView appUpdateBannerTitleView;
    private TextView appUpdateBannerDetailView;

    private String pendingExportSnapshot;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        lang = Strings.getLang(this);
        modStore = new ModStore(this);
        saveStore = new SaveStore(this);
        AppUpdater.cleanupStaleUpdateFiles(LocalApkProvider.getSelfUpdateApkFile(this));
        buildUi();
        refreshAll();
        if (!initialUpdateCheckStarted) {
            initialUpdateCheckStarted = true;
            startAppUpdateCheck(false);
        }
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

        // Compact Top Bar
        LinearLayout topBar = new LinearLayout(this);
        topBar.setOrientation(LinearLayout.HORIZONTAL);
        topBar.setGravity(Gravity.CENTER_VERTICAL);
        topBar.setBackgroundColor(Color.parseColor("#161511"));
        topBar.setPadding(dp(14), dp(10), dp(14), dp(10));

        LinearLayout titleCol = new LinearLayout(this);
        titleCol.setOrientation(LinearLayout.VERTICAL);
        TextView title = new TextView(this);
        title.setText("DAY R MOD LOADER");
        title.setTextColor(COL_SAND);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14.5f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setSingleLine(true);
        title.setEllipsize(TextUtils.TruncateAt.END);
        titleCol.addView(title);

        TextView subtitle = new TextView(this);
        subtitle.setText("Android  ·  v" + getAppVersionName() + "  ·  GPLv3");
        subtitle.setTextColor(COL_MUTED);
        subtitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        subtitle.setSingleLine(true);
        subtitle.setEllipsize(TextUtils.TruncateAt.END);
        titleCol.addView(subtitle);
        topBar.addView(titleCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        updatePillBtn = makePillButton(Strings.updatePillIdle(lang), Color.parseColor("#24211A"), COL_BORDER, COL_SAND);
        setButtonIcon(updatePillBtn, R.drawable.ic_download, 13, COL_SAND);
        updatePillBtn.setOnClickListener(v -> onCheckAppUpdateClicked());
        LinearLayout.LayoutParams upLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        upLp.rightMargin = dp(6);
        topBar.addView(updatePillBtn, upLp);

        Button banPillBtn = makePillButton(Strings.banPill(lang), Color.parseColor("#251C19"), Color.parseColor("#6E352C"), COL_WARN_TEXT);
        setButtonIcon(banPillBtn, R.drawable.ic_shield_alert, 13, COL_WARN_TEXT);
        banPillBtn.setOnClickListener(v -> {
            banDrawerOpen = !banDrawerOpen;
            if (banDrawer != null) {
                banDrawer.setVisibility(banDrawerOpen ? View.VISIBLE : View.GONE);
            }
        });
        LinearLayout.LayoutParams bpLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        bpLp.rightMargin = dp(6);
        topBar.addView(banPillBtn, bpLp);

        Button langBtn = makePillButton(Strings.isVi(lang) ? "VI" : "EN", Color.parseColor("#24211A"), COL_BORDER, COL_SAND);
        setButtonIcon(langBtn, R.drawable.ic_globe, 13, COL_SAND);
        langBtn.setOnClickListener(v -> {
            String next = Strings.isVi(lang) ? Strings.LANG_EN : Strings.LANG_VI;
            Strings.setLang(this, next);
            lang = next;
            buildUi();
            refreshAll();
        });
        topBar.addView(langBtn);
        root.addView(topBar);

        View topDivider = new View(this);
        topDivider.setBackgroundColor(Color.parseColor("#2B2820"));
        root.addView(topDivider, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)));

        // Collapsible Ban Drawer (hidden when Offline Ready unless user opens it)
        banDrawer = new LinearLayout(this);
        banDrawer.setOrientation(LinearLayout.VERTICAL);
        banDrawer.setBackgroundColor(Color.parseColor("#2B1411"));
        banDrawer.setPadding(dp(14), dp(8), dp(14), dp(8));
        TextView banBody = new TextView(this);
        banBody.setText(Strings.banShortBody(lang));
        banBody.setTextColor(COL_WARN_TEXT);
        banBody.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        banDrawer.addView(banBody);
        banDrawer.setVisibility(banDrawerOpen ? View.VISIBLE : View.GONE);
        root.addView(banDrawer);

        // Padded Content Area
        LinearLayout contentWrap = new LinearLayout(this);
        contentWrap.setOrientation(LinearLayout.VERTICAL);
        contentWrap.setPadding(dp(12), dp(10), dp(12), dp(6));

        // Collapsible In-App Update Banner (GitHub Releases)
        appUpdateBanner = makeBox(Color.parseColor("#282114"), COL_SAND);
        LinearLayout updBannerRow = new LinearLayout(this);
        updBannerRow.setOrientation(LinearLayout.HORIZONTAL);
        updBannerRow.setGravity(Gravity.CENTER_VERTICAL);

        ImageView updBannerIcon = new ImageView(this);
        updBannerIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_download, 16, COL_SAND));
        LinearLayout.LayoutParams uiLp = new LinearLayout.LayoutParams(dp(16), dp(16));
        uiLp.rightMargin = dp(8);
        updBannerRow.addView(updBannerIcon, uiLp);

        LinearLayout updTextCol = new LinearLayout(this);
        updTextCol.setOrientation(LinearLayout.VERTICAL);
        appUpdateBannerTitleView = new TextView(this);
        appUpdateBannerTitleView.setTextColor(COL_SAND);
        appUpdateBannerTitleView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        appUpdateBannerTitleView.setTypeface(Typeface.DEFAULT_BOLD);
        updTextCol.addView(appUpdateBannerTitleView);

        appUpdateBannerDetailView = new TextView(this);
        appUpdateBannerDetailView.setTextColor(COL_BONE);
        appUpdateBannerDetailView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        appUpdateBannerDetailView.setMaxLines(2);
        appUpdateBannerDetailView.setEllipsize(TextUtils.TruncateAt.END);
        updTextCol.addView(appUpdateBannerDetailView);
        updBannerRow.addView(updTextCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button updActionBtn = makeSmallButton(Strings.btnUpdateNow(lang), Color.parseColor("#14130F"));
        GradientDrawable updBtnBg = new GradientDrawable();
        updBtnBg.setColor(COL_SAND);
        updBtnBg.setCornerRadius(dp(4));
        updActionBtn.setBackground(updBtnBg);
        updActionBtn.setOnClickListener(v -> {
            if (appUpdateResult != null && appUpdateResult.release != null) {
                showAppUpdateDialog(appUpdateResult.release);
            }
        });
        LinearLayout.LayoutParams uaLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        uaLp.leftMargin = dp(6);
        updBannerRow.addView(updActionBtn, uaLp);

        Button updCloseBtn = makeSmallButton("✕", COL_MUTED);
        updCloseBtn.setOnClickListener(v -> {
            appUpdateDismissed = true;
            updateAppUpdateUi();
        });
        LinearLayout.LayoutParams ucLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        ucLp.leftMargin = dp(4);
        updBannerRow.addView(updCloseBtn, ucLp);

        appUpdateBanner.addView(updBannerRow);
        appUpdateBanner.setVisibility(View.GONE);
        contentWrap.addView(appUpdateBanner, lpWithBottomMargin(8));

        // Compact Target Status Strip
        targetCard = makeBox(COL_PANEL, COL_BORDER);
        LinearLayout targetRow = new LinearLayout(this);
        targetRow.setOrientation(LinearLayout.HORIZONTAL);
        targetRow.setGravity(Gravity.CENTER_VERTICAL);

        targetStatusIcon = new ImageView(this);
        LinearLayout.LayoutParams tiLp = new LinearLayout.LayoutParams(dp(18), dp(18));
        tiLp.rightMargin = dp(10);
        targetRow.addView(targetStatusIcon, tiLp);

        LinearLayout targetTextCol = new LinearLayout(this);
        targetTextCol.setOrientation(LinearLayout.VERTICAL);
        targetStatusView = new TextView(this);
        targetStatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        targetStatusView.setTypeface(Typeface.DEFAULT_BOLD);
        targetStatusView.setSingleLine(true);
        targetStatusView.setEllipsize(TextUtils.TruncateAt.END);
        targetTextCol.addView(targetStatusView);

        targetDetailView = new TextView(this);
        targetDetailView.setTextColor(COL_MUTED);
        targetDetailView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        targetDetailView.setMaxLines(2);
        targetDetailView.setEllipsize(TextUtils.TruncateAt.END);
        targetDetailView.setPadding(0, dp(2), 0, 0);
        targetTextCol.addView(targetDetailView);
        targetRow.addView(targetTextCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        targetBadgeView = new TextView(this);
        targetBadgeView.setText("OK");
        targetBadgeView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        targetBadgeView.setTypeface(Typeface.DEFAULT_BOLD);
        targetBadgeView.setTextColor(Color.parseColor("#8EC26F"));
        targetBadgeView.setPadding(dp(8), dp(3), dp(8), dp(3));
        GradientDrawable okBg = new GradientDrawable();
        okBg.setColor(Color.parseColor("#26361F"));
        okBg.setCornerRadius(dp(4));
        targetBadgeView.setBackground(okBg);
        LinearLayout.LayoutParams tbLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        tbLp.leftMargin = dp(8);
        targetRow.addView(targetBadgeView, tbLp);

        goInstallTabBtn = makeSmallButton(Strings.isVi(lang) ? "Tạo" : "Build", Color.parseColor("#14130F"));
        GradientDrawable goBg = new GradientDrawable();
        goBg.setColor(COL_SAND);
        goBg.setCornerRadius(dp(4));
        goInstallTabBtn.setBackground(goBg);
        goInstallTabBtn.setOnClickListener(v -> switchTab(Tab.INSTALL));
        goInstallTabBtn.setVisibility(View.GONE);
        LinearLayout.LayoutParams goLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        goLp.leftMargin = dp(8);
        targetRow.addView(goInstallTabBtn, goLp);

        ImageView refreshIconBtn = new ImageView(this);
        refreshIconBtn.setImageDrawable(makeTintedIcon(R.drawable.ic_refresh, 16, COL_MUTED));
        refreshIconBtn.setPadding(dp(8), dp(6), dp(2), dp(6));
        refreshIconBtn.setOnClickListener(v -> refreshAll());
        targetRow.addView(refreshIconBtn);

        targetCard.addView(targetRow);
        contentWrap.addView(targetCard, lpWithBottomMargin(8));

        // --- MODS TAB ---
        modsTabContainer = new LinearLayout(this);
        modsTabContainer.setOrientation(LinearLayout.VERTICAL);

        LinearLayout modsHeaderRow = new LinearLayout(this);
        modsHeaderRow.setOrientation(LinearLayout.HORIZONTAL);
        modsHeaderRow.setGravity(Gravity.CENTER_VERTICAL);
        modsHeaderRow.setPadding(0, 0, 0, dp(6));

        ImageView modsHdrIcon = new ImageView(this);
        modsHdrIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_nav_mods, 14, COL_SAND));
        LinearLayout.LayoutParams mhLp = new LinearLayout.LayoutParams(dp(14), dp(14));
        mhLp.rightMargin = dp(6);
        modsHeaderRow.addView(modsHdrIcon, mhLp);

        modCountView = new TextView(this);
        modCountView.setTextColor(COL_SAND);
        modCountView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        modCountView.setTypeface(Typeface.DEFAULT_BOLD);
        modsHeaderRow.addView(modCountView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        Button logBtn = makeSmallButton(Strings.btnViewLog(lang), COL_SAND);
        setButtonIcon(logBtn, R.drawable.ic_terminal, 12, COL_SAND);
        logBtn.setOnClickListener(v -> showModReportDialog());
        modsHeaderRow.addView(logBtn);
        modsTabContainer.addView(modsHeaderRow);

        diagSummaryView = new TextView(this);
        diagSummaryView.setTextColor(COL_MUTED);
        diagSummaryView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        diagSummaryView.setSingleLine(true);
        diagSummaryView.setEllipsize(TextUtils.TruncateAt.END);
        diagSummaryView.setPadding(0, 0, 0, dp(6));
        modsTabContainer.addView(diagSummaryView);

        ScrollView modsScroll = new ScrollView(this);
        modsListContainer = new LinearLayout(this);
        modsListContainer.setOrientation(LinearLayout.VERTICAL);
        modsScroll.addView(modsListContainer);
        modsTabContainer.addView(modsScroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout modsBottom = new LinearLayout(this);
        modsBottom.setOrientation(LinearLayout.HORIZONTAL);
        modsBottom.setPadding(0, dp(8), 0, 0);
        Button importModBtn = makeActionButton(Strings.isVi(lang) ? "Nhập Mod" : "Import Mod", Color.parseColor("#2A2822"), COL_BONE);
        setButtonIcon(importModBtn, R.drawable.ic_upload, 14, COL_BONE);
        importModBtn.setOnClickListener(v -> openFilePicker(REQ_IMPORT_MOD));
        LinearLayout.LayoutParams ml = new LinearLayout.LayoutParams(0, dp(46), 1f);
        ml.rightMargin = dp(8);
        modsBottom.addView(importModBtn, ml);

        Button launchBtn = makeActionButton(Strings.btnSyncLaunch(lang), COL_SAND, Color.parseColor("#14130F"));
        setButtonIcon(launchBtn, R.drawable.ic_play, 14, Color.parseColor("#14130F"));
        launchBtn.setOnClickListener(v -> onLaunchModsClicked());
        modsBottom.addView(launchBtn, new LinearLayout.LayoutParams(0, dp(46), 1.25f));
        modsTabContainer.addView(modsBottom);
        contentWrap.addView(modsTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- OFFLINE SAVES TAB ---
        savesTabContainer = new LinearLayout(this);
        savesTabContainer.setOrientation(LinearLayout.VERTICAL);

        LinearLayout savesHdrRow = new LinearLayout(this);
        savesHdrRow.setOrientation(LinearLayout.HORIZONTAL);
        savesHdrRow.setGravity(Gravity.CENTER_VERTICAL);
        savesHdrRow.setPadding(0, 0, 0, dp(4));

        ImageView savesHdrIcon = new ImageView(this);
        savesHdrIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_nav_saves, 14, COL_SAND));
        LinearLayout.LayoutParams shLp = new LinearLayout.LayoutParams(dp(14), dp(14));
        shLp.rightMargin = dp(6);
        savesHdrRow.addView(savesHdrIcon, shLp);

        TextView savesHdrTitle = new TextView(this);
        savesHdrTitle.setText(Strings.tabSaves(lang));
        savesHdrTitle.setTextColor(COL_SAND);
        savesHdrTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        savesHdrTitle.setTypeface(Typeface.DEFAULT_BOLD);
        savesHdrRow.addView(savesHdrTitle);
        savesTabContainer.addView(savesHdrRow);

        saveStatusView = new TextView(this);
        saveStatusView.setTextColor(COL_SAND);
        saveStatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        saveStatusView.setPadding(0, 0, 0, dp(6));
        savesTabContainer.addView(saveStatusView);

        ScrollView savesScroll = new ScrollView(this);
        savesListContainer = new LinearLayout(this);
        savesListContainer.setOrientation(LinearLayout.VERTICAL);
        savesScroll.addView(savesListContainer);
        savesTabContainer.addView(savesScroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout savesBottom = new LinearLayout(this);
        savesBottom.setOrientation(LinearLayout.HORIZONTAL);
        savesBottom.setPadding(0, dp(8), 0, 0);

        Button importSaveBtn = makeActionButton(Strings.isVi(lang) ? "Nhập .zip" : "Import .zip", Color.parseColor("#2A2822"), COL_BONE);
        setButtonIcon(importSaveBtn, R.drawable.ic_upload, 14, COL_BONE);
        importSaveBtn.setOnClickListener(v -> openFilePicker(REQ_IMPORT_SAVE));
        LinearLayout.LayoutParams sl = new LinearLayout.LayoutParams(0, dp(46), 1f);
        sl.rightMargin = dp(8);
        savesBottom.addView(importSaveBtn, sl);

        Button extractBtn = makeActionButton(Strings.btnExtractSave(lang), COL_SAND, Color.parseColor("#14130F"));
        setButtonIcon(extractBtn, R.drawable.ic_download, 14, Color.parseColor("#14130F"));
        extractBtn.setOnClickListener(v -> onExtractSaveClicked());
        savesBottom.addView(extractBtn, new LinearLayout.LayoutParams(0, dp(46), 1.25f));
        savesTabContainer.addView(savesBottom);
        contentWrap.addView(savesTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- INSTALL BASE TAB (3-STEP FLOW) ---
        installTabContainer = new LinearLayout(this);
        installTabContainer.setOrientation(LinearLayout.VERTICAL);

        ScrollView installScroll = new ScrollView(this);
        LinearLayout installInner = new LinearLayout(this);
        installInner.setOrientation(LinearLayout.VERTICAL);

        // Step 1: Patch Options
        LinearLayout optsBox = makeBox(COL_PANEL, COL_BORDER);
        LinearLayout step1Hdr = new LinearLayout(this);
        step1Hdr.setOrientation(LinearLayout.HORIZONTAL);
        step1Hdr.setGravity(Gravity.CENTER_VERTICAL);
        ImageView step1Icon = new ImageView(this);
        step1Icon.setImageDrawable(makeTintedIcon(R.drawable.ic_nav_build, 14, COL_SAND));
        LinearLayout.LayoutParams s1Lp = new LinearLayout.LayoutParams(dp(14), dp(14));
        s1Lp.rightMargin = dp(6);
        step1Hdr.addView(step1Icon, s1Lp);

        TextView optsHeader = new TextView(this);
        optsHeader.setText(Strings.step1Title(lang));
        optsHeader.setTextColor(COL_SAND);
        optsHeader.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        optsHeader.setTypeface(Typeface.DEFAULT_BOLD);
        step1Hdr.addView(optsHeader);
        optsBox.addView(step1Hdr);

        LinearLayout capsRow = new LinearLayout(this);
        capsRow.setOrientation(LinearLayout.HORIZONTAL);
        capsRow.setGravity(Gravity.CENTER_VERTICAL);
        capsRow.setPadding(0, dp(8), 0, 0);

        capsRow.addView(makeIconChip(R.drawable.ic_coins, COL_SAND));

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
        capsDesc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        capsTextCol.addView(capsDesc);
        capsRow.addView(capsTextCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        infiniteCapsSwitch = new Switch(this);
        infiniteCapsSwitch.setChecked(Strings.getInfiniteCapsOption(this));
        infiniteCapsSwitch.setOnCheckedChangeListener((btn, checked) -> {
            Strings.setInfiniteCapsOption(this, checked);
            renderInstallStatus();
        });
        capsRow.addView(infiniteCapsSwitch);
        optsBox.addView(capsRow);

        View optsDivider = new View(this);
        optsDivider.setBackgroundColor(COL_BORDER);
        LinearLayout.LayoutParams divLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(1));
        divLp.topMargin = dp(8);
        divLp.bottomMargin = dp(8);
        optsBox.addView(optsDivider, divLp);

        LinearLayout premiumRow = new LinearLayout(this);
        premiumRow.setOrientation(LinearLayout.HORIZONTAL);
        premiumRow.setGravity(Gravity.CENTER_VERTICAL);

        premiumRow.addView(makeIconChip(R.drawable.ic_crown, COL_SAND));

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
        premDesc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        premTextCol.addView(premDesc);
        premiumRow.addView(premTextCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        unlockPremiumSwitch = new Switch(this);
        unlockPremiumSwitch.setChecked(Strings.getUnlockPremiumOption(this));
        unlockPremiumSwitch.setOnCheckedChangeListener((btn, checked) -> {
            Strings.setUnlockPremiumOption(this, checked);
            renderInstallStatus();
        });
        premiumRow.addView(unlockPremiumSwitch);
        optsBox.addView(premiumRow);
        installInner.addView(optsBox, lpWithBottomMargin(8));

        // Step 2: Build Offline APK
        LinearLayout step2Box = makeBox(COL_PANEL, COL_BORDER);
        LinearLayout step2Hdr = new LinearLayout(this);
        step2Hdr.setOrientation(LinearLayout.HORIZONTAL);
        step2Hdr.setGravity(Gravity.CENTER_VERTICAL);
        ImageView step2Icon = new ImageView(this);
        step2Icon.setImageDrawable(makeTintedIcon(R.drawable.ic_pkg, 14, COL_SAND));
        LinearLayout.LayoutParams s2Lp = new LinearLayout.LayoutParams(dp(14), dp(14));
        s2Lp.rightMargin = dp(6);
        step2Hdr.addView(step2Icon, s2Lp);

        TextView step2Title = new TextView(this);
        step2Title.setText(Strings.step2Title(lang));
        step2Title.setTextColor(COL_SAND);
        step2Title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        step2Title.setTypeface(Typeface.DEFAULT_BOLD);
        step2Hdr.addView(step2Title);
        step2Box.addView(step2Hdr);

        installBuiltStatusView = new TextView(this);
        installBuiltStatusView.setTextColor(COL_OK);
        installBuiltStatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        installBuiltStatusView.setPadding(0, dp(4), 0, 0);
        step2Box.addView(installBuiltStatusView);

        installProgressBar = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        installProgressBar.setMax(100);
        installProgressBar.setProgress(lastInstallProgressPct);
        LinearLayout.LayoutParams pbLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        pbLp.topMargin = dp(6);
        pbLp.bottomMargin = dp(4);
        step2Box.addView(installProgressBar, pbLp);

        installProgressView = new TextView(this);
        installProgressView.setTextColor(COL_MUTED);
        installProgressView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        installProgressView.setText(lastInstallProgressMsg);
        installProgressView.setPadding(0, 0, 0, dp(8));
        step2Box.addView(installProgressView);

        patchInstalledBtn = makeActionButton(Strings.btnPatchInstalled(lang), COL_SAND, Color.parseColor("#14130F"));
        setButtonIcon(patchInstalledBtn, R.drawable.ic_nav_build, 14, Color.parseColor("#14130F"));
        patchInstalledBtn.setOnClickListener(v -> onPatchInstalledClicked());
        step2Box.addView(patchInstalledBtn, makeButtonLp(46, 8));

        buildFromFileBtn = makeActionButton(Strings.btnBuildFromFile(lang), Color.parseColor("#2A2822"), COL_BONE);
        setButtonIcon(buildFromFileBtn, R.drawable.ic_folder, 14, COL_BONE);
        buildFromFileBtn.setOnClickListener(v -> openSourceApkPicker());
        step2Box.addView(buildFromFileBtn, makeButtonLp(44, 0));
        installInner.addView(step2Box, lpWithBottomMargin(8));

        // Step 3: Install Status Card
        step3Box = makeBox(COL_PANEL, COL_OK);
        LinearLayout step3Hdr = new LinearLayout(this);
        step3Hdr.setOrientation(LinearLayout.HORIZONTAL);
        step3Hdr.setGravity(Gravity.CENTER_VERTICAL);
        step3Icon = new ImageView(this);
        LinearLayout.LayoutParams s3Lp = new LinearLayout.LayoutParams(dp(14), dp(14));
        s3Lp.rightMargin = dp(6);
        step3Hdr.addView(step3Icon, s3Lp);

        TextView step3Title = new TextView(this);
        step3Title.setText(Strings.step3Title(lang));
        step3Title.setTextColor(COL_SAND);
        step3Title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        step3Title.setTypeface(Typeface.DEFAULT_BOLD);
        step3Hdr.addView(step3Title);
        step3Box.addView(step3Hdr);

        step3StatusView = new TextView(this);
        step3StatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        step3StatusView.setPadding(0, dp(4), 0, 0);
        step3Box.addView(step3StatusView);
        installInner.addView(step3Box, lpWithBottomMargin(6));

        installScroll.addView(installInner);
        installTabContainer.addView(installScroll, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout installBottom = new LinearLayout(this);
        installBottom.setOrientation(LinearLayout.HORIZONTAL);
        installBottom.setPadding(0, dp(8), 0, 0);
        installOfflineBtn = makeActionButton(Strings.btnInstallOffline(lang), COL_OK, Color.parseColor("#10140D"));
        installOfflineBtn.setOnClickListener(v -> onInstallOfflineClicked());
        installBottom.addView(installOfflineBtn, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(46)));
        installTabContainer.addView(installBottom);

        contentWrap.addView(installTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        root.addView(contentWrap, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // Bottom Navigation Bar
        View navTopDiv = new View(this);
        navTopDiv.setBackgroundColor(Color.parseColor("#2B2820"));
        root.addView(navTopDiv, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)));

        LinearLayout bottomNav = new LinearLayout(this);
        bottomNav.setOrientation(LinearLayout.HORIZONTAL);
        bottomNav.setBackgroundColor(Color.parseColor("#0F0E0C"));

        navModsIcon = new ImageView(this);
        navModsLabel = new TextView(this);
        navModsItem = makeBottomNavItem(R.drawable.ic_nav_mods, Strings.tabMods(lang), navModsIcon, navModsLabel, () -> switchTab(Tab.MODS));
        bottomNav.addView(navModsItem, new LinearLayout.LayoutParams(0, dp(56), 1f));

        navSavesIcon = new ImageView(this);
        navSavesLabel = new TextView(this);
        navSavesItem = makeBottomNavItem(R.drawable.ic_nav_saves, Strings.tabSaves(lang), navSavesIcon, navSavesLabel, () -> switchTab(Tab.SAVES));
        bottomNav.addView(navSavesItem, new LinearLayout.LayoutParams(0, dp(56), 1f));

        navBuildIcon = new ImageView(this);
        navBuildLabel = new TextView(this);
        navBuildItem = makeBottomNavItem(R.drawable.ic_nav_build, Strings.tabInstall(lang), navBuildIcon, navBuildLabel, () -> switchTab(Tab.INSTALL));
        bottomNav.addView(navBuildItem, new LinearLayout.LayoutParams(0, dp(56), 1f));

        root.addView(bottomNav);

        setContentView(root);
        applyActiveTabVisibility();
        updateBuildButtonsState();
        updateAppUpdateUi();
    }

    private LinearLayout makeBottomNavItem(int iconRes, String label, ImageView iconOut, TextView labelOut, Runnable onClick) {
        LinearLayout item = new LinearLayout(this);
        item.setOrientation(LinearLayout.VERTICAL);
        item.setGravity(Gravity.CENTER);
        item.setPadding(dp(4), dp(6), dp(4), dp(6));

        iconOut.setImageDrawable(makeTintedIcon(iconRes, 18, COL_MUTED));
        LinearLayout.LayoutParams iLp = new LinearLayout.LayoutParams(dp(18), dp(18));
        iLp.bottomMargin = dp(3);
        item.addView(iconOut, iLp);

        labelOut.setText(label);
        labelOut.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        labelOut.setTypeface(Typeface.DEFAULT_BOLD);
        labelOut.setSingleLine(true);
        item.addView(labelOut);

        item.setOnClickListener(v -> onClick.run());
        return item;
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
        styleBottomNavItem(navModsItem, navModsIcon, navModsLabel, R.drawable.ic_nav_mods, activeTab == Tab.MODS);
        styleBottomNavItem(navSavesItem, navSavesIcon, navSavesLabel, R.drawable.ic_nav_saves, activeTab == Tab.SAVES);
        styleBottomNavItem(navBuildItem, navBuildIcon, navBuildLabel, R.drawable.ic_nav_build, activeTab == Tab.INSTALL);
    }

    private void styleBottomNavItem(LinearLayout item, ImageView icon, TextView label, int iconRes, boolean selected) {
        int col = selected ? COL_SAND : COL_MUTED;
        item.setBackgroundColor(selected ? Color.parseColor("#1A1814") : Color.TRANSPARENT);
        icon.setImageDrawable(makeTintedIcon(iconRes, 18, col));
        label.setTextColor(col);
    }

    private void refreshAll() {
        lastInspection = TargetAppInspector.inspect(this);
        switch (lastInspection.status) {
            case OFFLINE_BASE_OK:
                styleBox(targetCard, Color.parseColor("#182016"), Color.parseColor("#4E6B3D"));
                targetStatusIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_check, 18, Color.parseColor("#8EC26F")));
                targetStatusView.setText(Strings.targetOfflineReady(lang, lastInspection.versionName));
                targetStatusView.setTextColor(Color.parseColor("#8EC26F"));
                targetDetailView.setText(Strings.targetOfflineDetail(lang));
                targetBadgeView.setVisibility(View.VISIBLE);
                goInstallTabBtn.setVisibility(View.GONE);
                break;
            case OFFICIAL_OR_UNKNOWN_BAN_RISK:
                styleBox(targetCard, Color.parseColor("#2A2016"), COL_SAND);
                targetStatusIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_alert, 18, COL_SAND));
                targetStatusView.setText(Strings.targetOfficialRisk(lang, lastInspection.versionName));
                targetStatusView.setTextColor(COL_SAND);
                targetDetailView.setText(Strings.targetOfficialDetail(lang, lastInspection.versionName));
                targetBadgeView.setVisibility(View.GONE);
                goInstallTabBtn.setVisibility(View.VISIBLE);
                break;
            case NOT_INSTALLED:
            default:
                targetBadgeView.setVisibility(View.GONE);
                if (lastInspection.cloneHasPairip) {
                    styleBox(targetCard, COL_WARN_BG, COL_WARN_BORDER);
                    targetStatusIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_alert, 18, COL_WARN_TEXT));
                    targetStatusView.setText(Strings.targetClonePairipTitle(lang));
                    targetStatusView.setTextColor(COL_WARN_TEXT);
                    targetDetailView.setText(Strings.targetClonePairipDetail(lang));
                } else if (lastInspection.premiumOnlyInstalled) {
                    styleBox(targetCard, Color.parseColor("#2A2016"), COL_SAND);
                    targetStatusIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_alert, 18, COL_SAND));
                    targetStatusView.setText(Strings.targetPremiumOnlyTitle(lang, lastInspection.officialVersionName));
                    targetStatusView.setTextColor(COL_SAND);
                    targetDetailView.setText(Strings.targetPremiumOnlyDetail(lang));
                } else {
                    styleBox(targetCard, COL_PANEL, COL_BORDER);
                    targetStatusIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_nav_build, 18, COL_SAND));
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

            top.addView(makeIconChip(R.drawable.ic_pkg, mod.enabled ? COL_SAND : COL_MUTED));

            LinearLayout titleCol = new LinearLayout(this);
            titleCol.setOrientation(LinearLayout.VERTICAL);

            TextView nameTv = new TextView(this);
            nameTv.setText(mod.name);
            nameTv.setTextColor(COL_BONE);
            nameTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
            nameTv.setTypeface(Typeface.DEFAULT_BOLD);
            nameTv.setSingleLine(true);
            nameTv.setEllipsize(TextUtils.TruncateAt.END);
            titleCol.addView(nameTv);

            TextView metaTv = new TextView(this);
            metaTv.setText((mod.kind == ModEntry.Kind.FOLDER_LUA ? "[LUA]" : "[JSON]") + "  ·  v" + mod.version);
            metaTv.setTextColor(mod.kind == ModEntry.Kind.FOLDER_LUA ? COL_SAND : COL_OK);
            metaTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            titleCol.addView(metaTv);

            top.addView(titleCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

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
                descTv.setMaxLines(2);
                descTv.setEllipsize(TextUtils.TruncateAt.END);
                descTv.setPadding(0, dp(6), 0, dp(8));
                card.addView(descTv);
            } else {
                View spacer = new View(this);
                card.addView(spacer, new LinearLayout.LayoutParams(1, dp(6)));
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

        SimpleDateFormat sdf = new SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US);
        Map<String, ModEntry> installedById = buildInstalledModMap();
        for (SaveStore.SaveSnapshot snap : snaps) {
            List<String> okNames = new ArrayList<>();
            List<String> badNames = new ArrayList<>();
            if (snap.hasModMeta && !snap.requiredMods.isEmpty()) {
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
            }
            LinearLayout card = makeBox(COL_PANEL, !badNames.isEmpty() ? COL_WARN_BORDER : COL_BORDER);
            TextView nameTv = new TextView(this);
            nameTv.setText(snap.fileName);
            nameTv.setTextColor(COL_BONE);
            nameTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
            nameTv.setTypeface(Typeface.DEFAULT_BOLD);
            nameTv.setSingleLine(true);
            nameTv.setEllipsize(TextUtils.TruncateAt.END);
            card.addView(nameTv);

            String meta = sdf.format(new Date(snap.lastModifiedMs))
                    + "  ·  "
                    + String.format(Locale.US, "%.1f KB", snap.totalBytes / 1024.0);
            TextView metaTv = new TextView(this);
            metaTv.setText(meta);
            metaTv.setTextColor(COL_MUTED);
            metaTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            metaTv.setPadding(0, dp(2), 0, dp(6));
            card.addView(metaTv);

            LinearLayout modPill = new LinearLayout(this);
            modPill.setOrientation(LinearLayout.HORIZONTAL);
            modPill.setGravity(Gravity.CENTER_VERTICAL);
            modPill.setPadding(dp(8), dp(5), dp(8), dp(5));
            GradientDrawable pillBg = new GradientDrawable();
            pillBg.setCornerRadius(dp(4));

            ImageView modPillIcon = new ImageView(this);
            LinearLayout.LayoutParams mpLp = new LinearLayout.LayoutParams(dp(13), dp(13));
            mpLp.rightMargin = dp(6);
            modPill.addView(modPillIcon, mpLp);

            TextView modsTv = new TextView(this);
            modsTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            if (!snap.hasModMeta) {
                pillBg.setColor(Color.parseColor("#24221C"));
                modPillIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_alert, 13, COL_MUTED));
                modsTv.setText(Strings.saveModsUnknown(lang));
                modsTv.setTextColor(COL_MUTED);
            } else if (snap.requiredMods.isEmpty()) {
                pillBg.setColor(Color.parseColor("#1B2418"));
                modPillIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_check, 13, Color.parseColor("#8EC26F")));
                modsTv.setText(Strings.saveModsVanilla(lang));
                modsTv.setTextColor(Color.parseColor("#8EC26F"));
            } else if (!badNames.isEmpty()) {
                pillBg.setColor(COL_WARN_BG);
                modPillIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_alert, 13, COL_WARN_TEXT));
                modsTv.setText(Strings.saveModsMissingBadge(lang, String.join(", ", badNames)));
                modsTv.setTextColor(COL_WARN_TEXT);
            } else {
                pillBg.setColor(Color.parseColor("#1B2418"));
                modPillIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_check, 13, Color.parseColor("#8EC26F")));
                modsTv.setText(Strings.saveModsOk(lang, String.join(", ", okNames)));
                modsTv.setTextColor(Color.parseColor("#8EC26F"));
            }
            modPill.setBackground(pillBg);
            modPill.addView(modsTv, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
            card.addView(modPill, lpWithBottomMargin(8));

            LinearLayout actions = new LinearLayout(this);
            actions.setOrientation(LinearLayout.HORIZONTAL);

            Button loadBtn = makeSmallButton(Strings.isVi(lang) ? "Nạp" : "Load", Color.parseColor("#10140D"));
            GradientDrawable loadBg = new GradientDrawable();
            loadBg.setColor(COL_OK);
            loadBg.setCornerRadius(dp(4));
            loadBtn.setBackground(loadBg);
            setButtonIcon(loadBtn, R.drawable.ic_download, 12, Color.parseColor("#10140D"));
            loadBtn.setOnClickListener(v -> onRestoreSaveClicked(snap));
            actions.addView(loadBtn);

            Button exportBtn = makeSmallButton(Strings.btnExportSave(lang), COL_SAND);
            LinearLayout.LayoutParams exLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            exLp.leftMargin = dp(6);
            exportBtn.setOnClickListener(v -> startExportSnapshot(snap));
            actions.addView(exportBtn, exLp);

            final boolean filesOpen = expandedSaveFiles.contains(snap.fileName);
            Button filesBtn = makeSmallButton(
                    filesOpen ? Strings.btnHideFiles(lang) : Strings.btnShowFiles(lang, snap.fileCount),
                    COL_MUTED);
            setButtonIcon(filesBtn, R.drawable.ic_folder, 12, COL_MUTED);
            LinearLayout.LayoutParams flLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            flLp.leftMargin = dp(6);
            filesBtn.setOnClickListener(v -> {
                if (expandedSaveFiles.contains(snap.fileName)) {
                    expandedSaveFiles.remove(snap.fileName);
                } else {
                    expandedSaveFiles.add(snap.fileName);
                }
                renderSavesList();
            });
            actions.addView(filesBtn, flLp);

            Button delBtn = makeSmallButton(Strings.btnDelete(lang), COL_WARN_BORDER);
            LinearLayout.LayoutParams delLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            delLp.leftMargin = dp(6);
            delBtn.setOnClickListener(v -> confirmDeleteSnapshot(snap));
            actions.addView(delBtn, delLp);

            card.addView(actions);

            if (filesOpen) {
                TextView filesTv = new TextView(this);
                filesTv.setText(String.join(", ", snap.fileNames));
                filesTv.setTextColor(COL_MUTED);
                filesTv.setTypeface(Typeface.MONOSPACE);
                filesTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
                filesTv.setPadding(0, dp(6), 0, 0);
                card.addView(filesTv);
            }

            savesListContainer.addView(card, lpWithBottomMargin(8));
        }
    }

    private void renderInstallStatus() {
        File builtApk = LocalApkProvider.getApkFile(this);
        boolean apkExists = builtApk.exists() && builtApk.length() > 0;
        if (apkExists) {
            double mb = builtApk.length() / (1024.0 * 1024.0);
            String shaShort = readDeviceCertShaShort();
            installBuiltStatusView.setText(Strings.installBuiltReady(lang, mb, shaShort));
            installBuiltStatusView.setTextColor(Color.parseColor("#8EC26F"));
        } else {
            installBuiltStatusView.setText(Strings.installBuiltNone(lang));
            installBuiltStatusView.setTextColor(COL_MUTED);
        }
        installProgressBar.setProgress(lastInstallProgressPct);
        installProgressView.setText(lastInstallProgressMsg);

        boolean needsRebuild = Strings.needsRebuildForOptions(this, apkExists);
        if (step3Box != null && step3StatusView != null && step3Icon != null) {
            if (!apkExists) {
                styleBox(step3Box, COL_PANEL, COL_BORDER);
                step3Icon.setImageDrawable(makeTintedIcon(R.drawable.ic_download, 14, COL_MUTED));
                step3StatusView.setText(Strings.installBuiltNone(lang));
                step3StatusView.setTextColor(COL_MUTED);
            } else if (needsRebuild) {
                styleBox(step3Box, Color.parseColor("#2A2016"), COL_SAND);
                step3Icon.setImageDrawable(makeTintedIcon(R.drawable.ic_refresh, 14, COL_SAND));
                step3StatusView.setText(Strings.rebuildRequiredNote(lang));
                step3StatusView.setTextColor(COL_SAND);
            } else {
                styleBox(step3Box, Color.parseColor("#182016"), COL_OK);
                step3Icon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_check, 14, Color.parseColor("#8EC26F")));
                step3StatusView.setText(installBuiltStatusView.getText());
                step3StatusView.setTextColor(Color.parseColor("#8EC26F"));
            }
        }
        if (installOfflineBtn != null) {
            if (needsRebuild) {
                styleActionButton(installOfflineBtn, Color.parseColor("#2A2822"), COL_SAND, COL_SAND);
                installOfflineBtn.setText(Strings.btnRebuildFirst(lang));
                setButtonIcon(installOfflineBtn, R.drawable.ic_refresh, 14, COL_SAND);
            } else {
                styleActionButton(installOfflineBtn, COL_OK, COL_OK, Color.parseColor("#10140D"));
                installOfflineBtn.setText(Strings.btnInstallOffline(lang));
                setButtonIcon(installOfflineBtn, R.drawable.ic_download, 14, Color.parseColor("#10140D"));
            }
        }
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
        runBuilderWorker(infiniteCaps, unlockPremium, workDir -> {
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
        runBuilderWorker(infiniteCaps, unlockPremium, workDir -> {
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

    private void runBuilderWorker(final boolean builtCaps, final boolean builtPrem, BuildTask task) {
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
                    Strings.recordBuiltOptions(this, builtCaps, builtPrem);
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

    private String getAppVersionName() {
        try {
            PackageInfo pi = getPackageManager().getPackageInfo(getPackageName(), 0);
            if (pi != null && pi.versionName != null && !pi.versionName.isEmpty()) {
                return pi.versionName;
            }
        } catch (Exception ignored) {
        }
        return "1.3.0";
    }

    private void onCheckAppUpdateClicked() {
        if (isDownloadingAppUpdate) {
            return;
        }
        if (appUpdateResult != null
                && appUpdateResult.status == AppUpdater.Status.UPDATE_AVAILABLE
                && appUpdateResult.release != null) {
            appUpdateDismissed = false;
            updateAppUpdateUi();
            showAppUpdateDialog(appUpdateResult.release);
            return;
        }
        startAppUpdateCheck(true);
    }

    private void startAppUpdateCheck(boolean manual) {
        if (isCheckingAppUpdate) {
            return;
        }
        isCheckingAppUpdate = true;
        updateAppUpdateUi();
        if (manual) {
            Toast.makeText(this, Strings.toastCheckingAppUpdate(lang), Toast.LENGTH_SHORT).show();
        }
        final String currentVer = getAppVersionName();
        new Thread(() -> {
            AppUpdater.CheckResult res = AppUpdater.checkLatestRelease(currentVer);
            runOnUiThread(() -> {
                isCheckingAppUpdate = false;
                appUpdateResult = res;
                if (res.status == AppUpdater.Status.UPDATE_AVAILABLE && res.release != null) {
                    appUpdateDismissed = false;
                }
                updateAppUpdateUi();
                if (manual) {
                    if (res.status == AppUpdater.Status.UPDATE_AVAILABLE && res.release != null) {
                        showAppUpdateDialog(res.release);
                    } else if (res.status == AppUpdater.Status.UP_TO_DATE && res.release != null) {
                        Toast.makeText(
                                this,
                                Strings.toastAppUpToDate(lang, res.currentVersion, res.release.version),
                                Toast.LENGTH_LONG).show();
                    } else {
                        String reason = res.error != null ? res.error : "Unknown error";
                        Toast.makeText(
                                this,
                                Strings.toastAppUpdateFailed(lang, reason),
                                Toast.LENGTH_LONG).show();
                    }
                }
            });
        }, "AppUpdateCheckThread").start();
    }

    private void updateAppUpdateUi() {
        if (updatePillBtn != null) {
            if (isCheckingAppUpdate) {
                updatePillBtn.setText(Strings.updatePillChecking(lang));
                stylePillButton(updatePillBtn, Color.parseColor("#24211A"), COL_BORDER, COL_MUTED);
                setButtonIcon(updatePillBtn, R.drawable.ic_download, 13, COL_MUTED);
            } else if (appUpdateResult != null
                    && appUpdateResult.status == AppUpdater.Status.UPDATE_AVAILABLE
                    && appUpdateResult.release != null) {
                updatePillBtn.setText("v" + appUpdateResult.release.version);
                stylePillButton(updatePillBtn, Color.parseColor("#342814"), COL_SAND, COL_SAND);
                setButtonIcon(updatePillBtn, R.drawable.ic_download, 13, COL_SAND);
            } else {
                updatePillBtn.setText(Strings.updatePillIdle(lang));
                stylePillButton(updatePillBtn, Color.parseColor("#24211A"), COL_BORDER, COL_SAND);
                setButtonIcon(updatePillBtn, R.drawable.ic_download, 13, COL_SAND);
            }
        }
        if (appUpdateBanner != null) {
            if (!appUpdateDismissed
                    && appUpdateResult != null
                    && appUpdateResult.status == AppUpdater.Status.UPDATE_AVAILABLE
                    && appUpdateResult.release != null) {
                AppUpdater.ReleaseInfo rel = appUpdateResult.release;
                appUpdateBannerTitleView.setText(
                        Strings.updateBannerTitle(lang, appUpdateResult.currentVersion, rel.version));
                appUpdateBannerDetailView.setText(Strings.updateBannerDetail(lang, rel.name));
                appUpdateBanner.setVisibility(View.VISIBLE);
            } else {
                appUpdateBanner.setVisibility(View.GONE);
            }
        }
    }

    private void stylePillButton(Button b, int bgColor, int strokeColor, int textColor) {
        b.setTextColor(textColor);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(bgColor);
        bg.setStroke(dp(1), strokeColor);
        bg.setCornerRadius(dp(5));
        b.setBackground(bg);
    }

    private void showAppUpdateDialog(AppUpdater.ReleaseInfo release) {
        boolean hasApk = release.downloadUrl != null && !release.downloadUrl.isEmpty();
        AlertDialog.Builder builder = new AlertDialog.Builder(this)
                .setTitle(Strings.dlgAppUpdateTitle(lang, release.version))
                .setMessage(Strings.dlgAppUpdateBody(
                        lang, getAppVersionName(), release.name, release.notes, hasApk))
                .setNeutralButton(Strings.btnOpenGitHubReleases(lang), (d, w) -> openUrl(release.htmlUrl))
                .setNegativeButton(Strings.dlgClose(lang), null);
        if (hasApk) {
            builder.setPositiveButton(Strings.btnDownloadInstallApk(lang),
                    (d, w) -> startAppUpdateDownload(release));
        }
        builder.show();
    }

    private void startAppUpdateDownload(AppUpdater.ReleaseInfo release) {
        if (isDownloadingAppUpdate) {
            return;
        }
        isDownloadingAppUpdate = true;

        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20), dp(14), dp(20), dp(14));

        ProgressBar pb = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        pb.setMax(100);
        pb.setProgress(0);
        box.addView(pb, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        TextView msgView = new TextView(this);
        msgView.setText(Strings.dlgDownloadingUpdate(lang, release.version));
        msgView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        msgView.setPadding(0, dp(8), 0, 0);
        box.addView(msgView);

        AlertDialog progressDlg = new AlertDialog.Builder(this)
                .setTitle(Strings.dlgAppUpdateTitle(lang, release.version))
                .setView(box)
                .setCancelable(false)
                .show();

        File destApk = LocalApkProvider.getSelfUpdateApkFile(this);
        new Thread(() -> {
            try {
                AppUpdater.downloadUpdateApk(release, destApk, (pct, status) -> runOnUiThread(() -> {
                    pb.setProgress(pct);
                    msgView.setText(Strings.dlgDownloadingUpdate(lang, release.version) + " (" + status + ")");
                }));
                runOnUiThread(() -> {
                    isDownloadingAppUpdate = false;
                    if (!isFinishing() && progressDlg.isShowing()) {
                        progressDlg.dismiss();
                    }
                    launchSelfUpdateInstaller(destApk);
                });
            } catch (Exception e) {
                runOnUiThread(() -> {
                    isDownloadingAppUpdate = false;
                    if (!isFinishing() && progressDlg.isShowing()) {
                        progressDlg.dismiss();
                    }
                    String err = e.getMessage() != null ? e.getMessage() : e.getClass().getSimpleName();
                    showErrorDialog(Strings.dlgDownloadFailedTitle(lang), err);
                });
            }
        }, "AppUpdateDownloadThread").start();
    }

    private void launchSelfUpdateInstaller(File apkFile) {
        if (!apkFile.isFile() || apkFile.length() == 0) {
            showErrorDialog(Strings.dlgDownloadFailedTitle(lang), "Downloaded APK missing");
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
        install.setDataAndType(LocalApkProvider.getSelfUpdateApkUri(this), "application/vnd.android.package-archive");
        install.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(install);
    }

    private void openUrl(String url) {
        if (url == null || !url.startsWith("https://")) {
            return;
        }
        try {
            Intent view = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
            view.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(view);
        } catch (Exception e) {
            Toast.makeText(this, String.valueOf(e.getMessage()), Toast.LENGTH_SHORT).show();
        }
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
        styleBox(box, bgColor, strokeColor);
        return box;
    }

    private void styleBox(LinearLayout box, int bgColor, int strokeColor) {
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(bgColor);
        bg.setStroke(dp(1), strokeColor);
        bg.setCornerRadius(dp(6));
        box.setBackground(bg);
    }

    private LinearLayout makeIconChip(int resId, int tintColor) {
        LinearLayout chip = new LinearLayout(this);
        chip.setGravity(Gravity.CENTER);
        chip.setPadding(dp(7), dp(7), dp(7), dp(7));
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(Color.parseColor("#27241E"));
        bg.setCornerRadius(dp(5));
        chip.setBackground(bg);
        ImageView iv = new ImageView(this);
        iv.setImageDrawable(makeTintedIcon(resId, 16, tintColor));
        chip.addView(iv, new LinearLayout.LayoutParams(dp(16), dp(16)));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.rightMargin = dp(10);
        chip.setLayoutParams(lp);
        return chip;
    }

    private Drawable makeTintedIcon(int resId, int sizeDp, int tintColor) {
        Drawable d = getDrawable(resId);
        if (d == null) return null;
        Drawable mut = d.mutate();
        mut.setTint(tintColor);
        int px = dp(sizeDp);
        mut.setBounds(0, 0, px, px);
        return mut;
    }

    private void setButtonIcon(Button btn, int resId, int sizeDp, int tintColor) {
        Drawable d = makeTintedIcon(resId, sizeDp, tintColor);
        btn.setCompoundDrawables(d, null, null, null);
        btn.setCompoundDrawablePadding(dp(6));
    }

    private Button makePillButton(String label, int bgColor, int strokeColor, int textColor) {
        Button b = new Button(this);
        b.setText(label);
        b.setTextColor(textColor);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setMinHeight(0);
        b.setMinimumHeight(0);
        b.setMinWidth(0);
        b.setMinimumWidth(0);
        b.setPadding(dp(9), dp(5), dp(9), dp(5));
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(bgColor);
        bg.setStroke(dp(1), strokeColor);
        bg.setCornerRadius(dp(5));
        b.setBackground(bg);
        return b;
    }

    private Button makeSmallButton(String label, int textColor) {
        Button b = new Button(this);
        b.setText(label);
        b.setTextColor(textColor);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        b.setMinHeight(0);
        b.setMinimumHeight(0);
        b.setMinWidth(0);
        b.setMinimumWidth(0);
        b.setPadding(dp(10), dp(6), dp(10), dp(6));
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(Color.parseColor("#2A2822"));
        bg.setStroke(dp(1), COL_BORDER);
        bg.setCornerRadius(dp(4));
        b.setBackground(bg);
        return b;
    }

    private Button makeActionButton(String label, int bgColor, int textColor) {
        Button b = new Button(this);
        b.setText(label);
        b.setTextColor(textColor);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        styleActionButton(b, bgColor, bgColor == Color.parseColor("#2A2822") ? COL_BORDER : bgColor, textColor);
        return b;
    }

    private void styleActionButton(Button b, int bgColor, int strokeColor, int textColor) {
        b.setTextColor(textColor);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(bgColor);
        bg.setStroke(dp(1), strokeColor);
        bg.setCornerRadius(dp(6));
        b.setBackground(bg);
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

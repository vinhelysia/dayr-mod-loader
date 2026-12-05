package com.rebase.dayrmodloader;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.text.Editable;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.util.LruCache;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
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
import java.util.Collections;
import java.util.Date;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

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
        PLAY,
        MODS,
        CATALOG,
        SAVES
    }

    private Tab activeTab = Tab.PLAY;
    private String lang = Strings.LANG_EN;
    private ModStore modStore;
    private SaveStore saveStore;
    private TargetAppInspector.InspectionResult lastInspection;

    private boolean setupExpanded = false;
    private final Set<String> expandedSaveFiles = new HashSet<>();

    private LinearLayout playTabContainer;
    private LinearLayout readyHeroCard;
    private TextView readyHeroTitleView;
    private TextView readyHeroSubView;
    private TextView tileModsValueView;
    private TextView tileSavesValueView;
    private LinearLayout rebuildNoticeBox;
    private Button setupToggleBtn;
    private LinearLayout setupWizardContainer;

    private LinearLayout targetCard;
    private ImageView targetStatusIcon;
    private TextView targetStatusView;
    private TextView targetDetailView;
    private TextView targetBadgeView;

    private LinearLayout navPlayItem;
    private LinearLayout navModsItem;
    private LinearLayout navCatalogItem;
    private LinearLayout navSavesItem;
    private ImageView navPlayIcon;
    private ImageView navModsIcon;
    private ImageView navCatalogIcon;
    private ImageView navSavesIcon;
    private TextView navPlayLabel;
    private TextView navModsLabel;
    private TextView navCatalogLabel;
    private TextView navSavesLabel;

    private LinearLayout modsTabContainer;
    private TextView diagSummaryView;
    private TextView modCountView;
    private Button updateAllModsBtn;
    private LinearLayout modsListContainer;

    private LinearLayout catalogTabContainer;
    private EditText catalogSearchInput;
    private String catalogSearchQuery = "";
    private LoadingViews.ShimmerStripView catalogLoadingStrip;
    private LoadingViews.SpinnerView catalogStatusSpinner;
    private TextView catalogStatusView;
    private Button catalogUpdateAllBtn;
    private Button catalogRefreshBtn;
    private LinearLayout catalogListContainer;

    private static final int CATALOG_PAGE_SIZE = 30;
    private static final ExecutorService THUMB_EXECUTOR = Executors.newFixedThreadPool(4, r -> {
        Thread t = new Thread(r, "ModThumbWorker");
        t.setDaemon(true);
        return t;
    });

    private final List<GitHubModCatalog.RemoteMod> remoteMods = new ArrayList<>();
    private String remoteCatalogStatus = "";
    private String remoteCatalogError = "";
    private volatile boolean isFetchingRemoteMods = false;
    private boolean remoteModsLoadedOnce = false;
    private volatile boolean isDownloadingRemoteMod = false;
    private int catalogVisibleLimit = CATALOG_PAGE_SIZE;
    private final LruCache<String, Bitmap> thumbBitmapCache = new LruCache<String, Bitmap>(8 * 1024) {
        @Override
        protected int sizeOf(String key, Bitmap value) {
            return Math.max(1, value.getByteCount() / 1024);
        }
    };
    private final Set<String> thumbFailedKeys = Collections.synchronizedSet(new HashSet<>());
    private final Set<String> thumbsInFlight = Collections.synchronizedSet(new HashSet<>());
    private final Map<String, List<Consumer<Bitmap>>> pendingThumbWaiters = new HashMap<>();

    private LinearLayout savesTabContainer;
    private TextView saveStatusView;
    private LinearLayout savesListContainer;

    private TextView installBuiltStatusView;
    private LoadingViews.ShimmerStripView installBuildShimmerStrip;
    private ProgressBar installProgressBar;
    private LoadingViews.SpinnerView installBuildSpinner;
    private TextView installProgressView;
    private Switch infiniteCapsSwitch;
    private Switch unlockPremiumSwitch;
    private Switch highRamHeroSwitch;
    private Switch highRamSetupSwitch;
    private boolean syncingHighRamSwitches = false;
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
        GitHubModCatalog.CatalogResult cachedCatalog = GitHubModCatalog.loadCachedCatalog(getCacheDir());
        if (cachedCatalog != null && !cachedCatalog.mods.isEmpty()) {
            remoteMods.addAll(cachedCatalog.mods);
            remoteCatalogStatus = cachedCatalog.sourceNote;
        }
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
    protected void onDestroy() {
        pendingThumbWaiters.clear();
        super.onDestroy();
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
        title.setText("GEIGER MOD LOADER");
        title.setTextColor(COL_SAND);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14.5f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setSingleLine(true);
        title.setEllipsize(TextUtils.TruncateAt.END);
        titleCol.addView(title);

        TextView subtitle = new TextView(this);
        subtitle.setText("Android  ·  v" + getAppVersionName() + "  ·  Forge Core v4.0");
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

        Button logPillBtn = makePillButton(Strings.btnViewLog(lang), Color.parseColor("#24211A"), COL_BORDER, COL_MUTED);
        setButtonIcon(logPillBtn, R.drawable.ic_terminal, 13, COL_MUTED);
        logPillBtn.setOnClickListener(v -> showModReportDialog());
        LinearLayout.LayoutParams lpLog = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lpLog.rightMargin = dp(6);
        topBar.addView(logPillBtn, lpLog);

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

        // Padded Content Area
        LinearLayout contentWrap = new LinearLayout(this);
        contentWrap.setOrientation(LinearLayout.VERTICAL);
        contentWrap.setPadding(dp(12), dp(10), dp(12), dp(6));

        LinearLayout freeNoticeBar = makeBox(Color.parseColor("#231D12"), Color.parseColor("#7A6132"));
        freeNoticeBar.setPadding(dp(10), dp(6), dp(10), dp(6));
        TextView freeNoticeTxt = new TextView(this);
        freeNoticeTxt.setText(Strings.freeAntiScamNotice(lang));
        freeNoticeTxt.setTextColor(COL_SAND);
        freeNoticeTxt.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.8f);
        freeNoticeTxt.setTypeface(Typeface.DEFAULT_BOLD);
        freeNoticeTxt.setMaxLines(2);
        freeNoticeTxt.setEllipsize(TextUtils.TruncateAt.END);
        freeNoticeBar.addView(freeNoticeTxt);
        freeNoticeBar.setOnClickListener(v -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/vinhelysia/geiger-mod-loader")));
            } catch (Throwable ignored) {
            }
        });
        contentWrap.addView(freeNoticeBar, lpWithBottomMargin(6));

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

        // --- TAB 1: PLAY / HOME DASHBOARD ---
        playTabContainer = new LinearLayout(this);
        playTabContainer.setOrientation(LinearLayout.VERTICAL);

        ScrollView playScroll = new ScrollView(this);
        LinearLayout playInner = new LinearLayout(this);
        playInner.setOrientation(LinearLayout.VERTICAL);

        // Ready Hero Card (shown when Day R Offline is installed)
        readyHeroCard = makeBox(Color.parseColor("#171E16"), Color.parseColor("#4E6B3D"));
        LinearLayout heroTopRow = new LinearLayout(this);
        heroTopRow.setOrientation(LinearLayout.HORIZONTAL);
        heroTopRow.setGravity(Gravity.CENTER_VERTICAL);

        ImageView heroShield = new ImageView(this);
        heroShield.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_check, 20, Color.parseColor("#8EC26F")));
        LinearLayout.LayoutParams hsLp = new LinearLayout.LayoutParams(dp(20), dp(20));
        hsLp.rightMargin = dp(10);
        heroTopRow.addView(heroShield, hsLp);

        LinearLayout heroTitleCol = new LinearLayout(this);
        heroTitleCol.setOrientation(LinearLayout.VERTICAL);
        readyHeroTitleView = new TextView(this);
        readyHeroTitleView.setTextColor(Color.parseColor("#8EC26F"));
        readyHeroTitleView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f);
        readyHeroTitleView.setTypeface(Typeface.DEFAULT_BOLD);
        heroTitleCol.addView(readyHeroTitleView);

        readyHeroSubView = new TextView(this);
        readyHeroSubView.setTextColor(COL_MUTED);
        readyHeroSubView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        heroTitleCol.addView(readyHeroSubView);
        heroTopRow.addView(heroTitleCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        readyHeroCard.addView(heroTopRow, lpWithBottomMargin(10));

        // 2 Summary Tiles (Active Mods + Backups)
        LinearLayout tilesRow = new LinearLayout(this);
        tilesRow.setOrientation(LinearLayout.HORIZONTAL);

        LinearLayout modsTile = makeBox(Color.parseColor("#181A1F"), COL_BORDER);
        TextView modsTileLbl = new TextView(this);
        modsTileLbl.setText(Strings.tileModsLabel(lang));
        modsTileLbl.setTextColor(COL_MUTED);
        modsTileLbl.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f);
        modsTileLbl.setTypeface(Typeface.DEFAULT_BOLD);
        modsTile.addView(modsTileLbl);
        tileModsValueView = new TextView(this);
        tileModsValueView.setTextColor(COL_SAND);
        tileModsValueView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f);
        tileModsValueView.setTypeface(Typeface.DEFAULT_BOLD);
        tileModsValueView.setPadding(0, dp(2), 0, 0);
        modsTile.addView(tileModsValueView);
        modsTile.setOnClickListener(v -> switchTab(Tab.MODS));
        LinearLayout.LayoutParams mtLp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        mtLp.rightMargin = dp(8);
        tilesRow.addView(modsTile, mtLp);

        LinearLayout savesTile = makeBox(Color.parseColor("#181A1F"), COL_BORDER);
        TextView savesTileLbl = new TextView(this);
        savesTileLbl.setText(Strings.tileSavesLabel(lang));
        savesTileLbl.setTextColor(COL_MUTED);
        savesTileLbl.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f);
        savesTileLbl.setTypeface(Typeface.DEFAULT_BOLD);
        savesTile.addView(savesTileLbl);
        tileSavesValueView = new TextView(this);
        tileSavesValueView.setTextColor(COL_BONE);
        tileSavesValueView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f);
        tileSavesValueView.setTypeface(Typeface.DEFAULT_BOLD);
        tileSavesValueView.setPadding(0, dp(2), 0, 0);
        savesTile.addView(tileSavesValueView);
        savesTile.setOnClickListener(v -> switchTab(Tab.SAVES));
        tilesRow.addView(savesTile, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        readyHeroCard.addView(tilesRow, lpWithBottomMargin(10));

        LinearLayout heroBoostBox = makeBox(Color.parseColor("#181A1F"), COL_BORDER);
        LinearLayout heroBoostRow = new LinearLayout(this);
        heroBoostRow.setOrientation(LinearLayout.HORIZONTAL);
        heroBoostRow.setGravity(Gravity.CENTER_VERTICAL);
        heroBoostRow.addView(makeIconChip(R.drawable.ic_terminal, COL_SAND));

        LinearLayout heroBoostTextCol = new LinearLayout(this);
        heroBoostTextCol.setOrientation(LinearLayout.VERTICAL);
        TextView heroBoostTitle = new TextView(this);
        heroBoostTitle.setText(Strings.optHighRamTitle(lang));
        heroBoostTitle.setTextColor(COL_BONE);
        heroBoostTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        heroBoostTitle.setTypeface(Typeface.DEFAULT_BOLD);
        heroBoostTextCol.addView(heroBoostTitle);

        TextView heroBoostDesc = new TextView(this);
        heroBoostDesc.setText(Strings.optHighRamDesc(lang));
        heroBoostDesc.setTextColor(COL_MUTED);
        heroBoostDesc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
        heroBoostTextCol.addView(heroBoostDesc);
        heroBoostRow.addView(heroBoostTextCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        highRamHeroSwitch = new Switch(this);
        highRamHeroSwitch.setChecked(Strings.getHighRamModeOption(this));
        highRamHeroSwitch.setOnCheckedChangeListener((btn, checked) -> onHighRamOptionToggled(checked));
        heroBoostRow.addView(highRamHeroSwitch);
        heroBoostBox.addView(heroBoostRow);
        readyHeroCard.addView(heroBoostBox, lpWithBottomMargin(12));

        rebuildNoticeBox = makeBox(Color.parseColor("#2A2016"), COL_SAND);
        TextView rebuildNoticeTv = new TextView(this);
        rebuildNoticeTv.setText(Strings.rebuildRequiredNote(lang));
        rebuildNoticeTv.setTextColor(COL_SAND);
        rebuildNoticeTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        rebuildNoticeBox.addView(rebuildNoticeTv);
        rebuildNoticeBox.setVisibility(View.GONE);
        readyHeroCard.addView(rebuildNoticeBox, lpWithBottomMargin(10));

        Button bigPlayBtn = makeActionButton(Strings.btnPlayDayR(lang), COL_SAND, Color.parseColor("#14130F"));
        bigPlayBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f);
        setButtonIcon(bigPlayBtn, R.drawable.ic_play, 18, Color.parseColor("#14130F"));
        bigPlayBtn.setOnClickListener(v -> onLaunchModsClicked());
        readyHeroCard.addView(bigPlayBtn, makeButtonLp(56, 0));

        playInner.addView(readyHeroCard, lpWithBottomMargin(8));

        setupToggleBtn = makeSmallButton(Strings.btnSetupOptionsToggle(lang, setupExpanded), COL_MUTED);
        setupToggleBtn.setOnClickListener(v -> {
            setupExpanded = !setupExpanded;
            renderInstallStatus();
        });
        playInner.addView(setupToggleBtn, makeButtonLp(36, 8));

        // Guided 2-Step Setup Wizard
        setupWizardContainer = new LinearLayout(this);
        setupWizardContainer.setOrientation(LinearLayout.VERTICAL);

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
        targetStatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
        targetStatusView.setTypeface(Typeface.DEFAULT_BOLD);
        targetTextCol.addView(targetStatusView);

        targetDetailView = new TextView(this);
        targetDetailView.setTextColor(COL_MUTED);
        targetDetailView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        targetDetailView.setPadding(0, dp(3), 0, 0);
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

        ImageView refreshIconBtn = new ImageView(this);
        refreshIconBtn.setImageDrawable(makeTintedIcon(R.drawable.ic_refresh, 16, COL_MUTED));
        refreshIconBtn.setPadding(dp(8), dp(6), dp(2), dp(6));
        refreshIconBtn.setOnClickListener(v -> refreshAll());
        targetRow.addView(refreshIconBtn);

        targetCard.addView(targetRow);
        setupWizardContainer.addView(targetCard, lpWithBottomMargin(8));

        // Optional Bonuses Card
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
        capsTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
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
        premTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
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

        View optsDivider2 = new View(this);
        optsDivider2.setBackgroundColor(COL_BORDER);
        LinearLayout.LayoutParams divLp2 = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(1));
        divLp2.topMargin = dp(8);
        divLp2.bottomMargin = dp(8);
        optsBox.addView(optsDivider2, divLp2);

        LinearLayout highRamRow = new LinearLayout(this);
        highRamRow.setOrientation(LinearLayout.HORIZONTAL);
        highRamRow.setGravity(Gravity.CENTER_VERTICAL);
        highRamRow.addView(makeIconChip(R.drawable.ic_terminal, COL_SAND));

        LinearLayout highRamTextCol = new LinearLayout(this);
        highRamTextCol.setOrientation(LinearLayout.VERTICAL);
        TextView highRamTitle = new TextView(this);
        highRamTitle.setText(Strings.optHighRamTitle(lang));
        highRamTitle.setTextColor(COL_BONE);
        highRamTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
        highRamTitle.setTypeface(Typeface.DEFAULT_BOLD);
        highRamTextCol.addView(highRamTitle);

        TextView highRamDesc = new TextView(this);
        highRamDesc.setText(Strings.optHighRamDesc(lang));
        highRamDesc.setTextColor(COL_MUTED);
        highRamDesc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        highRamTextCol.addView(highRamDesc);
        highRamRow.addView(highRamTextCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        highRamSetupSwitch = new Switch(this);
        highRamSetupSwitch.setChecked(Strings.getHighRamModeOption(this));
        highRamSetupSwitch.setOnCheckedChangeListener((btn, checked) -> onHighRamOptionToggled(checked));
        highRamRow.addView(highRamSetupSwitch);
        optsBox.addView(highRamRow);
        setupWizardContainer.addView(optsBox, lpWithBottomMargin(8));

        // Step 1: Create Day R Offline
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
        LoadingViews.styleTacticalProgressBar(this, installProgressBar);
        LinearLayout.LayoutParams pbLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(8));
        pbLp.topMargin = dp(6);
        pbLp.bottomMargin = dp(4);
        step2Box.addView(installProgressBar, pbLp);

        installBuildShimmerStrip = new LoadingViews.ShimmerStripView(this);
        installBuildShimmerStrip.setVisibility(View.GONE);
        LinearLayout.LayoutParams bsLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(3));
        bsLp.bottomMargin = dp(5);
        step2Box.addView(installBuildShimmerStrip, bsLp);

        LinearLayout installProgRow = new LinearLayout(this);
        installProgRow.setOrientation(LinearLayout.HORIZONTAL);
        installProgRow.setGravity(Gravity.CENTER_VERTICAL);
        installProgRow.setPadding(0, 0, 0, dp(8));

        installBuildSpinner = new LoadingViews.SpinnerView(this, 13f, COL_SAND);
        installBuildSpinner.setVisibility(View.GONE);
        LinearLayout.LayoutParams ibsLp = new LinearLayout.LayoutParams(dp(13), dp(13));
        ibsLp.rightMargin = dp(6);
        installProgRow.addView(installBuildSpinner, ibsLp);

        installProgressView = new TextView(this);
        installProgressView.setTextColor(COL_MUTED);
        installProgressView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        installProgressView.setText(lastInstallProgressMsg);
        installProgRow.addView(installProgressView, new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        step2Box.addView(installProgRow);

        patchInstalledBtn = makeActionButton(Strings.btnPatchInstalled(lang), COL_SAND, Color.parseColor("#14130F"));
        setButtonIcon(patchInstalledBtn, R.drawable.ic_nav_build, 14, Color.parseColor("#14130F"));
        patchInstalledBtn.setOnClickListener(v -> onPatchInstalledClicked());
        step2Box.addView(patchInstalledBtn, makeButtonLp(48, 8));

        buildFromFileBtn = makeActionButton(Strings.btnBuildFromFile(lang), Color.parseColor("#2A2822"), COL_BONE);
        setButtonIcon(buildFromFileBtn, R.drawable.ic_folder, 14, COL_BONE);
        buildFromFileBtn.setOnClickListener(v -> openSourceApkPicker());
        step2Box.addView(buildFromFileBtn, makeButtonLp(44, 8));

        Button getFreePkgBtn = makeActionButton(Strings.btnGetFreePackage(lang), Color.parseColor("#21201B"), COL_SAND);
        setButtonIcon(getFreePkgBtn, R.drawable.ic_globe, 14, COL_SAND);
        getFreePkgBtn.setOnClickListener(v -> showGetFreePackageDialog());
        step2Box.addView(getFreePkgBtn, makeButtonLp(42, 0));
        setupWizardContainer.addView(step2Box, lpWithBottomMargin(8));

        // Step 2: Install App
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
        step3StatusView.setPadding(0, dp(4), 0, dp(8));
        step3Box.addView(step3StatusView);

        installOfflineBtn = makeActionButton(Strings.btnInstallOffline(lang), COL_OK, Color.parseColor("#10140D"));
        installOfflineBtn.setOnClickListener(v -> onInstallOfflineClicked());
        step3Box.addView(installOfflineBtn, makeButtonLp(48, 0));
        setupWizardContainer.addView(step3Box, lpWithBottomMargin(8));

        playInner.addView(setupWizardContainer);
        playScroll.addView(playInner);
        playTabContainer.addView(playScroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        contentWrap.addView(playTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- TAB 2: MY MODS ---
        modsTabContainer = new LinearLayout(this);
        modsTabContainer.setOrientation(LinearLayout.VERTICAL);

        LinearLayout modsHeaderRow = new LinearLayout(this);
        modsHeaderRow.setOrientation(LinearLayout.HORIZONTAL);
        modsHeaderRow.setGravity(Gravity.CENTER_VERTICAL);
        modsHeaderRow.setPadding(0, 0, 0, dp(4));

        ImageView modsHdrIcon = new ImageView(this);
        modsHdrIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_nav_mods, 14, COL_SAND));
        LinearLayout.LayoutParams mhLp = new LinearLayout.LayoutParams(dp(14), dp(14));
        mhLp.rightMargin = dp(6);
        modsHeaderRow.addView(modsHdrIcon, mhLp);

        modCountView = new TextView(this);
        modCountView.setTextColor(COL_SAND);
        modCountView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        modCountView.setTypeface(Typeface.DEFAULT_BOLD);
        modCountView.setSingleLine(true);
        modCountView.setEllipsize(TextUtils.TruncateAt.END);
        modsHeaderRow.addView(modCountView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        updateAllModsBtn = makeSmallButton(Strings.btnUpdateAllMods(lang, 0), COL_SAND);
        setButtonIcon(updateAllModsBtn, R.drawable.ic_refresh, 11, COL_SAND);
        updateAllModsBtn.setOnClickListener(v -> startUpdateAllMods());
        LinearLayout.LayoutParams uaModsLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        uaModsLp.rightMargin = dp(6);
        modsHeaderRow.addView(updateAllModsBtn, uaModsLp);

        Button browseCatalogBtn = makeSmallButton(Strings.tabCatalog(lang), COL_SAND);
        setButtonIcon(browseCatalogBtn, R.drawable.ic_globe, 12, COL_SAND);
        browseCatalogBtn.setOnClickListener(v -> switchTab(Tab.CATALOG));
        modsHeaderRow.addView(browseCatalogBtn);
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
        Button importModBtn = makeActionButton(Strings.btnImportMod(lang), Color.parseColor("#2A2822"), COL_BONE);
        setButtonIcon(importModBtn, R.drawable.ic_upload, 14, COL_BONE);
        importModBtn.setOnClickListener(v -> openFilePicker(REQ_IMPORT_MOD));
        LinearLayout.LayoutParams ml = new LinearLayout.LayoutParams(0, dp(48), 1f);
        ml.rightMargin = dp(8);
        modsBottom.addView(importModBtn, ml);

        Button launchBtn = makeActionButton(Strings.btnSyncLaunch(lang), COL_SAND, Color.parseColor("#14130F"));
        setButtonIcon(launchBtn, R.drawable.ic_play, 14, Color.parseColor("#14130F"));
        launchBtn.setOnClickListener(v -> onLaunchModsClicked());
        modsBottom.addView(launchBtn, new LinearLayout.LayoutParams(0, dp(48), 1.15f));
        modsTabContainer.addView(modsBottom);
        contentWrap.addView(modsTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- TAB 3: GET MODS (ONLINE CATALOG) ---
        catalogTabContainer = new LinearLayout(this);
        catalogTabContainer.setOrientation(LinearLayout.VERTICAL);

        LinearLayout catalogTopBar = new LinearLayout(this);
        catalogTopBar.setOrientation(LinearLayout.HORIZONTAL);
        catalogTopBar.setGravity(Gravity.CENTER_VERTICAL);
        catalogTopBar.setPadding(0, 0, 0, dp(6));

        catalogSearchInput = new EditText(this);
        catalogSearchInput.setHint(Strings.catalogSearchHint(lang));
        catalogSearchInput.setHintTextColor(COL_MUTED);
        catalogSearchInput.setTextColor(COL_BONE);
        catalogSearchInput.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
        catalogSearchInput.setSingleLine(true);
        catalogSearchInput.setText(catalogSearchQuery);
        catalogSearchInput.setPadding(dp(10), dp(7), dp(10), dp(7));
        GradientDrawable searchBg = new GradientDrawable();
        searchBg.setColor(Color.parseColor("#1B1C20"));
        searchBg.setStroke(dp(1), COL_BORDER);
        searchBg.setCornerRadius(dp(5));
        catalogSearchInput.setBackground(searchBg);
        catalogSearchInput.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {
                catalogSearchQuery = s != null ? s.toString() : "";
                catalogVisibleLimit = CATALOG_PAGE_SIZE;
                renderGitHubModsList(modStore.listMods());
            }
            @Override
            public void afterTextChanged(Editable s) {}
        });
        catalogTopBar.addView(catalogSearchInput, new LinearLayout.LayoutParams(0, dp(38), 1f));

        catalogUpdateAllBtn = makeSmallButton(Strings.btnUpdateAllMods(lang, 0), COL_SAND);
        setButtonIcon(catalogUpdateAllBtn, R.drawable.ic_refresh, 11, COL_SAND);
        catalogUpdateAllBtn.setOnClickListener(v -> startUpdateAllMods());
        LinearLayout.LayoutParams ghUpAllLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, dp(38));
        ghUpAllLp.leftMargin = dp(6);
        catalogTopBar.addView(catalogUpdateAllBtn, ghUpAllLp);

        catalogRefreshBtn = makeSmallButton(Strings.btnRefresh(lang), COL_SAND);
        setButtonIcon(catalogRefreshBtn, R.drawable.ic_refresh, 11, COL_SAND);
        catalogRefreshBtn.setOnClickListener(v -> startFetchRemoteMods());
        LinearLayout.LayoutParams ghRefLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, dp(38));
        ghRefLp.leftMargin = dp(6);
        catalogTopBar.addView(catalogRefreshBtn, ghRefLp);
        catalogTabContainer.addView(catalogTopBar);

        catalogLoadingStrip = new LoadingViews.ShimmerStripView(this);
        catalogLoadingStrip.setVisibility(View.GONE);
        LinearLayout.LayoutParams stripLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(3));
        stripLp.bottomMargin = dp(5);
        catalogTabContainer.addView(catalogLoadingStrip, stripLp);

        LinearLayout catalogStatusRow = new LinearLayout(this);
        catalogStatusRow.setOrientation(LinearLayout.HORIZONTAL);
        catalogStatusRow.setGravity(Gravity.CENTER_VERTICAL);
        catalogStatusRow.setPadding(0, 0, 0, dp(6));

        catalogStatusSpinner = new LoadingViews.SpinnerView(this, 13f, COL_SAND);
        catalogStatusSpinner.setVisibility(View.GONE);
        LinearLayout.LayoutParams csSpinLp = new LinearLayout.LayoutParams(dp(13), dp(13));
        csSpinLp.rightMargin = dp(6);
        catalogStatusRow.addView(catalogStatusSpinner, csSpinLp);

        catalogStatusView = new TextView(this);
        catalogStatusView.setTextColor(COL_MUTED);
        catalogStatusView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
        catalogStatusView.setSingleLine(true);
        catalogStatusView.setEllipsize(TextUtils.TruncateAt.END);
        catalogStatusRow.addView(catalogStatusView, new LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        catalogTabContainer.addView(catalogStatusRow);

        ScrollView catalogScroll = new ScrollView(this);
        catalogListContainer = new LinearLayout(this);
        catalogListContainer.setOrientation(LinearLayout.VERTICAL);
        catalogScroll.addView(catalogListContainer);
        catalogTabContainer.addView(catalogScroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        contentWrap.addView(catalogTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- TAB 4: OFFLINE SAVES ---
        savesTabContainer = new LinearLayout(this);
        savesTabContainer.setOrientation(LinearLayout.VERTICAL);

        LinearLayout savesInfoCard = makeBox(COL_PANEL, COL_BORDER);
        LinearLayout savesHdrRow = new LinearLayout(this);
        savesHdrRow.setOrientation(LinearLayout.HORIZONTAL);
        savesHdrRow.setGravity(Gravity.CENTER_VERTICAL);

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
        savesInfoCard.addView(savesHdrRow);

        TextView savesNoteTv = new TextView(this);
        savesNoteTv.setText(Strings.saveInfoNote(lang));
        savesNoteTv.setTextColor(COL_MUTED);
        savesNoteTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
        savesNoteTv.setPadding(0, dp(3), 0, 0);
        savesInfoCard.addView(savesNoteTv);
        savesTabContainer.addView(savesInfoCard, lpWithBottomMargin(8));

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

        Button importSaveBtn = makeActionButton(Strings.btnImportSave(lang), Color.parseColor("#2A2822"), COL_BONE);
        setButtonIcon(importSaveBtn, R.drawable.ic_upload, 14, COL_BONE);
        importSaveBtn.setOnClickListener(v -> openFilePicker(REQ_IMPORT_SAVE));
        LinearLayout.LayoutParams sl = new LinearLayout.LayoutParams(0, dp(48), 1f);
        sl.rightMargin = dp(8);
        savesBottom.addView(importSaveBtn, sl);

        Button extractBtn = makeActionButton(Strings.btnExtractSave(lang), COL_SAND, Color.parseColor("#14130F"));
        setButtonIcon(extractBtn, R.drawable.ic_download, 14, Color.parseColor("#14130F"));
        extractBtn.setOnClickListener(v -> onExtractSaveClicked());
        savesBottom.addView(extractBtn, new LinearLayout.LayoutParams(0, dp(48), 1.3f));
        savesTabContainer.addView(savesBottom);
        contentWrap.addView(savesTabContainer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        root.addView(contentWrap, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // 4-Tab Bottom Navigation Bar
        View navTopDiv = new View(this);
        navTopDiv.setBackgroundColor(Color.parseColor("#2B2820"));
        root.addView(navTopDiv, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)));

        LinearLayout bottomNav = new LinearLayout(this);
        bottomNav.setOrientation(LinearLayout.HORIZONTAL);
        bottomNav.setBackgroundColor(Color.parseColor("#0F0E0C"));

        navPlayIcon = new ImageView(this);
        navPlayLabel = new TextView(this);
        navPlayItem = makeBottomNavItem(R.drawable.ic_play, Strings.tabPlay(lang), navPlayIcon, navPlayLabel, () -> switchTab(Tab.PLAY));
        bottomNav.addView(navPlayItem, new LinearLayout.LayoutParams(0, dp(56), 1f));

        navModsIcon = new ImageView(this);
        navModsLabel = new TextView(this);
        navModsItem = makeBottomNavItem(R.drawable.ic_nav_mods, Strings.tabMods(lang), navModsIcon, navModsLabel, () -> switchTab(Tab.MODS));
        bottomNav.addView(navModsItem, new LinearLayout.LayoutParams(0, dp(56), 1f));

        navCatalogIcon = new ImageView(this);
        navCatalogLabel = new TextView(this);
        navCatalogItem = makeBottomNavItem(R.drawable.ic_globe, Strings.tabCatalog(lang), navCatalogIcon, navCatalogLabel, () -> switchTab(Tab.CATALOG));
        bottomNav.addView(navCatalogItem, new LinearLayout.LayoutParams(0, dp(56), 1f));

        navSavesIcon = new ImageView(this);
        navSavesLabel = new TextView(this);
        navSavesItem = makeBottomNavItem(R.drawable.ic_nav_saves, Strings.tabSaves(lang), navSavesIcon, navSavesLabel, () -> switchTab(Tab.SAVES));
        bottomNav.addView(navSavesItem, new LinearLayout.LayoutParams(0, dp(56), 1f));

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

    private void onHighRamOptionToggled(boolean checked) {
        if (syncingHighRamSwitches) {
            return;
        }
        syncingHighRamSwitches = true;
        try {
            Strings.setHighRamModeOption(this, checked);
            if (highRamHeroSwitch != null && highRamHeroSwitch.isChecked() != checked) {
                highRamHeroSwitch.setChecked(checked);
            }
            if (highRamSetupSwitch != null && highRamSetupSwitch.isChecked() != checked) {
                highRamSetupSwitch.setChecked(checked);
            }
            try {
                modStore.writeIndexAndBuildManifestJson();
            } catch (IOException ignored) {
            }
        } finally {
            syncingHighRamSwitches = false;
        }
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
        if ((tab == Tab.MODS || tab == Tab.CATALOG) && !remoteModsLoadedOnce && !isFetchingRemoteMods) {
            startFetchRemoteMods();
        }
    }

    private void applyActiveTabVisibility() {
        playTabContainer.setVisibility(activeTab == Tab.PLAY ? View.VISIBLE : View.GONE);
        modsTabContainer.setVisibility(activeTab == Tab.MODS ? View.VISIBLE : View.GONE);
        catalogTabContainer.setVisibility(activeTab == Tab.CATALOG ? View.VISIBLE : View.GONE);
        savesTabContainer.setVisibility(activeTab == Tab.SAVES ? View.VISIBLE : View.GONE);
        applyTabStyling();
    }

    private void applyTabStyling() {
        styleBottomNavItem(navPlayItem, navPlayIcon, navPlayLabel, R.drawable.ic_play, activeTab == Tab.PLAY);
        styleBottomNavItem(navModsItem, navModsIcon, navModsLabel, R.drawable.ic_nav_mods, activeTab == Tab.MODS);
        styleBottomNavItem(navCatalogItem, navCatalogIcon, navCatalogLabel, R.drawable.ic_globe, activeTab == Tab.CATALOG);
        styleBottomNavItem(navSavesItem, navSavesIcon, navSavesLabel, R.drawable.ic_nav_saves, activeTab == Tab.SAVES);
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
                break;
            case OFFICIAL_OR_UNKNOWN_BAN_RISK:
                styleBox(targetCard, Color.parseColor("#2A2016"), COL_SAND);
                targetStatusIcon.setImageDrawable(makeTintedIcon(R.drawable.ic_shield_alert, 18, COL_SAND));
                targetStatusView.setText(Strings.targetOfficialRisk(lang, lastInspection.versionName));
                targetStatusView.setTextColor(COL_SAND);
                targetDetailView.setText(Strings.targetOfficialDetail(lang, lastInspection.versionName));
                targetBadgeView.setVisibility(View.GONE);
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
        Map<String, GitHubModCatalog.RemoteMod> remoteById = new HashMap<>();
        for (GitHubModCatalog.RemoteMod rmod : remoteMods) {
            remoteById.put(rmod.id, rmod);
        }
        Set<String> enabledInstalledIds = new HashSet<>();
        int updatableCount = 0;
        for (ModEntry m : mods) {
            if (m.enabled) enabledInstalledIds.add(m.id);
            GitHubModCatalog.RemoteMod rm = remoteById.get(m.id);
            if (rm != null && AppUpdater.isVersionNewer(rm.version, m.version)) {
                updatableCount++;
            }
        }
        styleUpdateAllModsButton(updateAllModsBtn, mods.size(), updatableCount);
        styleUpdateAllModsButton(catalogUpdateAllBtn, mods.size(), updatableCount);

        modCountView.setText(Strings.modsCount(lang, enabledCount, mods.size()));
        if (tileModsValueView != null) {
            tileModsValueView.setText(Strings.tileModsValue(lang, enabledCount, mods.size()));
        }

        renderGitHubModsList(mods);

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
            GitHubModCatalog.RemoteMod rmod = remoteById.get(mod.id);
            boolean hasUpdate = rmod != null && AppUpdater.isVersionNewer(rmod.version, mod.version);

            LinearLayout card = makeBox(COL_PANEL, (hasUpdate || mod.enabled) ? COL_SAND : COL_BORDER);
            LinearLayout top = new LinearLayout(this);
            top.setOrientation(LinearLayout.HORIZONTAL);
            top.setGravity(Gravity.CENTER_VERTICAL);

            top.addView(makeModThumbView(mod.iconPath, null, null, 44, mod.enabled));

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

            String metaText = (mod.kind == ModEntry.Kind.FOLDER_LUA ? "[LUA]" : "[JSON]")
                    + "  ·  v" + mod.version
                    + (hasUpdate ? (" -> v" + rmod.version + "  ·  [" + Strings.badgeUpdateAvail(lang) + "]") : "");
            TextView metaTv = new TextView(this);
            metaTv.setText(metaText);
            metaTv.setTextColor(hasUpdate ? COL_SAND : (mod.kind == ModEntry.Kind.FOLDER_LUA ? COL_SAND : COL_OK));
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
            if (hasUpdate) {
                Button updBtn = makeSmallButton(Strings.btnUpdateRemoteMod(lang, rmod.version), Color.parseColor("#14130F"));
                GradientDrawable ubg = new GradientDrawable();
                ubg.setColor(COL_SAND);
                ubg.setCornerRadius(dp(4));
                updBtn.setBackground(ubg);
                updBtn.setTypeface(Typeface.DEFAULT_BOLD);
                setButtonIcon(updBtn, R.drawable.ic_download, 11, Color.parseColor("#14130F"));
                final boolean keepDisabled = !mod.enabled;
                updBtn.setOnClickListener(v -> startInstallRemoteMod(rmod, enabledInstalledIds, keepDisabled));
                LinearLayout.LayoutParams updLp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                updLp.rightMargin = dp(8);
                actions.addView(updBtn, updLp);
            }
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

    private void styleUpdateAllModsButton(Button btn, int installedCount, int updatableCount) {
        if (btn == null) return;
        if (installedCount <= 0) {
            btn.setVisibility(View.GONE);
            return;
        }
        btn.setVisibility(View.VISIBLE);
        btn.setText(Strings.btnUpdateAllMods(lang, updatableCount));
        boolean enabled = !isDownloadingRemoteMod;
        btn.setEnabled(enabled);
        btn.setAlpha(enabled ? 1.0f : 0.55f);
        GradientDrawable bg = new GradientDrawable();
        if (updatableCount > 0) {
            int fg = Color.parseColor("#14130F");
            btn.setTextColor(fg);
            btn.setTypeface(Typeface.DEFAULT_BOLD);
            bg.setColor(COL_SAND);
            bg.setCornerRadius(dp(4));
            btn.setBackground(bg);
            setButtonIcon(btn, R.drawable.ic_download, 11, fg);
        } else {
            btn.setTextColor(COL_SAND);
            btn.setTypeface(Typeface.DEFAULT_BOLD);
            bg.setColor(Color.parseColor("#2A2822"));
            bg.setStroke(dp(1), COL_BORDER);
            bg.setCornerRadius(dp(4));
            btn.setBackground(bg);
            setButtonIcon(btn, R.drawable.ic_refresh, 11, COL_SAND);
        }
    }

    private void styleSubTabButton(Button btn, boolean active) {
        btn.setTextColor(active ? COL_SAND : COL_MUTED);
        btn.setTypeface(Typeface.DEFAULT_BOLD);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(active ? Color.parseColor("#2A2418") : Color.parseColor("#191815"));
        bg.setStroke(dp(1), active ? COL_SAND : COL_BORDER);
        bg.setCornerRadius(dp(5));
        btn.setBackground(bg);
    }

    private View makeModThumbView(String localIconPath, String remoteKey, String remoteUrl, int sizeDp, boolean active) {
        LinearLayout frame = new LinearLayout(this);
        frame.setGravity(Gravity.CENTER);
        frame.setPadding(dp(3), dp(3), dp(3), dp(3));
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(Color.parseColor("#181A1F"));
        bg.setStroke(dp(1), active ? COL_SAND : COL_BORDER);
        bg.setCornerRadius(dp(6));
        frame.setBackground(bg);

        ImageView iv = new ImageView(this);
        iv.setScaleType(ImageView.ScaleType.FIT_CENTER);
        int innerPx = dp(Math.max(20, sizeDp - 6));
        frame.addView(iv, new LinearLayout.LayoutParams(innerPx, innerPx));

        Bitmap cached = null;
        boolean remoteLoading = false;
        if (localIconPath != null && !localIconPath.isEmpty()) {
            String key = "local:" + localIconPath;
            cached = thumbBitmapCache.get(key);
            if (cached == null && !thumbFailedKeys.contains(key)) {
                cached = GitHubModCatalog.decodeLocalThumbnail(localIconPath, dp(sizeDp));
                if (cached != null) {
                    thumbBitmapCache.put(key, cached);
                } else {
                    thumbFailedKeys.add(key);
                }
            }
        } else if (remoteUrl != null && !remoteUrl.isEmpty()) {
            String memKey = (remoteKey != null && !remoteKey.isEmpty()) ? remoteKey : remoteUrl;
            cached = thumbBitmapCache.get(memKey);
            if (cached == null && !thumbFailedKeys.contains(memKey)) {
                remoteLoading = true;
                iv.setTag(memKey);
                final LoadingViews.ThumbShimmerDrawable shimmer = new LoadingViews.ThumbShimmerDrawable(this, 4f);
                iv.setBackground(shimmer);
                shimmer.start();
                iv.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener() {
                    @Override
                    public void onViewAttachedToWindow(View v) {
                        if (v.getBackground() == shimmer) shimmer.start();
                    }

                    @Override
                    public void onViewDetachedFromWindow(View v) {
                        shimmer.stop();
                    }
                });
                List<Consumer<Bitmap>> waiters = pendingThumbWaiters.get(memKey);
                if (waiters == null) {
                    waiters = new ArrayList<>();
                    pendingThumbWaiters.put(memKey, waiters);
                }
                waiters.add(loaded -> {
                    shimmer.stop();
                    if (!memKey.equals(iv.getTag())) {
                        return;
                    }
                    iv.setBackground(null);
                    if (loaded != null) {
                        if (iv.isAttachedToWindow()) {
                            iv.setAlpha(0f);
                            iv.setImageBitmap(loaded);
                            iv.animate().alpha(1f).setDuration(180L).start();
                        } else {
                            iv.setImageBitmap(loaded);
                        }
                    } else {
                        iv.setImageDrawable(makeTintedIcon(R.drawable.ic_pkg, Math.max(16, sizeDp / 2), active ? COL_SAND : COL_MUTED));
                    }
                });
                if (thumbsInFlight.add(memKey)) {
                    final int reqPx = dp(sizeDp);
                    final android.content.Context appCtx = getApplicationContext();
                    THUMB_EXECUTOR.execute(() -> {
                        Bitmap loaded = GitHubModCatalog.loadThumbnail(appCtx, memKey, remoteUrl, reqPx);
                        runOnUiThread(() -> {
                            thumbsInFlight.remove(memKey);
                            if (loaded != null) {
                                thumbBitmapCache.put(memKey, loaded);
                            } else {
                                thumbFailedKeys.add(memKey);
                            }
                            List<Consumer<Bitmap>> done = pendingThumbWaiters.remove(memKey);
                            if (done != null) {
                                for (Consumer<Bitmap> cb : done) {
                                    cb.accept(loaded);
                                }
                            }
                        });
                    });
                }
            }
        }

        if (cached != null) {
            iv.setImageBitmap(cached);
        } else if (!remoteLoading) {
            iv.setImageDrawable(makeTintedIcon(R.drawable.ic_pkg, Math.max(16, sizeDp / 2), active ? COL_SAND : COL_MUTED));
        }

        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp));
        lp.rightMargin = dp(10);
        frame.setLayoutParams(lp);
        return frame;
    }

    private void startFetchRemoteMods() {
        if (isFetchingRemoteMods) {
            return;
        }
        final File cacheDir = getCacheDir();
        if (remoteMods.isEmpty()) {
            GitHubModCatalog.CatalogResult cached = GitHubModCatalog.loadCachedCatalog(cacheDir);
            if (cached != null && !cached.mods.isEmpty()) {
                remoteMods.addAll(cached.mods);
                remoteCatalogStatus = cached.sourceNote;
            }
        }
        isFetchingRemoteMods = true;
        remoteModsLoadedOnce = true;
        remoteCatalogError = "";
        renderModsList();

        new Thread(() -> {
            try {
                GitHubModCatalog.CatalogResult res = GitHubModCatalog.fetchCatalog(cacheDir);
                runOnUiThread(() -> {
                    isFetchingRemoteMods = false;
                    remoteMods.clear();
                    remoteMods.addAll(res.mods);
                    remoteCatalogStatus = res.sourceNote;
                    remoteCatalogError = "";
                    renderModsList();
                });
            } catch (Exception e) {
                String msg = e.getMessage() != null ? e.getMessage() : e.getClass().getSimpleName();
                runOnUiThread(() -> {
                    isFetchingRemoteMods = false;
                    remoteCatalogError = msg;
                    renderModsList();
                });
            }
        }, "GitHubModCatalogFetch").start();
    }

    private void renderGitHubModsList(List<ModEntry> installedMods) {
        if (catalogRefreshBtn != null) {
            catalogRefreshBtn.setEnabled(!isFetchingRemoteMods);
            catalogRefreshBtn.setAlpha(isFetchingRemoteMods ? 0.55f : 1.0f);
        }
        if (catalogLoadingStrip != null) {
            catalogLoadingStrip.setVisibility(isFetchingRemoteMods ? View.VISIBLE : View.GONE);
        }
        if (catalogStatusSpinner != null) {
            catalogStatusSpinner.setVisibility(isFetchingRemoteMods ? View.VISIBLE : View.GONE);
        }
        if (catalogStatusView != null) {
            if (isFetchingRemoteMods) {
                catalogStatusView.setText(Strings.modsGitHubLoading(lang));
                catalogStatusView.setTextColor(COL_SAND);
            } else if (!remoteCatalogStatus.isEmpty()) {
                catalogStatusView.setText(remoteCatalogStatus);
                catalogStatusView.setTextColor(COL_MUTED);
            } else {
                catalogStatusView.setText("Geiger Mod Catalog");
                catalogStatusView.setTextColor(COL_MUTED);
            }
        }

        if (catalogListContainer == null) {
            return;
        }
        catalogListContainer.removeAllViews();
        if (isFetchingRemoteMods && remoteMods.isEmpty()) {
            LinearLayout banner = makeBox(Color.parseColor("#181C22"), COL_SAND);
            banner.setOrientation(LinearLayout.HORIZONTAL);
            banner.setGravity(Gravity.CENTER_VERTICAL);

            LoadingViews.SpinnerView heroSpinner = new LoadingViews.SpinnerView(this, 20f, Color.parseColor("#EAD19C"));
            LinearLayout.LayoutParams hsLp = new LinearLayout.LayoutParams(dp(20), dp(20));
            hsLp.rightMargin = dp(10);
            banner.addView(heroSpinner, hsLp);

            TextView loadingTv = new TextView(this);
            loadingTv.setText(Strings.modsGitHubLoading(lang));
            loadingTv.setTextColor(Color.parseColor("#EAD19C"));
            loadingTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
            loadingTv.setTypeface(Typeface.DEFAULT_BOLD);
            banner.addView(loadingTv, new LinearLayout.LayoutParams(
                    0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
            catalogListContainer.addView(banner, lpWithBottomMargin(10));

            for (int i = 0; i < 4; i++) {
                LoadingViews.SkeletonModCardView skel = new LoadingViews.SkeletonModCardView(this, i);
                catalogListContainer.addView(skel, lpWithBottomMargin(8));
            }
            return;
        }

        if (!remoteCatalogError.isEmpty()) {
            LinearLayout errCard = makeBox(COL_WARN_BG, COL_WARN_BORDER);
            TextView errTv = new TextView(this);
            errTv.setText(Strings.modsGitHubOffline(lang, remoteCatalogError));
            errTv.setTextColor(COL_WARN_TEXT);
            errTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
            errCard.addView(errTv);

            Button retryBtn = makeSmallButton(Strings.btnRetry(lang), COL_SAND);
            retryBtn.setOnClickListener(v -> startFetchRemoteMods());
            LinearLayout.LayoutParams rLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            rLp.topMargin = dp(8);
            errCard.addView(retryBtn, rLp);
            catalogListContainer.addView(errCard, lpWithBottomMargin(8));
            if (remoteMods.isEmpty()) {
                return;
            }
        }

        if (remoteMods.isEmpty()) {
            TextView empty = new TextView(this);
            empty.setText(Strings.modsGitHubEmpty(lang));
            empty.setTextColor(COL_MUTED);
            empty.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f);
            empty.setPadding(dp(4), dp(12), dp(4), dp(12));
            catalogListContainer.addView(empty);
            return;
        }

        Map<String, ModEntry> installedById = new HashMap<>();
        Set<String> enabledInstalledIds = new HashSet<>();
        for (ModEntry m : installedMods) {
            installedById.put(m.id, m);
            if (m.enabled) {
                enabledInstalledIds.add(m.id);
            }
        }

        String q = catalogSearchQuery != null ? catalogSearchQuery.trim().toLowerCase(Locale.US) : "";
        List<GitHubModCatalog.RemoteMod> matchedMods = new ArrayList<>();
        for (GitHubModCatalog.RemoteMod rmod : remoteMods) {
            if (!q.isEmpty()) {
                boolean match = rmod.name.toLowerCase(Locale.US).contains(q)
                        || rmod.id.toLowerCase(Locale.US).contains(q)
                        || rmod.author.toLowerCase(Locale.US).contains(q)
                        || rmod.description.toLowerCase(Locale.US).contains(q);
                if (!match) {
                    continue;
                }
            }
            matchedMods.add(rmod);
        }

        int renderCount = Math.min(matchedMods.size(), Math.max(CATALOG_PAGE_SIZE, catalogVisibleLimit));
        for (int idx = 0; idx < renderCount; idx++) {
            GitHubModCatalog.RemoteMod rmod = matchedMods.get(idx);
            ModEntry installed = installedById.get(rmod.id);
            boolean hasUpdate = installed != null && AppUpdater.isVersionNewer(rmod.version, installed.version);

            LinearLayout card = makeBox(COL_PANEL, hasUpdate ? COL_SAND : (installed != null ? COL_OK : COL_BORDER));
            LinearLayout top = new LinearLayout(this);
            top.setOrientation(LinearLayout.HORIZONTAL);
            top.setGravity(Gravity.CENTER_VERTICAL);

            String thumbKey = GitHubModCatalog.thumbnailCacheKey(rmod.id, rmod.version, rmod.iconUrl);
            top.addView(makeModThumbView(null, thumbKey, rmod.iconUrl, 48, installed != null));

            LinearLayout titleCol = new LinearLayout(this);
            titleCol.setOrientation(LinearLayout.VERTICAL);

            TextView nameTv = new TextView(this);
            nameTv.setText(rmod.name);
            nameTv.setTextColor(COL_BONE);
            nameTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f);
            nameTv.setTypeface(Typeface.DEFAULT_BOLD);
            nameTv.setSingleLine(true);
            nameTv.setEllipsize(TextUtils.TruncateAt.END);
            titleCol.addView(nameTv);

            double kb = Math.max(0.1, rmod.totalBytes / 1024.0);
            StringBuilder meta = new StringBuilder();
            meta.append("v").append(rmod.version)
                    .append("  ·  ").append(rmod.author)
                    .append("  ·  ").append(String.format(Locale.US, "%.0f KB", kb));
            if (hasUpdate) {
                meta.append("  ·  [").append(Strings.badgeUpdateAvail(lang)).append("]");
            } else if (installed != null) {
                meta.append("  ·  [").append(Strings.badgeInstalled(lang)).append("]");
            }
            TextView metaTv = new TextView(this);
            metaTv.setText(meta.toString());
            metaTv.setTextColor(hasUpdate ? COL_SAND : (installed != null ? Color.parseColor("#8EC26F") : COL_MUTED));
            metaTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f);
            titleCol.addView(metaTv);

            top.addView(titleCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
            card.addView(top);

            if (!rmod.description.isEmpty()) {
                TextView descTv = new TextView(this);
                descTv.setText(rmod.description);
                descTv.setTextColor(COL_MUTED);
                descTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f);
                descTv.setMaxLines(3);
                descTv.setEllipsize(TextUtils.TruncateAt.END);
                descTv.setPadding(0, dp(6), 0, dp(6));
                card.addView(descTv);
            }
            if (!rmod.dependencyIds.isEmpty()) {
                TextView depsTv = new TextView(this);
                depsTv.setText(Strings.modsDepsLine(lang, String.join(", ", rmod.dependencyIds)));
                depsTv.setTextColor(COL_SAND);
                depsTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f);
                depsTv.setPadding(0, 0, 0, dp(6));
                card.addView(depsTv);
            }

            LinearLayout actions = new LinearLayout(this);
            actions.setOrientation(LinearLayout.HORIZONTAL);

            String btnLabel = hasUpdate
                    ? Strings.btnUpdateRemoteMod(lang, rmod.version)
                    : (installed != null ? Strings.btnReinstallRemoteMod(lang) : Strings.btnInstallRemoteMod(lang));
            Button installBtn = makeSmallButton(btnLabel, hasUpdate || installed == null ? Color.parseColor("#14130F") : COL_SAND);
            if (hasUpdate || installed == null) {
                GradientDrawable ibg = new GradientDrawable();
                ibg.setColor(COL_SAND);
                ibg.setCornerRadius(dp(4));
                installBtn.setBackground(ibg);
                setButtonIcon(installBtn, R.drawable.ic_download, 12, Color.parseColor("#14130F"));
            }
            installBtn.setOnClickListener(v -> startInstallRemoteMod(rmod, enabledInstalledIds));
            actions.addView(installBtn);

            Button ghBtn = makeSmallButton(Strings.btnOpenGitHubReleases(lang), COL_MUTED);
            LinearLayout.LayoutParams ghLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            ghLp.leftMargin = dp(8);
            ghBtn.setOnClickListener(v -> openUrl(rmod.githubUrl));
            actions.addView(ghBtn, ghLp);

            card.addView(actions);
            catalogListContainer.addView(card, lpWithBottomMargin(8));
        }

        int remaining = matchedMods.size() - renderCount;
        if (remaining > 0) {
            String moreLabel = Strings.LANG_VI.equals(lang)
                    ? ("XEM THÊM (" + remaining + " MOD CÒN LẠI)")
                    : ("SHOW MORE (" + remaining + " REMAINING)");
            Button moreBtn = makeSmallButton(moreLabel, COL_SAND);
            moreBtn.setOnClickListener(v -> {
                catalogVisibleLimit += CATALOG_PAGE_SIZE;
                renderGitHubModsList(modStore.listMods());
            });
            LinearLayout.LayoutParams moreLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            moreLp.bottomMargin = dp(8);
            catalogListContainer.addView(moreBtn, moreLp);
        }
    }

    private void startInstallRemoteMod(GitHubModCatalog.RemoteMod target, Set<String> installedIds) {
        startInstallRemoteMod(target, installedIds, false);
    }

    private void startInstallRemoteMod(
            GitHubModCatalog.RemoteMod target,
            Set<String> installedIds,
            boolean keepTargetDisabled) {
        if (isDownloadingRemoteMod) {
            return;
        }
        isDownloadingRemoteMod = true;
        renderModsList();
        List<GitHubModCatalog.RemoteMod> plan =
                GitHubModCatalog.resolveInstallOrder(target, remoteMods, installedIds);

        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20), dp(14), dp(20), dp(14));

        LinearLayout hdrRow = new LinearLayout(this);
        hdrRow.setOrientation(LinearLayout.HORIZONTAL);
        hdrRow.setGravity(Gravity.CENTER_VERTICAL);
        hdrRow.setPadding(0, 0, 0, dp(10));

        LoadingViews.SpinnerView dlgSpinner = new LoadingViews.SpinnerView(this, 18f, COL_SAND);
        LinearLayout.LayoutParams dsLp = new LinearLayout.LayoutParams(dp(18), dp(18));
        dsLp.rightMargin = dp(8);
        hdrRow.addView(dlgSpinner, dsLp);

        TextView msgView = new TextView(this);
        msgView.setText(Strings.dlgInstallingModTitle(lang, target.name));
        msgView.setTextColor(COL_BONE);
        msgView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        msgView.setSingleLine(true);
        msgView.setEllipsize(TextUtils.TruncateAt.END);
        hdrRow.addView(msgView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        TextView pctView = new TextView(this);
        pctView.setText("0%");
        pctView.setTextColor(COL_SAND);
        pctView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        pctView.setTypeface(Typeface.DEFAULT_BOLD);
        LinearLayout.LayoutParams pctLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        pctLp.leftMargin = dp(8);
        hdrRow.addView(pctView, pctLp);
        box.addView(hdrRow);

        ProgressBar pb = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        pb.setMax(100);
        pb.setProgress(0);
        LoadingViews.styleTacticalProgressBar(this, pb);
        box.addView(pb, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(8)));

        AlertDialog progressDlg = new AlertDialog.Builder(this)
                .setTitle(Strings.dlgInstallingModTitle(lang, target.name))
                .setView(box)
                .setCancelable(false)
                .show();

        new Thread(() -> {
            try {
                int totalSteps = Math.max(1, plan.size());
                for (int i = 0; i < plan.size(); i++) {
                    GitHubModCatalog.RemoteMod m = plan.get(i);
                    final int basePct = (i * 100) / totalSteps;
                    final int spanPct = Math.max(1, 100 / totalSteps);
                    GitHubModCatalog.downloadAndInstallMod(m, modStore, getCacheDir(), (pct, fileMsg) ->
                            runOnUiThread(() -> {
                                int totalPct = Math.min(100, basePct + (pct * spanPct) / 100);
                                pb.setProgress(totalPct);
                                pctView.setText(totalPct + "%");
                                msgView.setText(fileMsg);
                            }));
                    if (keepTargetDisabled && m.id.equals(target.id)) {
                        modStore.setEnabled(m.id, false);
                    }
                }
                runOnUiThread(() -> {
                    isDownloadingRemoteMod = false;
                    if (!isFinishing() && progressDlg.isShowing()) {
                        progressDlg.dismiss();
                    }
                    thumbBitmapCache.evictAll();
                    thumbFailedKeys.clear();
                    Toast.makeText(this, Strings.toastModInstalledFromGitHub(lang, target.name), Toast.LENGTH_LONG).show();
                    refreshAll();
                });
            } catch (Exception e) {
                String err = e.getMessage() != null ? e.getMessage() : e.getClass().getSimpleName();
                runOnUiThread(() -> {
                    isDownloadingRemoteMod = false;
                    if (!isFinishing() && progressDlg.isShowing()) {
                        progressDlg.dismiss();
                    }
                    refreshAll();
                    showErrorDialog(Strings.dlgModDownloadFailedTitle(lang), err);
                });
            }
        }, "GitHubModInstallThread").start();
    }

    private void startUpdateAllMods() {
        if (isDownloadingRemoteMod) {
            return;
        }
        final List<ModEntry> currentMods = modStore.listMods();
        if (currentMods.isEmpty()) {
            return;
        }
        isDownloadingRemoteMod = true;
        renderModsList();

        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20), dp(14), dp(20), dp(14));

        LinearLayout hdrRow = new LinearLayout(this);
        hdrRow.setOrientation(LinearLayout.HORIZONTAL);
        hdrRow.setGravity(Gravity.CENTER_VERTICAL);
        hdrRow.setPadding(0, 0, 0, dp(10));

        LoadingViews.SpinnerView dlgSpinner = new LoadingViews.SpinnerView(this, 18f, COL_SAND);
        LinearLayout.LayoutParams dsLp = new LinearLayout.LayoutParams(dp(18), dp(18));
        dsLp.rightMargin = dp(8);
        hdrRow.addView(dlgSpinner, dsLp);

        TextView msgView = new TextView(this);
        msgView.setText(Strings.dlgCheckingModUpdates(lang));
        msgView.setTextColor(COL_BONE);
        msgView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        msgView.setSingleLine(true);
        msgView.setEllipsize(TextUtils.TruncateAt.END);
        hdrRow.addView(msgView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        TextView pctView = new TextView(this);
        pctView.setText("0%");
        pctView.setTextColor(COL_SAND);
        pctView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        pctView.setTypeface(Typeface.DEFAULT_BOLD);
        LinearLayout.LayoutParams pctLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        pctLp.leftMargin = dp(8);
        hdrRow.addView(pctView, pctLp);
        box.addView(hdrRow);

        ProgressBar pb = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        pb.setMax(100);
        pb.setProgress(3);
        LoadingViews.styleTacticalProgressBar(this, pb);
        box.addView(pb, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(8)));

        AlertDialog progressDlg = new AlertDialog.Builder(this)
                .setTitle(Strings.dlgUpdatingAllModsTitle(lang))
                .setView(box)
                .setCancelable(false)
                .show();

        final List<GitHubModCatalog.RemoteMod> fallbackCatalog = new ArrayList<>(remoteMods);
        final File cacheDir = getCacheDir();

        new Thread(() -> {
            try {
                List<GitHubModCatalog.RemoteMod> catalogToUse;
                try {
                    GitHubModCatalog.CatalogResult res = GitHubModCatalog.fetchCatalog(cacheDir);
                    catalogToUse = res.mods;
                    runOnUiThread(() -> {
                        remoteMods.clear();
                        remoteMods.addAll(res.mods);
                        remoteCatalogStatus = res.sourceNote;
                        remoteCatalogError = "";
                        remoteModsLoadedOnce = true;
                    });
                } catch (Exception fetchErr) {
                    if (!fallbackCatalog.isEmpty()) {
                        catalogToUse = fallbackCatalog;
                    } else {
                        throw fetchErr;
                    }
                }

                List<GitHubModCatalog.BulkUpdateItem> plan =
                        GitHubModCatalog.resolveBulkUpdateOrder(currentMods, catalogToUse);
                if (plan.isEmpty()) {
                    runOnUiThread(() -> {
                        isDownloadingRemoteMod = false;
                        if (!isFinishing() && progressDlg.isShowing()) {
                            progressDlg.dismiss();
                        }
                        refreshAll();
                        Toast.makeText(this, Strings.toastAllModsUpToDate(lang), Toast.LENGTH_SHORT).show();
                    });
                    return;
                }

                final int totalSteps = plan.size();
                for (int i = 0; i < totalSteps; i++) {
                    GitHubModCatalog.BulkUpdateItem item = plan.get(i);
                    final int stepNum = i + 1;
                    final int basePct = 5 + (i * 95) / totalSteps;
                    final int spanPct = Math.max(1, 95 / totalSteps);
                    GitHubModCatalog.downloadAndInstallMod(item.mod, modStore, cacheDir, (pct, fileMsg) ->
                            runOnUiThread(() -> {
                                int totalPct = Math.min(100, basePct + (pct * spanPct) / 100);
                                pb.setProgress(totalPct);
                                pctView.setText(totalPct + "%");
                                msgView.setText("[" + stepNum + "/" + totalSteps + "] " + fileMsg);
                            }));
                    if (item.keepDisabled) {
                        modStore.setEnabled(item.mod.id, false);
                    }
                }

                runOnUiThread(() -> {
                    isDownloadingRemoteMod = false;
                    if (!isFinishing() && progressDlg.isShowing()) {
                        progressDlg.dismiss();
                    }
                    thumbBitmapCache.evictAll();
                    thumbFailedKeys.clear();
                    refreshAll();
                    Toast.makeText(this, Strings.toastUpdatedAllMods(lang, totalSteps), Toast.LENGTH_LONG).show();
                });
            } catch (Exception e) {
                String err = e.getMessage() != null ? e.getMessage() : e.getClass().getSimpleName();
                runOnUiThread(() -> {
                    isDownloadingRemoteMod = false;
                    if (!isFinishing() && progressDlg.isShowing()) {
                        progressDlg.dismiss();
                    }
                    refreshAll();
                    showErrorDialog(Strings.dlgModDownloadFailedTitle(lang), err);
                });
            }
        }, "GitHubBulkUpdateThread").start();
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
        if (tileSavesValueView != null) {
            tileSavesValueView.setText(Strings.tileSavesValue(lang, snaps.size()));
        }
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
        boolean offlineReady = (lastInspection != null
                && lastInspection.status == TargetAppInspector.Status.OFFLINE_BASE_OK);

        if (readyHeroCard != null) {
            if (offlineReady) {
                readyHeroCard.setVisibility(View.VISIBLE);
                readyHeroTitleView.setText(Strings.targetOfflineReady(lang, lastInspection.versionName));
                readyHeroSubView.setText(Strings.targetOfflineDetail(lang));
                if (rebuildNoticeBox != null) {
                    rebuildNoticeBox.setVisibility(needsRebuild ? View.VISIBLE : View.GONE);
                }
            } else {
                readyHeroCard.setVisibility(View.GONE);
            }
        }
        if (setupToggleBtn != null) {
            setupToggleBtn.setVisibility(offlineReady ? View.VISIBLE : View.GONE);
            setupToggleBtn.setText(Strings.btnSetupOptionsToggle(lang, setupExpanded));
        }
        if (setupWizardContainer != null) {
            boolean showWizard = !offlineReady || setupExpanded || needsRebuild || isBuildingApk;
            setupWizardContainer.setVisibility(showWizard ? View.VISIBLE : View.GONE);
        }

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
        if (installBuildShimmerStrip != null) {
            installBuildShimmerStrip.setVisibility(isBuildingApk ? View.VISIBLE : View.GONE);
        }
        if (installBuildSpinner != null) {
            installBuildSpinner.setVisibility(isBuildingApk ? View.VISIBLE : View.GONE);
        }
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
                    .setPositiveButton(Strings.btnGoInstallTab(lang), (d, w) -> {
                        setupExpanded = true;
                        switchTab(Tab.PLAY);
                    })
                    .setNegativeButton(Strings.dlgOk(lang), null)
                    .show();
            return false;
        }
        if (lastInspection.status == TargetAppInspector.Status.OFFICIAL_OR_UNKNOWN_BAN_RISK) {
            new AlertDialog.Builder(this)
                    .setTitle(Strings.dlgBanRiskTitle(lang))
                    .setMessage(Strings.dlgBanRiskMsg(lang, lastInspection.versionName))
                    .setPositiveButton(Strings.btnGoInstallTab(lang), (d, w) -> {
                        setupExpanded = true;
                        switchTab(Tab.PLAY);
                    })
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
        String msg = Strings.isVi(lang)
                ? "Đang mở Geiger Offline (" + enabledCount + " mod)..."
                : "Launching Geiger Offline (" + enabledCount + " mods)...";
        startSyncAndLaunch(ModSyncService.SAVE_MODE_NONE, null, msg);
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
                                "Extracting save on Geiger Offline startup..."))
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
                                "Auto-backing up & loading `" + snap.fileName + "` into Geiger Offline..."))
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
            byte[] modBytes = readAssetBytes("modloader_bin/geiger_modloader.lu");
            byte[] mainBytes = readAssetBytes("modloader_bin/main_no_gpgs.lu");
            Map<String, byte[]> nativeLibs = loadBundledNativePluginLibs();
            ApkSignerV2.SigningMaterial mat = ensureDeviceSigningMaterial();
            File outApk = LocalApkProvider.getApkFile(this);
            return OnDeviceApkBuilder.buildFromApkList(
                    baseApk, splits, modBytes, mainBytes, infiniteCaps, unlockPremium, nativeLibs, workDir, outApk, mat, this::setInstallProgress);
        });
    }

    private void showGetFreePackageDialog() {
        new AlertDialog.Builder(this)
                .setTitle(Strings.dlgGetPackageTitle(lang))
                .setItems(Strings.dlgGetPackageOptions(lang), (d, which) -> {
                    if (which == 0) {
                        openUrl("https://day-r.en.uptodown.com/android");
                    } else if (which == 1) {
                        openUrl("https://apkpure.com/day-r-survival-last-survivor/com.gm_shaber.dayr");
                    } else if (which == 2) {
                        openUrl("https://play.google.com/store/apps/details?id=com.gm_shaber.dayr&gl=US");
                    }
                })
                .setNegativeButton(Strings.dlgCancel(lang), null)
                .show();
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
        String rawName = resolveDisplayName(uri, "geiger_source.xapk").replaceAll("[^a-zA-Z0-9._-]", "_");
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
            byte[] modBytes = readAssetBytes("modloader_bin/geiger_modloader.lu");
            byte[] mainBytes = readAssetBytes("modloader_bin/main_no_gpgs.lu");
            Map<String, byte[]> nativeLibs = loadBundledNativePluginLibs();
            ApkSignerV2.SigningMaterial mat = ensureDeviceSigningMaterial();
            File outApk = LocalApkProvider.getApkFile(this);
            return OnDeviceApkBuilder.buildFromXapkOrApkFile(
                    localCopy, Build.SUPPORTED_ABIS, modBytes, mainBytes, infiniteCaps, unlockPremium, nativeLibs, workDir, outApk, mat, this::setInstallProgress);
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
                    Toast.makeText(this, "Geiger Offline v" + report.gameVersion + " ready", Toast.LENGTH_LONG).show();
                });
            } catch (OnDeviceApkBuilder.PairipProtectedException e) {
                final String friendly = Strings.installPairipBlockedError(lang);
                runOnUiThread(() -> {
                    isBuildingApk = false;
                    lastInstallProgressMsg = "Blocked: Google Play Pairip detected (use free base package + Unlock Premium toggle)";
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
        }, "Geiger-OnDeviceApkBuilder").start();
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

    private Map<String, byte[]> loadBundledNativePluginLibs() {
        Map<String, byte[]> libs = new LinkedHashMap<>();
        for (String abi : new String[]{"arm64-v8a", "armeabi-v7a"}) {
            try {
                byte[] so = readAssetBytes("modloader_bin/" + abi + "/libplugin.geiger_native.so");
                if (so.length > 0) {
                    libs.put(abi, so);
                }
            } catch (IOException ignored) {
            }
        }
        return libs;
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
        return "1.5.2";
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

        LinearLayout hdrRow = new LinearLayout(this);
        hdrRow.setOrientation(LinearLayout.HORIZONTAL);
        hdrRow.setGravity(Gravity.CENTER_VERTICAL);
        hdrRow.setPadding(0, 0, 0, dp(10));

        LoadingViews.SpinnerView updSpinner = new LoadingViews.SpinnerView(this, 18f, COL_SAND);
        LinearLayout.LayoutParams usLp = new LinearLayout.LayoutParams(dp(18), dp(18));
        usLp.rightMargin = dp(8);
        hdrRow.addView(updSpinner, usLp);

        TextView msgView = new TextView(this);
        msgView.setText(Strings.dlgDownloadingUpdate(lang, release.version));
        msgView.setTextColor(COL_BONE);
        msgView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        msgView.setSingleLine(true);
        msgView.setEllipsize(TextUtils.TruncateAt.END);
        hdrRow.addView(msgView, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        TextView pctView = new TextView(this);
        pctView.setText("0%");
        pctView.setTextColor(COL_SAND);
        pctView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        pctView.setTypeface(Typeface.DEFAULT_BOLD);
        LinearLayout.LayoutParams pctLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        pctLp.leftMargin = dp(8);
        hdrRow.addView(pctView, pctLp);
        box.addView(hdrRow);

        ProgressBar pb = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        pb.setMax(100);
        pb.setProgress(0);
        LoadingViews.styleTacticalProgressBar(this, pb);
        box.addView(pb, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(8)));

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
                    pctView.setText(pct + "%");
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
        String preview = (mod.preview != null && !mod.preview.isEmpty()) ? mod.preview : modStore.readModPreview(mod);
        tv.setText(preview.isEmpty() ? "(empty)" : preview);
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

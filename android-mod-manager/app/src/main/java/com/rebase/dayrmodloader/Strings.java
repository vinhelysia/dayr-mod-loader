package com.rebase.dayrmodloader;

import android.app.ActivityManager;
import android.content.Context;
import android.content.SharedPreferences;

import java.util.Locale;

public final class Strings {
    public static final String LANG_EN = "en";
    public static final String LANG_VI = "vi";
    private static final String PREFS = "dayr_ui_prefs";
    private static final String KEY_LANG = "ui_lang";
    private static final String KEY_INF_CAPS = "opt_infinite_caps";
    private static final String KEY_UNLOCK_PREMIUM = "opt_unlock_premium";
    private static final String KEY_HIGH_RAM = "opt_high_ram_mode";
    private static final String KEY_BUILT_CAPS = "last_built_infinite_caps";
    private static final String KEY_BUILT_PREMIUM = "last_built_unlock_premium";
    private static final String KEY_HAS_BUILT_META = "has_built_opts_meta";

    private Strings() {}

    public static boolean getInfiniteCapsOption(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_INF_CAPS, false);
    }

    public static void setInfiniteCapsOption(Context ctx, boolean enabled) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putBoolean(KEY_INF_CAPS, enabled)
                .apply();
    }

    public static boolean getUnlockPremiumOption(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_UNLOCK_PREMIUM, false);
    }

    public static void setUnlockPremiumOption(Context ctx, boolean enabled) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putBoolean(KEY_UNLOCK_PREMIUM, enabled)
                .apply();
    }

    public static boolean isDeviceFourGbPlus(Context ctx) {
        try {
            ActivityManager am = (ActivityManager) ctx.getSystemService(Context.ACTIVITY_SERVICE);
            if (am != null) {
                ActivityManager.MemoryInfo mi = new ActivityManager.MemoryInfo();
                am.getMemoryInfo(mi);
                return mi.totalMem >= 3_700_000_000L;
            }
        } catch (Throwable ignored) {
        }
        return false;
    }

    public static boolean getHighRamModeOption(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        if (sp.contains(KEY_HIGH_RAM)) {
            return sp.getBoolean(KEY_HIGH_RAM, false);
        }
        return isDeviceFourGbPlus(ctx);
    }

    public static void setHighRamModeOption(Context ctx, boolean enabled) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putBoolean(KEY_HIGH_RAM, enabled)
                .apply();
    }

    public static void recordBuiltOptions(Context ctx, boolean infiniteCaps, boolean unlockPremium) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putBoolean(KEY_HAS_BUILT_META, true)
                .putBoolean(KEY_BUILT_CAPS, infiniteCaps)
                .putBoolean(KEY_BUILT_PREMIUM, unlockPremium)
                .apply();
    }

    public static boolean needsRebuildForOptions(Context ctx, boolean apkExists) {
        if (!apkExists) {
            return false;
        }
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        if (!sp.getBoolean(KEY_HAS_BUILT_META, false)) {
            return false;
        }
        return sp.getBoolean(KEY_INF_CAPS, false) != sp.getBoolean(KEY_BUILT_CAPS, false)
                || sp.getBoolean(KEY_UNLOCK_PREMIUM, false) != sp.getBoolean(KEY_BUILT_PREMIUM, false);
    }

    public static String getLang(Context ctx) {
        SharedPreferences sp = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        String saved = sp.getString(KEY_LANG, null);
        if (LANG_EN.equals(saved) || LANG_VI.equals(saved)) {
            return saved;
        }
        String devLang = Locale.getDefault().getLanguage();
        return "vi".equalsIgnoreCase(devLang) ? LANG_VI : LANG_EN;
    }

    public static void setLang(Context ctx, String lang) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putString(KEY_LANG, LANG_VI.equals(lang) ? LANG_VI : LANG_EN)
                .apply();
    }

    public static boolean isVi(String lang) {
        return LANG_VI.equals(lang);
    }

    public static String headerTitle(String l) {
        return isVi(l) ? "GEIGER MOD & SAVE LOADER // ANDROID" : "GEIGER MOD & SAVE LOADER // ANDROID";
    }

    public static String headerSubtitle(String l) {
        return isVi(l)
                ? "Forge Core v4.0 · Tạo bản Offline & Quản lý Mod, Lưu game"
                : "Forge Core v4.0 · Offline Setup, Mods & Save Backups";
    }

    public static String targetOfflineReady(String l, String ver) {
        return isVi(l)
                ? "GEIGER OFFLINE ĐÃ SẴN SÀNG (v" + ver + ")"
                : "GEIGER OFFLINE READY (v" + ver + ")";
    }

    public static String targetOfflineDetail(String l) {
        return isVi(l)
                ? "Chạy tách biệt hoàn toàn với bản Play Store. Bấm CHƠI NGAY bên dưới để vào game cùng các mod đã bật."
                : "Runs separately from the official Play Store app (account-safe offline mode). Tap PLAY below to launch with your active mods.";
    }

    public static String targetOfficialRisk(String l, String ver) {
        return isVi(l)
                ? "ĐÃ THẤY GAME GỐC TRÊN MÁY (v" + ver + ") — CHỈ CẦN TẠO BẢN OFFLINE"
                : "BASE GAME DETECTED (v" + ver + ") — CREATE GEIGER OFFLINE APP TO PLAY WITH MODS";
    }

    public static String targetOfficialDetail(String l, String ver) {
        return isVi(l)
                ? "Không cần gỡ bản gốc! Làm theo 2 bước bên dưới để tạo app Geiger Offline chạy song song."
                : "No uninstall needed! Follow the 2 easy steps below to create a separate Geiger Offline app.";
    }

    public static String targetNotInstalled(String l) {
        return isVi(l) ? "BẮT ĐẦU CÀI ĐẶT GEIGER OFFLINE (2 BƯỚC)" : "SET UP GEIGER OFFLINE (2 EASY STEPS)";
    }

    public static String targetNotInstalledDetail(String l) {
        return isVi(l)
                ? "Nếu máy đã cài game gốc từ Play Store, bấm Bước 1 bên dưới — hoặc chọn file .xapk / .apk trên máy."
                : "If the official game is installed from Play Store, tap Step 1 below — or pick a .xapk / .apk file from your phone.";
    }

    public static String targetPremiumOnlyTitle(String l, String ver) {
        return isVi(l)
                ? "ĐÃ THẤY BẢN PREMIUM (v" + ver + ") — CHỌN FILE BẢN MIỄN PHÍ"
                : "PREMIUM EDITION DETECTED (v" + ver + ") — PICK FREE .XAPK / .APK";
    }

    public static String targetPremiumOnlyDetail(String l) {
        return isVi(l)
                ? "Bản Premium có khóa bảo vệ của Google Play nên không sao chép trực tiếp được. Hãy giữ bản Premium, bật 'Mở khóa Premium' bên dưới rồi chọn file .xapk/.apk bản miễn phí."
                : "The paid Premium edition is Play-locked and cannot be cloned directly. Keep it installed, turn on 'Unlock Premium' below, and pick a free .xapk/.apk package.";
    }

    public static String targetClonePairipTitle(String l) {
        return isVi(l)
                ? "BẢN GEIGER OFFLINE CẦN TẠO LẠI TỪ BẢN MIỄN PHÍ"
                : "GEIGER OFFLINE NEEDS REBUILD FROM FREE PACKAGE";
    }

    public static String targetClonePairipDetail(String l) {
        return isVi(l)
                ? "Bản hiện tại được tạo từ gói Premium có khóa Play nên sẽ chuyển ra cửa hàng khi mở. Hãy bật 'Mở khóa Premium' và tạo lại từ gói game miễn phí."
                : "This copy came from the paid Premium package and redirects to Google Play. Turn on 'Unlock Premium' below and rebuild from a free survival package.";
    }

    public static String installOptionsTitle(String l) {
        return isVi(l) ? "TÙY CHỌN THÊM (KHÔNG BẮT BUỘC)" : "OPTIONAL BONUSES";
    }

    public static String optInfiniteCapsTitle(String l) {
        return isVi(l) ? "Nắp chai vô hạn (2,147,483,647 Caps)" : "Unlimited Caps (2,147,483,647)";
    }

    public static String optInfiniteCapsDesc(String l) {
        return isVi(l)
                ? "Mua đồ trong Shop Caps không bị trừ nắp chai"
                : "Max Caps balance · Shop purchases stay free";
    }

    public static String optUnlockPremiumTitle(String l) {
        return isVi(l) ? "Mở khóa Premium & Đặc quyền Quạ" : "Unlock Premium Perks";
    }

    public static String optUnlockPremiumDesc(String l) {
        return isVi(l)
                ? "Quạ, rương Premium và các đặc quyền thêm"
                : "Raven companion, Premium chests & extra perks";
    }

    public static String optHighRamTitle(String l) {
        return isVi(l)
                ? "Tăng tốc hiệu năng (RAM 4 GB+)"
                : "4 GB+ RAM Performance Boost";
    }

    public static String optHighRamDesc(String l) {
        return isVi(l)
                ? "Giữ texture trên RAM, đệm 144 ô bản đồ & giảm giật GC"
                : "Pin textures in VRAM, cache 144 map tiles & cut Lua GC pauses";
    }

    public static String step1Title(String l) {
        return isVi(l) ? "TÙY CHỌN THÊM" : "BONUS OPTIONS";
    }

    public static String step2Title(String l) {
        return isVi(l) ? "BƯỚC 1 · TẠO BẢN GEIGER OFFLINE" : "STEP 1 · CREATE GEIGER OFFLINE";
    }

    public static String step3Title(String l) {
        return isVi(l) ? "BƯỚC 2 · CÀI ĐẶT VÀO MÁY" : "STEP 2 · INSTALL APP";
    }

    public static String rebuildRequiredNote(String l) {
        return isVi(l)
                ? "Bạn vừa đổi tùy chọn Caps/Premium — hãy bấm Bước 1 để tạo lại rồi cài đặt ở Bước 2."
                : "Caps/Premium options changed — run Step 1 to rebuild, then Step 2 to update.";
    }

    public static String btnRebuildFirst(String l) {
        return isVi(l) ? "Cần tạo lại ở Bước 1 trước" : "Run Step 1 to Rebuild First";
    }

    public static String btnShowFiles(String l, int count) {
        return count + (isVi(l) ? " file" : " files");
    }

    public static String btnHideFiles(String l) {
        return isVi(l) ? "Ẩn file" : "Hide files";
    }

    public static String installPremiumOnlyError(String l) {
        return isVi(l)
                ? "Máy đang chỉ có bản Premium trả phí (có khóa Google Play Pairip), không thể vá 1 chạm từ bản này.\n\nHãy bật 'Mở khóa Premium (Basic + Extra)', bấm TẠO TỪ FILE .XAPK / .APK... và chọn file .xapk/.apk bản miễn phí để tạo Geiger Offline."
                : "Only the paid Premium edition (protected by Google Play Pairip) is installed, so 1-Tap cloning cannot run from it.\n\nEnable 'Unlock Premium (Basic + Extra)', tap BUILD FROM .XAPK / .APK..., and pick a free game .xapk/.apk file instead.";
    }

    public static String installPairipBlockedError(String l) {
        return isVi(l)
                ? "File APK/XAPK này chứa khóa bản quyền Google Play Pairip (từ gói Premium trả phí), khiến bản Offline bị tự động chuyển sang Google Play khi mở.\n\nCách khắc phục:\n1. Dùng gói game miễn phí từ Play Store hoặc file .xapk/.apk.\n2. Bật công tắc 'Mở khóa Premium (Basic + Extra)' trong TÙY CHỌN KHI TẠO BẢN OFFLINE.\n3. Tạo và cài lại Geiger Offline (vẫn giữ bản Premium gốc chạy song song)."
                : "This APK/XAPK contains Google Play Pairip protection (from the paid Premium package), which redirects cloned offline APKs straight to Google Play on launch.\n\nFix:\n1. Use the free game package from Play Store or .xapk/.apk.\n2. Turn ON 'Unlock Premium (Basic + Extra)' in OFFLINE BUILD OPTIONS.\n3. Rebuild and install Geiger Offline (keeps the official Premium app untouched side-by-side).";
    }

    public static String btnRefresh(String l) {
        return isVi(l) ? "Làm mới" : "Refresh";
    }

    public static String tabPlay(String l) {
        return isVi(l) ? "CHƠI NGAY" : "PLAY";
    }

    public static String tabMods(String l) {
        return isVi(l) ? "MOD CỦA TÔI" : "MY MODS";
    }

    public static String tabCatalog(String l) {
        return isVi(l) ? "TẢI MOD" : "GET MODS";
    }

    public static String tabSaves(String l) {
        return isVi(l) ? "LƯU GAME" : "SAVES";
    }

    public static String btnPlayDayR(String l) {
        return isVi(l) ? "CHƠI GEIGER OFFLINE" : "PLAY GEIGER OFFLINE";
    }

    public static String btnSetupOptionsToggle(String l, boolean expanded) {
        if (expanded) {
            return isVi(l) ? "Ẩn cài đặt lại / Tùy chọn Caps & Premium ▲" : "Hide Setup & Bonus Options ▲";
        }
        return isVi(l) ? "Cài đặt lại / Đổi tùy chọn Caps & Premium ▾" : "Setup / Change Bonus Options (Caps & Premium) ▾";
    }

    public static String tileModsLabel(String l) {
        return isVi(l) ? "MOD ĐANG BẬT" : "ACTIVE MODS";
    }

    public static String tileModsValue(String l, int enabled, int total) {
        return isVi(l) ? enabled + " / " + total + " Mod" : enabled + " / " + total + " Enabled";
    }

    public static String tileSavesLabel(String l) {
        return isVi(l) ? "BẢN SAO LƯU" : "SAVED BACKUPS";
    }

    public static String tileSavesValue(String l, int count) {
        return isVi(l) ? count + " Bản lưu" : count + (count == 1 ? " Backup" : " Backups");
    }

    public static String catalogSearchHint(String l) {
        return isVi(l) ? "Tìm mod theo tên, tác giả..." : "Search mods by name or author...";
    }

    public static String modDiagNone(String l) {
        return isVi(l)
                ? "Sẵn sàng nạp mod khi bạn bấm CHƠI GEIGER OFFLINE."
                : "Ready — tap PLAY GEIGER OFFLINE to load your enabled mods.";
    }

    public static String modDiagLast(String l, String firstLine) {
        return (isVi(l) ? "Lần chơi trước: " : "Last session: ") + firstLine;
    }

    public static String btnViewLog(String l) {
        return isVi(l) ? "Nhật ký" : "Logs";
    }

    public static String modsCount(String l, int enabled, int total) {
        return isVi(l)
                ? "MOD CỦA TÔI (" + enabled + " đang bật / " + total + ")"
                : "MY MODS (" + enabled + " enabled / " + total + ")";
    }

    public static String modsEmpty(String l) {
        return isVi(l)
                ? "Chưa có mod nào. Mở tab TẢI MOD để tải trực tiếp hoặc bấm + Thêm Mod (.zip)."
                : "No mods installed yet. Open GET MODS to browse online or tap + Add Mod (.zip).";
    }

    public static String btnInspect(String l) {
        return isVi(l) ? "Chi tiết" : "Inspect";
    }

    public static String btnDelete(String l) {
        return isVi(l) ? "Xóa" : "Delete";
    }

    public static String btnImportMod(String l) {
        return isVi(l) ? "+ Thêm Mod (.zip)" : "+ Add Mod (.zip)";
    }

    public static String btnSyncLaunch(String l) {
        return isVi(l) ? "CHƠI NGAY" : "PLAY";
    }

    public static String saveInfoNote(String l) {
        return isVi(l)
                ? "Sao lưu tiến trình chơi hoặc chuyển file Save (.zip) qua lại giữa Máy tính và Điện thoại."
                : "Back up your offline progress or share .zip saves between PC and Android.";
    }

    public static String savesEmpty(String l) {
        return isVi(l)
                ? "Chưa có bản sao lưu nào. Bấm SAO LƯU HIỆN TẠI để lưu game đang chơi, hoặc NHẬP .ZIP từ máy tính."
                : "No backups yet. Tap BACK UP CURRENT SAVE to save your phone progress, or IMPORT .ZIP from PC.";
    }

    public static String btnLoadSave(String l) {
        return isVi(l) ? "Nạp vào Game" : "Load into Game";
    }

    public static String btnExportSave(String l) {
        return isVi(l) ? "Xuất .zip" : "Export .zip";
    }

    public static String btnImportSave(String l) {
        return isVi(l) ? "Nhập .zip" : "Import .zip";
    }

    public static String btnExtractSave(String l) {
        return isVi(l) ? "Sao lưu hiện tại" : "Back Up Current Save";
    }

    public static String installIntroTitle(String l) {
        return isVi(l)
                ? "TẠO BẢN GEIGER OFFLINE RIÊNG BIỆT (GIỮ NGUYÊN BẢN GỐC)"
                : "CREATE SEPARATE GEIGER OFFLINE APP (SAFE FOR MAIN ACCOUNT)";
    }

    public static String installIntroBody(String l) {
        return isVi(l)
                ? "Ứng dụng sẽ tạo một bản Geiger Offline chạy song song với bản Play Store (tự tích hợp ModLoader v4.0, không chạm vào tài khoản chính)."
                : "Creates a standalone Geiger Offline app with ModLoader v4.0 that installs alongside the Play Store app without touching your main account.";
    }

    public static String btnPatchInstalled(String l) {
        return isVi(l) ? "Tạo nhanh từ game đang cài" : "Create from Installed Game";
    }

    public static String btnBuildFromFile(String l) {
        return isVi(l) ? "Hoặc chọn file .xapk / .apk..." : "Or pick .xapk / .apk file...";
    }

    public static String btnGetFreePackage(String l) {
        return isVi(l)
                ? "Tải gói game miễn phí (Uptodown / APKPure / Play)"
                : "Get Free Game Package (Uptodown / APKPure / Play)";
    }

    public static String dlgGetPackageTitle(String l) {
        return isVi(l)
                ? "Tải gói game miễn phí chính thức"
                : "Download Official Free Game Package";
    }

    public static String[] dlgGetPackageOptions(String l) {
        if (isVi(l)) {
            return new String[]{
                    "Uptodown — Tải trực tiếp .xapk & bản cũ (Không cần VPN)",
                    "APKPure — Tải gói .xapk miễn phí",
                    "Google Play Store — Trang chính thức (Vùng US / Quốc tế)"
            };
        }
        return new String[]{
                "Uptodown — Direct .xapk & Version Archive (No VPN needed)",
                "APKPure — Official Free .xapk Mirror",
                "Google Play Store — Official Listing (Global/US region)"
        };
    }

    public static String btnInstallOffline(String l) {
        return isVi(l) ? "CÀI ĐẶT / CẬP NHẬT GEIGER OFFLINE" : "INSTALL / UPDATE GEIGER OFFLINE";
    }

    public static String btnGoInstallTab(String l) {
        return isVi(l) ? "Đi tới Cài đặt" : "Go to Setup";
    }

    public static String installBuiltNone(String l) {
        return isVi(l)
                ? "Chưa tạo file cài đặt. Hãy bấm Bước 1 bên trên trước."
                : "Not built yet — run Step 1 above first.";
    }

    public static String installBuiltReady(String l, double mb, String shaShort) {
        return isVi(l)
                ? String.format(Locale.US, "Đã sẵn sàng cài đặt (%.1f MB)", mb)
                : String.format(Locale.US, "Ready to install (%.1f MB)", mb);
    }

    public static String installStartingInstalled(String l) {
        return isVi(l) ? "Đang đọc các gói APK game đang cài..." : "Reading installed game APK splits...";
    }

    public static String installCopyingFile(String l) {
        return isVi(l) ? "Đang sao chép file .xapk / .apk đã chọn..." : "Copying selected .xapk / .apk file...";
    }

    public static String installDone(String l, String ver, int patched, double mb) {
        return isVi(l)
                ? String.format(Locale.US, "Xong! Đã tạo Geiger Offline v%s độc lập (%d module, %.1f MB). Bấm CÀI / CẬP NHẬT bên dưới để cài song song với bản gốc!", ver, patched, mb)
                : String.format(Locale.US, "Done! Standalone Geiger Offline v%s built (%d modules, %.1f MB). Tap INSTALL / UPDATE below — installs alongside the official app!", ver, patched, mb);
    }

    public static String installNeedSourceError(String l) {
        return isVi(l)
                ? "Chưa cài game gốc từ Play Store trên máy (hoặc máy chặn đọc gói). Hãy dùng nút TẠO TỪ FILE .XAPK / .APK..."
                : "Official base game is not installed on this phone (or split APKs are unreadable). Use BUILD FROM .XAPK / .APK... instead.";
    }

    public static String installNeedUninstallFirst(String l) {
        return installNeedSourceError(l);
    }

    public static String installUnknownSourcesPrompt(String l) {
        return isVi(l)
                ? "Hãy bật \"Cho phép từ nguồn này\" cho Geiger Mod Loader rồi bấm lại nút Cài."
                : "Enable \"Allow from this source\" for Geiger Mod Loader, then tap Install again.";
    }

    public static String dlgOk(String l) { return "OK"; }
    public static String dlgCancel(String l) { return isVi(l) ? "Hủy" : "Cancel"; }
    public static String dlgClose(String l) { return isVi(l) ? "Đóng" : "Close"; }
    public static String dlgDelete(String l) { return isVi(l) ? "Xóa" : "Delete"; }

    public static String dlgNotInstalledTitle(String l) {
        return isVi(l) ? "Chưa cài bản Geiger Offline" : "Geiger Offline APK Not Installed";
    }

    public static String dlgNotInstalledMsg(String l) {
        return isVi(l)
                ? "Hãy mở tab CHƠI NGAY / Thiết lập để vá bản Play Store đang cài (hoặc từ file .xapk/.apk) trước."
                : "Open Setup first to patch your installed Play Store package (or pick a .xapk/.apk) into an Offline No-GPGS APK.";
    }

    public static String dlgBanRiskTitle(String l) {
        return isVi(l) ? "CẢNH BÁO KHÓA TÀI KHOẢN NGHIÊM TRỌNG" : "CRITICAL ACCOUNT BAN WARNING";
    }

    public static String dlgBanRiskMsg(String l, String ver) {
        return isVi(l)
                ? "Bản game (v" + ver + ") đang cài dùng chữ ký Play Store gốc.\n\nChèn mod hoặc sửa save khi Google Play Games / đồng bộ online còn hoạt động SẼ bị khóa tài khoản!\n\nHãy tạo và cài bản Geiger Offline."
                : "The installed game app (v" + ver + ") uses the official Play Store signature.\n\nInjecting mods or modified saves while Google Play Games / online authentication is active WILL get your account banned!\n\nBuild and install the Geiger Offline No-GPGS APK first.";
    }

    public static String dlgStaySafe(String l) {
        return isVi(l) ? "Đóng (Giữ an toàn)" : "Cancel (Stay Safe)";
    }

    public static String dlgLaunchModsMsg(String l, int activeMods) {
        return isVi(l)
                ? "Bạn sắp chèn " + activeMods + " mod vào Geiger Offline.\n\nCẢNH BÁO: Không bao giờ khôi phục hay liên kết tài khoản Google Play Games vào bản đã mod, nếu không tài khoản SẼ bị khóa.\n\nTiếp tục mở Geiger Offline với " + activeMods + " mod?"
                : "You are about to inject " + activeMods + " mod(s) into Geiger Offline.\n\nWARNING: Never restore or link an online / Google Play Games account with modded builds, or your account WILL be banned.\n\nContinue offline with " + activeMods + " enabled mod(s)?";
    }

    public static String dlgConfirmLaunch(String l) {
        return isVi(l) ? "Xác nhận mở Offline" : "Confirm Offline Launch";
    }

    public static String dlgExtractTitle(String l) {
        return isVi(l) ? "Trích xuất Save Offline" : "Extract Offline Save";
    }

    public static String dlgExtractMsg(String l) {
        return isVi(l)
                ? "Geiger Offline sẽ mở nhanh để gửi file save trên máy (data_*.txt, profile.txt, setting.lua, config.cfg) vào Kho Mod Loader.\n\nTiếp tục?"
                : "Geiger Offline will launch briefly to send its local save files (data_*.txt, profile.txt, setting.lua, config.cfg) to the Mod Loader Vault.\n\nProceed?";
    }

    public static String dlgExtractConfirm(String l) {
        return isVi(l) ? "Mở & Trích xuất" : "Extract & Launch";
    }

    public static String dlgRestoreTitle(String l) {
        return isVi(l) ? "Nạp Save Offline vào Geiger Offline" : "Load Offline Save into Geiger Offline";
    }

    public static String dlgRestoreMsg(String l, String fileName, int fileCount) {
        return isVi(l)
                ? "Thao tác này sẽ ghi đè save offline hiện tại của Geiger Offline bằng:\n" + fileName + " (" + fileCount + " file)\n\nSave hiện tại trên máy sẽ được tự động sao lưu trước khi thay thế.\n\nCẢNH BÁO BAN: Không bao giờ nạp save offline/mod lên tài khoản Play Games online.\n\nTiếp tục?"
                : "This will overwrite your active Geiger Offline save with:\n" + fileName + " (" + fileCount + " file(s))\n\nYour current save will be automatically backed up to the vault first before replacement.\n\nACCOUNT BAN WARNING: Never restore offline/modded saves onto a Play Games online account.\n\nContinue?";
    }

    public static String dlgRestoreConfirm(String l) {
        return isVi(l) ? "Sao lưu & Nạp Save" : "Auto-Backup & Load Save";
    }

    public static String saveModsOk(String l, String names) {
        return isVi(l)
                ? "Mod của save (đang bật): " + names
                : "Mods in save (active): " + names;
    }

    public static String saveModsMissingBadge(String l, String issues) {
        return isVi(l)
                ? "⚠ THIẾU / TẮT MOD: " + issues
                : "⚠ MISSING / DISABLED MODS: " + issues;
    }

    public static String saveModsVanilla(String l) {
        return isVi(l) ? "Mod của save: Không có (Vanilla)" : "Mods in save: None (Vanilla)";
    }

    public static String saveModsUnknown(String l) {
        return isVi(l)
                ? "Save cũ chưa ghi danh sách mod — hãy bật đúng mod trước khi nạp nếu có đồ mod"
                : "Legacy save (no mod list tag) — make sure matching mods are enabled before loading";
    }

    public static String dlgMissingModsTitle(String l) {
        return isVi(l) ? "⚠ CẢNH BÁO: THIẾU / CHƯA BẬT MOD" : "⚠ MISSING / DISABLED MODS WARNING";
    }

    public static String dlgMissingModsMsg(String l, String fileName, String details) {
        return isVi(l)
                ? "File save `" + fileName + "` được tạo cùng các mod sau nhưng hiện chưa bật/chưa cài:\n\n"
                        + details
                        + "\n\nNếu nạp save khi thiếu mod, đồ mod trong túi đồ có thể bị xóa khi game tự lưu hoặc gây văng game khi mở trang bị/chiến đấu."
                : "Save `" + fileName + "` was created with these mods that are currently disabled or not installed:\n\n"
                        + details
                        + "\n\nLoading without them can strip modded items on autosave or crash if a modded weapon is equipped.";
    }

    public static String dlgEnableModsAndLoad(String l) {
        return isVi(l) ? "Bật Mod & Nạp Save" : "Enable Mods & Load";
    }

    public static String dlgOpenModsTab(String l) {
        return isVi(l) ? "Mở tab Mod" : "Open Mods Tab";
    }

    public static String dlgLoadAnywayRisk(String l) {
        return isVi(l) ? "Vẫn nạp (Rủi ro)" : "Load Anyway";
    }

    public static String dlgLogTitle(String l) {
        return isVi(l) ? "Nhật ký Mod Loader" : "Mod Loader Runtime Log";
    }

    public static String dlgLogEmpty(String l) {
        return isVi(l)
                ? "Chưa nhận được báo cáo từ Geiger Offline.\n\nHãy vuốt tắt hoàn toàn Geiger Offline khỏi Đa nhiệm rồi bấm CHƠI NGAY."
                : "No diagnostic report received from Geiger Offline yet.\n\nMake sure Geiger Offline is fully closed (swipe away from Recents), then tap PLAY.";
    }

    public static String dlgDeleteModTitle(String l) {
        return isVi(l) ? "Xóa Mod" : "Delete Mod";
    }

    public static String dlgDeleteModMsg(String l, String name) {
        return isVi(l) ? "Xóa `" + name + "` khỏi Mod Loader?" : "Remove `" + name + "` from Mod Loader storage?";
    }

    public static String dlgDeleteSnapTitle(String l) {
        return isVi(l) ? "Xóa bản lưu Save" : "Delete Save Snapshot";
    }

    public static String dlgDeleteSnapMsg(String l, String fileName) {
        return isVi(l) ? "Xóa `" + fileName + "` khỏi kho lưu?" : "Delete `" + fileName + "` from vault?";
    }

    public static String updatePillIdle(String l) {
        return isVi(l) ? "Cập nhật" : "Update";
    }

    public static String updatePillChecking(String l) {
        return isVi(l) ? "Đang tìm..." : "Checking...";
    }

    public static String updateBannerTitle(String l, String currentVer, String latestVer) {
        return isVi(l)
                ? "CÓ BẢN CẬP NHẬT MOD MANAGER (v" + currentVer + " -> v" + latestVer + ")"
                : "MOD MANAGER UPDATE AVAILABLE (v" + currentVer + " -> v" + latestVer + ")";
    }

    public static String updateBannerDetail(String l, String releaseName) {
        return isVi(l)
                ? "Phiên bản GitHub mới: " + releaseName
                : "New GitHub release: " + releaseName;
    }

    public static String btnUpdateNow(String l) {
        return isVi(l) ? "Cập nhật" : "Update";
    }

    public static String toastCheckingAppUpdate(String l) {
        return isVi(l) ? "Đang kiểm tra bản cập nhật trên GitHub..." : "Checking GitHub Releases for updates...";
    }

    public static String toastAppUpToDate(String l, String currentVer, String latestVer) {
        return isVi(l)
                ? "Mod Manager đang ở bản mới nhất (v" + currentVer + ", GitHub v" + latestVer + ")"
                : "Mod Manager is up to date (v" + currentVer + ", GitHub v" + latestVer + ")";
    }

    public static String toastAppUpdateFailed(String l, String reason) {
        return isVi(l)
                ? "Không kiểm tra được cập nhật: " + reason
                : "Update check failed: " + reason;
    }

    public static String dlgAppUpdateTitle(String l, String latestVer) {
        return isVi(l)
                ? "Cập nhật Geiger Mod Loader v" + latestVer
                : "Update Geiger Mod Loader v" + latestVer;
    }

    public static String dlgAppUpdateBody(String l, String currentVer, String releaseName, String notes, boolean hasApk) {
        StringBuilder sb = new StringBuilder();
        sb.append(isVi(l)
                ? "Phiên bản hiện tại: v" + currentVer + "\nBản phát hành mới: " + releaseName
                : "Installed version: v" + currentVer + "\nNew release: " + releaseName);
        if (notes != null && !notes.isEmpty()) {
            String trimmed = notes.length() > 500 ? notes.substring(0, 500) + "..." : notes;
            sb.append("\n\n").append(trimmed);
        }
        if (!hasApk) {
            sb.append("\n\n").append(isVi(l)
                    ? "Bản phát hành chưa đính kèm GeigerModManager.apk — hãy mở trang GitHub Releases."
                    : "GeigerModManager.apk is not attached to this release — open GitHub Releases to download.");
        }
        return sb.toString();
    }

    public static String btnDownloadInstallApk(String l) {
        return isVi(l) ? "Tải & Cài đặt" : "Download & Install";
    }

    public static String btnOpenGitHubReleases(String l) {
        return isVi(l) ? "Mở GitHub" : "Open GitHub";
    }

    public static String dlgDownloadingUpdate(String l, String version) {
        return isVi(l)
                ? "Đang tải Geiger Mod Loader v" + version + "..."
                : "Downloading Geiger Mod Loader v" + version + "...";
    }

    public static String dlgDownloadFailedTitle(String l) {
        return isVi(l) ? "Tải bản cập nhật thất bại" : "Update Download Failed";
    }

    public static String modsSubInstalled(String l, int count) {
        return isVi(l) ? "Đã cài (" + count + ")" : "Installed (" + count + ")";
    }

    public static String modsSubGitHub(String l) {
        return isVi(l) ? "Kho GitHub" : "GitHub Online";
    }

    public static String modsGitHubLoading(String l) {
        return isVi(l)
                ? "Đang tải danh sách mod từ kho Geiger..."
                : "Fetching mods from Geiger Catalog...";
    }

    public static String modsGitHubOffline(String l, String reason) {
        return isVi(l)
                ? "Không kết nối được kho trực tuyến (" + reason + "). Các mod đã cài trên máy vẫn hoạt động bình thường."
                : "Online catalog unreachable (" + reason + "). Local installed mods still work offline.";
    }

    public static String modsGitHubEmpty(String l) {
        return isVi(l)
                ? "Chưa tìm thấy mod nào trong kho trực tuyến."
                : "No published mods found in the catalog yet.";
    }

    public static String btnRetry(String l) {
        return isVi(l) ? "Thử lại" : "Retry";
    }

    public static String btnInstallRemoteMod(String l) {
        return isVi(l) ? "Tải & Cài" : "Install";
    }

    public static String btnUpdateRemoteMod(String l, String version) {
        return isVi(l) ? "Cập nhật v" + version : "Update v" + version;
    }

    public static String btnUpdateAllMods(String l, int count) {
        if (count > 0) {
            return isVi(l) ? "Cập nhật tất cả (" + count + ")" : "Update All (" + count + ")";
        }
        return isVi(l) ? "Cập nhật tất cả" : "Update All";
    }

    public static String dlgUpdatingAllModsTitle(String l) {
        return isVi(l) ? "Đang cập nhật tất cả Mod" : "Updating Installed Mods";
    }

    public static String dlgCheckingModUpdates(String l) {
        return isVi(l)
                ? "Đang kiểm tra bản cập nhật mod trên GitHub..."
                : "Checking GitHub catalog for mod updates...";
    }

    public static String toastUpdatedAllMods(String l, int count) {
        return isVi(l)
                ? "Đã cập nhật " + count + " mod lên bản mới nhất! Nhấn CHƠI NGAY để vào game."
                : "Updated " + count + " mod(s) to the latest version! Tap PLAY to launch.";
    }

    public static String toastAllModsUpToDate(String l) {
        return isVi(l)
                ? "Tất cả mod đã cài đều đang ở bản mới nhất!"
                : "All installed mods are already up to date!";
    }

    public static String btnReinstallRemoteMod(String l) {
        return isVi(l) ? "Cài lại" : "Reinstall";
    }

    public static String badgeInstalled(String l) {
        return isVi(l) ? "ĐÃ CÀI" : "INSTALLED";
    }

    public static String badgeUpdateAvail(String l) {
        return isVi(l) ? "CÓ BẢN MỚI" : "UPDATE";
    }

    public static String dlgInstallingModTitle(String l, String modName) {
        return isVi(l) ? "Đang tải " + modName : "Installing " + modName;
    }

    public static String dlgModDownloadFailedTitle(String l) {
        return isVi(l) ? "Tải mod thất bại" : "Mod Download Failed";
    }

    public static String toastModInstalledFromGitHub(String l, String modName) {
        return isVi(l)
                ? "Đã cài " + modName + "! Mở tab CHƠI NGAY để vào game."
                : "Installed " + modName + "! Tap PLAY to launch with it.";
    }

    public static String modsDepsLine(String l, String deps) {
        return isVi(l) ? "Phụ thuộc: " + deps : "Requires: " + deps;
    }

    public static String freeAntiScamNotice(String l) {
        return isVi(l)
                ? "MIỄN PHÍ 100% CHO CỘNG ĐỒNG bởi VinhElysia (Geiger Modding · Cấm mua bán) · Nếu bạn phải trả tiền, bạn đã bị lừa đảo!"
                : "100% FREE FOR THE COMMUNITY by VinhElysia (Geiger Modding · No Commercial Sale) · If you paid for this software or its mods, you got scammed!";
    }
}

package com.rebase.dayrmodloader;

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
    private static final String KEY_CAPS_IAP = "opt_caps_iap";
    private static final String KEY_BUILT_CAPS = "last_built_infinite_caps";
    private static final String KEY_BUILT_PREMIUM = "last_built_unlock_premium";
    private static final String KEY_BUILT_CAPS_IAP = "last_built_caps_iap";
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

    public static boolean getCapsIapOption(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_CAPS_IAP, true);
    }

    public static void setCapsIapOption(Context ctx, boolean enabled) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putBoolean(KEY_CAPS_IAP, enabled)
                .apply();
    }

    public static void recordBuiltOptions(Context ctx, boolean infiniteCaps, boolean unlockPremium, boolean capsIap) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
                .edit()
                .putBoolean(KEY_HAS_BUILT_META, true)
                .putBoolean(KEY_BUILT_CAPS, infiniteCaps)
                .putBoolean(KEY_BUILT_PREMIUM, unlockPremium)
                .putBoolean(KEY_BUILT_CAPS_IAP, capsIap)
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
        if (!sp.contains(KEY_BUILT_CAPS_IAP)) {
            return true;
        }
        return sp.getBoolean(KEY_INF_CAPS, false) != sp.getBoolean(KEY_BUILT_CAPS, false)
                || sp.getBoolean(KEY_UNLOCK_PREMIUM, false) != sp.getBoolean(KEY_BUILT_PREMIUM, false)
                || sp.getBoolean(KEY_CAPS_IAP, true) != sp.getBoolean(KEY_BUILT_CAPS_IAP, true);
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
        return isVi(l) ? "DAY R MOD & SAVE LOADER // ANDROID" : "DAY R MOD & SAVE LOADER // ANDROID";
    }

    public static String headerSubtitle(String l) {
        return isVi(l)
                ? "Tự tạo bản Offline không GPGS trên điện thoại + Quản lý Mod & Save"
                : "Phone-Only Offline Patcher + Dynamic Mod Sync & Offline Save Vault";
    }

    public static String banPill(String l) {
        return isVi(l) ? "Quy tắc Ban" : "Ban Rule";
    }

    public static String banShortBody(String l) {
        return isVi(l)
                ? "Không bao giờ nạp hay liên kết Google Play Games vào Day R Offline. Chỉ dùng file save trên máy."
                : "Never restore or link Google Play Games inside modded Day R Offline. Use local saves only.";
    }

    public static String banTitle(String l) {
        return isVi(l) ? "CẢNH BÁO KHÓA TÀI KHOẢN" : "ACCOUNT BAN WARNING";
    }

    public static String banBody(String l) {
        return isVi(l)
                ? "Chèn mod hoặc save đã sửa vào tài khoản có Google Play Games / lưu online SẼ bị khóa tài khoản. Chỉ dùng với bản Offline No-GPGS cho file save trên máy."
                : "Injecting mods or modified saves into an account linked with Google Play Games or online saves WILL get your account banned. Use only the Offline No-GPGS Base APK for local saves.";
    }

    public static String btnRefresh(String l) {
        return isVi(l) ? "LÀM MỚI" : "REFRESH";
    }

    public static String targetOfflineReady(String l, String ver) {
        return isVi(l)
                ? "DAY R OFFLINE ĐỘC LẬP SẴN SÀNG (v" + ver + ")"
                : "STANDALONE DAY R OFFLINE READY (v" + ver + ")";
    }

    public static String targetOfflineDetail(String l) {
        return isVi(l)
                ? "Chạy song song với bản Play Store gốc (GPGS đã tắt). An toàn tuyệt đối, không ảnh hưởng tài khoản chính."
                : "Runs side-by-side alongside Play Store Day R (GPGS disabled). Local saves are completely isolated.";
    }

    public static String targetOfficialRisk(String l, String ver) {
        return isVi(l)
                ? "ĐÃ THẤY DAY R PLAY STORE GỐC (v" + ver + ") — CHƯA TẠO BẢN OFFLINE"
                : "PLAY STORE DAY R DETECTED (v" + ver + ") — CLONE NOT BUILT YET";
    }

    public static String targetOfficialDetail(String l, String ver) {
        return isVi(l)
                ? "Không cần gỡ bản Play Store! Mở tab CÀI BẢN OFFLINE và bấm tạo bản Day R Offline chạy song song."
                : "No need to uninstall! Open INSTALL BASE and tap 1-Tap Build to clone a side-by-side Day R Offline app.";
    }

    public static String targetNotInstalled(String l) {
        return isVi(l) ? "CHƯA CÀI DAY R OFFLINE" : "DAY R OFFLINE NOT INSTALLED";
    }

    public static String targetNotInstalledDetail(String l) {
        return isVi(l)
                ? "Cài Day R từ Play Store rồi vá 1 chạm (không cần gỡ), hoặc chọn file .xapk/.apk trong tab CÀI BẢN OFFLINE."
                : "Install Day R from Play Store (no uninstall needed!) or pick a .xapk/.apk inside INSTALL BASE.";
    }

    public static String targetPremiumOnlyTitle(String l, String ver) {
        return isVi(l)
                ? "ĐÃ THẤY DAY R PREMIUM (v" + ver + ") — KHÔNG THỂ CLONE TRỰC TIẾP"
                : "DAY R PREMIUM DETECTED (v" + ver + ") — USE .XAPK / .APK";
    }

    public static String targetPremiumOnlyDetail(String l) {
        return isVi(l)
                ? "Bản Premium trả phí có khóa Google Play Pairip nên không dùng để build offline được (sẽ tự chuyển sang Google Play). Hãy giữ bản Premium, chọn file .xapk/.apk Day R bản miễn phí (com.gm_shaber.dayr) trong CÀI BẢN OFFLINE và bật 'Mở khóa Premium (Basic + Extra)'."
                : "Paid Day R Premium uses Google Play Pairip licensing, so cloning it redirects straight to Google Play on launch. Keep Premium installed, pick a free Day R Survival (com.gm_shaber.dayr) .xapk/.apk inside INSTALL BASE, and enable 'Unlock Premium (Basic + Extra)'.";
    }

    public static String targetClonePairipTitle(String l) {
        return isVi(l)
                ? "DAY R OFFLINE ĐƯỢC TẠO TỪ BẢN PREMIUM CÓ PAIRIP — CẦN BUILD LẠI"
                : "DAY R OFFLINE BUILT FROM PAIRIP PREMIUM — REBUILD REQUIRED";
    }

    public static String targetClonePairipDetail(String l) {
        return isVi(l)
                ? "Bản Day R Offline hiện tại chứa khóa Google Play Pairip từ bản Premium trả phí nên sẽ tự chuyển sang Google Play khi mở. Hãy vào CÀI BẢN OFFLINE, bật Mở khóa Premium (Basic + Extra), rồi tạo từ bản Day R Survival miễn phí (com.gm_shaber.dayr)."
                : "This Day R Offline APK contains Google Play Pairip from paid Day R Premium, which redirects to Google Play on launch. Open INSTALL BASE, enable Unlock Premium (Basic + Extra), and build from free Day R Survival (com.gm_shaber.dayr).";
    }

    public static String installOptionsTitle(String l) {
        return isVi(l) ? "TÙY CHỌN KHI TẠO BẢN OFFLINE" : "OFFLINE BUILD OPTIONS";
    }

    public static String optInfiniteCapsTitle(String l) {
        return isVi(l) ? "Nắp chai vô hạn (2,147,483,647 Caps)" : "Infinite Caps (2,147,483,647)";
    }

    public static String optInfiniteCapsDesc(String l) {
        return isVi(l)
                ? "2,147,483,647 Caps · không trừ khi mua"
                : "2,147,483,647 Caps · no shop spend";
    }

    public static String optUnlockPremiumTitle(String l) {
        return isVi(l) ? "Mở khóa Premium (Basic + Extra)" : "Unlock Premium (Basic + Extra)";
    }

    public static String optUnlockPremiumDesc(String l) {
        return isVi(l)
                ? "Quạ, Rương Premium, đặc quyền thêm"
                : "Raven, Premium chests, extra perks";
    }

    public static String optCapsIapTitle(String l) {
        return isVi(l) ? "Mua bằng tiền thật → Nắp chai" : "Real-Money IAP → Caps";
    }

    public static String optCapsIapDesc(String l) {
        return isVi(l)
                ? "Gói Caps, Premium, ưu đãi và Battle Pass mua bằng Nắp chai, không cần mạng"
                : "Caps packs, premium, offers and battle pass cost Caps, fully offline";
    }

    public static String step1Title(String l) {
        return isVi(l) ? "1. TÙY CHỌN PATCH" : "1. PATCH OPTIONS";
    }

    public static String step2Title(String l) {
        return isVi(l) ? "2. TẠO APK OFFLINE" : "2. BUILD OFFLINE APK";
    }

    public static String step3Title(String l) {
        return isVi(l) ? "3. CÀI ĐẶT" : "3. INSTALL";
    }

    public static String rebuildRequiredNote(String l) {
        return isVi(l)
                ? "Đã đổi tùy chọn — cần Build lại APK ở Bước 2 trước khi cài"
                : "Options changed — rebuild APK in Step 2 before installing";
    }

    public static String btnRebuildFirst(String l) {
        return isVi(l) ? "Build lại ở Bước 2 trước" : "Rebuild in Step 2 First";
    }

    public static String btnShowFiles(String l, int count) {
        return count + (isVi(l) ? " file" : " files");
    }

    public static String btnHideFiles(String l) {
        return isVi(l) ? "Ẩn file" : "Hide files";
    }

    public static String installPremiumOnlyError(String l) {
        return isVi(l)
                ? "Máy đang chỉ có bản Day R Premium trả phí (có khóa Google Play Pairip), không thể vá 1 chạm từ bản này.\n\nHãy bật 'Mở khóa Premium (Basic + Extra)', bấm TẠO TỪ FILE .XAPK / .APK... và chọn file .xapk/.apk Day R bản miễn phí (com.gm_shaber.dayr) để tạo bản Day R Offline."
                : "Only paid Day R Premium (protected by Google Play Pairip) is installed, so 1-Tap cloning cannot run from it.\n\nEnable 'Unlock Premium (Basic + Extra)', tap BUILD FROM .XAPK / .APK..., and pick a free Day R Survival (com.gm_shaber.dayr) .xapk/.apk file instead.";
    }

    public static String installPairipBlockedError(String l) {
        return isVi(l)
                ? "File APK/XAPK này chứa khóa bản quyền Google Play Pairip (từ Day R Premium trả phí), khiến bản Offline bị tự động chuyển sang Google Play khi mở.\n\nCách khắc phục:\n1. Dùng bản Day R Survival miễn phí (com.gm_shaber.dayr) từ Play Store hoặc file .xapk/.apk.\n2. Bật công tắc 'Mở khóa Premium (Basic + Extra)' trong TÙY CHỌN KHI TẠO BẢN OFFLINE.\n3. Tạo và cài lại Day R Offline (vẫn giữ bản Premium gốc chạy song song)."
                : "This APK/XAPK contains Google Play Pairip protection (from paid Day R Premium), which redirects cloned offline APKs straight to Google Play on launch.\n\nFix:\n1. Use free Day R Survival (com.gm_shaber.dayr) from Play Store or .xapk/.apk.\n2. Turn ON 'Unlock Premium (Basic + Extra)' in OFFLINE BUILD OPTIONS.\n3. Rebuild and install Day R Offline (keeps official Day R Premium untouched side-by-side).";
    }

    public static String tabMods(String l) {
        return isVi(l) ? "MOD" : "MODS";
    }

    public static String tabSaves(String l) {
        return isVi(l) ? "LƯU GAME" : "OFFLINE SAVES";
    }

    public static String tabInstall(String l) {
        return isVi(l) ? "CÀI BẢN OFFLINE" : "INSTALL BASE";
    }

    public static String modDiagNone(String l) {
        return isVi(l)
                ? "Chưa có nhật ký chạy. Vuốt tắt Day R trong Đa nhiệm nếu đang mở, rồi bấm ĐỒNG BỘ & CHƠI."
                : "Boot log: none yet. Swipe Day R closed if already running, then tap SYNC & LAUNCH.";
    }

    public static String modDiagLast(String l, String firstLine) {
        return (isVi(l) ? "Lần mở gần nhất: " : "Last boot: ") + firstLine;
    }

    public static String btnViewLog(String l) {
        return isVi(l) ? "XEM LOG" : "VIEW LOG";
    }

    public static String modsCount(String l, int enabled, int total) {
        return isVi(l)
                ? "MOD ĐÃ CÀI (" + enabled + " BẬT / " + total + " TỔNG)"
                : "INSTALLED MODS (" + enabled + " ENABLED / " + total + " TOTAL)";
    }

    public static String modsEmpty(String l) {
        return isVi(l)
                ? "Chưa có mod nào. Bấm NHẬP MOD (.ZIP / .JSON) để thêm mod tải về từ web."
                : "No mods installed yet. Tap IMPORT MOD (.ZIP / .JSON) to add a downloaded mod.";
    }

    public static String btnInspect(String l) {
        return isVi(l) ? "XEM MÃ" : "INSPECT";
    }

    public static String btnDelete(String l) {
        return isVi(l) ? "XÓA" : "DELETE";
    }

    public static String btnImportMod(String l) {
        return isVi(l) ? "NHẬP MOD (.ZIP/.JSON)" : "IMPORT MOD (.ZIP/.JSON)";
    }

    public static String btnSyncLaunch(String l) {
        return isVi(l) ? "ĐỒNG BỘ & CHƠI" : "SYNC & LAUNCH DAY R";
    }

    public static String saveInfoNote(String l) {
        return isVi(l)
                ? "Trích xuất hoặc nạp save Day R offline (data_*.txt, profile.txt, setting.lua, config.cfg). Tương thích trực tiếp với zip trên PC %APPDATA%\\DayR\\Documents."
                : "Extract or load offline Day R saves (data_*.txt, profile.txt, setting.lua, config.cfg). Compatible directly with PC %APPDATA%\\DayR\\Documents zips.";
    }

    public static String savesEmpty(String l) {
        return isVi(l)
                ? "Chưa có bản lưu nào. Bấm LẤY SAVE TỪ DAY R để sao lưu từ máy, hoặc NHẬP SAVE (.ZIP) từ PC."
                : "No offline save snapshots stored yet. Tap EXTRACT FROM DAY R to back up your phone save, or IMPORT SAVE (.ZIP) from PC.";
    }

    public static String btnLoadSave(String l) {
        return isVi(l) ? "NẠP VÀO GAME" : "LOAD INTO GAME";
    }

    public static String btnExportSave(String l) {
        return isVi(l) ? "XUẤT .ZIP" : "EXPORT .ZIP";
    }

    public static String btnImportSave(String l) {
        return isVi(l) ? "NHẬP SAVE (.ZIP)" : "IMPORT SAVE (.ZIP)";
    }

    public static String btnExtractSave(String l) {
        return isVi(l) ? "LẤY SAVE TỪ DAY R" : "EXTRACT FROM DAY R";
    }

    public static String installIntroTitle(String l) {
        return isVi(l)
                ? "TẠO BẢN DAY R OFFLINE CHẠY SONG SONG (KHÔNG CẦN GỠ BẢN GỐC)"
                : "STANDALONE DAY R OFFLINE CLONER (SIDE-BY-SIDE, NO UNINSTALL)";
    }

    public static String installIntroBody(String l) {
        return isVi(l)
                ? "Sao chép từ Day R Play Store đang cài (hoặc file .xapk/.apk) sang gói riêng \"Day R Offline\" (com.gm_shaber.dayr.offline), tắt Google Play Games và chèn ModLoader v2. Bạn có thể giữ & chơi cả 2 bản trên cùng 1 điện thoại!"
                : "Clones your installed Play Store Day R (or .xapk/.apk) into a separate \"Day R Offline\" app (com.gm_shaber.dayr.offline) with GPGS disabled & ModLoader v2. Both apps install and run side-by-side on the same phone — no uninstall needed!";
    }

    public static String btnPatchInstalled(String l) {
        return isVi(l) ? "1-CHẠM TẠO BẢN DAY R OFFLINE ĐỘC LẬP" : "1-TAP BUILD STANDALONE DAY R OFFLINE";
    }

    public static String btnBuildFromFile(String l) {
        return isVi(l) ? "TẠO TỪ FILE .XAPK / .APK..." : "BUILD FROM .XAPK / .APK...";
    }

    public static String btnUninstallOfficial(String l) {
        return isVi(l) ? "1. GỠ BẢN PLAY STORE GỐC" : "1. UNINSTALL OFFICIAL DAY R";
    }

    public static String btnInstallOffline(String l) {
        return isVi(l) ? "CÀI / CẬP NHẬT DAY R OFFLINE APK" : "INSTALL / UPDATE DAY R OFFLINE APK";
    }

    public static String btnGoInstallTab(String l) {
        return isVi(l) ? "TẠO BẢN OFFLINE NGAY" : "BUILD STANDALONE APK";
    }

    public static String btnOpenInstallerSettings(String l) {
        return isVi(l) ? "CẤP QUYỀN CÀI APK" : "ALLOW UNKNOWN APPS";
    }

    public static String installBuiltNone(String l) {
        return isVi(l)
                ? "Chưa có APK Day R Offline trên máy. Bấm 1-CHẠM TẠO hoặc chọn file .XAPK/.APK bên dưới."
                : "No Standalone Day R Offline APK built yet. Tap 1-Tap Build or pick a .XAPK/.APK below.";
    }

    public static String installBuiltReady(String l, double mb, String shaShort) {
        return isVi(l)
                ? String.format(Locale.US, "APK Day R Offline sẵn sàng (%.1f MB, khóa %s...)", mb, shaShort)
                : String.format(Locale.US, "Day R Offline APK ready (%.1f MB, key %s...)", mb, shaShort);
    }

    public static String installStartingInstalled(String l) {
        return isVi(l) ? "Đang đọc các gói APK Day R đang cài..." : "Reading installed Day R APK splits...";
    }

    public static String installCopyingFile(String l) {
        return isVi(l) ? "Đang sao chép file .xapk / .apk đã chọn..." : "Copying selected .xapk / .apk file...";
    }

    public static String installDone(String l, String ver, int patched, double mb) {
        return isVi(l)
                ? String.format(Locale.US, "Xong! Đã tạo Day R Offline v%s độc lập (%d module, %.1f MB). Bấm CÀI / CẬP NHẬT bên dưới để cài song song với bản gốc!", ver, patched, mb)
                : String.format(Locale.US, "Done! Standalone Day R Offline v%s built (%d modules, %.1f MB). Tap INSTALL / UPDATE below — installs right alongside official Day R!", ver, patched, mb);
    }

    public static String installNeedSourceError(String l) {
        return isVi(l)
                ? "Chưa cài Day R từ Play Store trên máy (hoặc máy chặn đọc gói). Hãy dùng nút TẠO TỪ FILE .XAPK / .APK..."
                : "Official Day R is not installed on this phone (or split APKs are unreadable). Use BUILD FROM .XAPK / .APK... instead.";
    }

    public static String installNeedUninstallFirst(String l) {
        return installNeedSourceError(l);
    }

    public static String installUnknownSourcesPrompt(String l) {
        return isVi(l)
                ? "Hãy bật \"Cho phép từ nguồn này\" cho Day R Mod Loader rồi bấm lại nút Cài."
                : "Enable \"Allow from this source\" for Day R Mod Loader, then tap Install again.";
    }

    public static String dlgOk(String l) { return "OK"; }
    public static String dlgCancel(String l) { return isVi(l) ? "Hủy" : "Cancel"; }
    public static String dlgClose(String l) { return isVi(l) ? "Đóng" : "Close"; }
    public static String dlgDelete(String l) { return isVi(l) ? "Xóa" : "Delete"; }

    public static String dlgNotInstalledTitle(String l) {
        return isVi(l) ? "Chưa cài bản Offline Day R" : "Offline Base APK Not Installed";
    }

    public static String dlgNotInstalledMsg(String l) {
        return isVi(l)
                ? "Hãy mở tab CÀI BẢN OFFLINE để vá bản Play Store đang cài (hoặc từ file .xapk/.apk) trước."
                : "Open the INSTALL BASE tab first to patch your installed Play Store Day R (or pick a .xapk/.apk) into an Offline No-GPGS APK.";
    }

    public static String dlgBanRiskTitle(String l) {
        return isVi(l) ? "CẢNH BÁO KHÓA TÀI KHOẢN NGHIÊM TRỌNG" : "CRITICAL ACCOUNT BAN WARNING";
    }

    public static String dlgBanRiskMsg(String l, String ver) {
        return isVi(l)
                ? "Bản Day R (v" + ver + ") đang cài dùng chữ ký Play Store gốc.\n\nChèn mod hoặc sửa save khi Google Play Games / đồng bộ online còn hoạt động SẼ bị khóa tài khoản!\n\nHãy mở tab CÀI BẢN OFFLINE để tạo bản Offline No-GPGS."
                : "The installed Day R app (v" + ver + ") uses the official Play Store signature.\n\nInjecting mods or modified saves while Google Play Games / online authentication is active WILL get your account banned!\n\nOpen the INSTALL BASE tab to build & install the Offline No-GPGS APK.";
    }

    public static String dlgStaySafe(String l) {
        return isVi(l) ? "Đóng (Giữ an toàn)" : "Cancel (Stay Safe)";
    }

    public static String dlgLaunchModsMsg(String l, int activeMods) {
        return isVi(l)
                ? "Bạn sắp chèn " + activeMods + " mod vào Day R Offline.\n\nCẢNH BÁO: Không bao giờ khôi phục hay liên kết tài khoản Google Play Games vào bản đã mod, nếu không tài khoản SẼ bị khóa.\n\nTiếp tục mở Day R Offline với " + activeMods + " mod?"
                : "You are about to inject " + activeMods + " mod(s) into Offline Day R.\n\nWARNING: Never restore or link an online / Google Play Games account with modded builds, or your account WILL be banned.\n\nContinue offline with " + activeMods + " enabled mod(s)?";
    }

    public static String dlgConfirmLaunch(String l) {
        return isVi(l) ? "Xác nhận mở Offline" : "Confirm Offline Launch";
    }

    public static String dlgExtractTitle(String l) {
        return isVi(l) ? "Trích xuất Save Offline" : "Extract Offline Save";
    }

    public static String dlgExtractMsg(String l) {
        return isVi(l)
                ? "Day R sẽ mở nhanh để gửi file save trên máy (data_*.txt, profile.txt, setting.lua, config.cfg) vào Kho Mod Loader.\n\nTiếp tục?"
                : "Day R will launch briefly to send its local save files (data_*.txt, profile.txt, setting.lua, config.cfg) to the Mod Loader Vault.\n\nProceed?";
    }

    public static String dlgExtractConfirm(String l) {
        return isVi(l) ? "Mở & Trích xuất" : "Extract & Launch";
    }

    public static String dlgRestoreTitle(String l) {
        return isVi(l) ? "Nạp Save Offline vào Day R" : "Load Offline Save into Day R";
    }

    public static String dlgRestoreMsg(String l, String fileName, int fileCount) {
        return isVi(l)
                ? "Thao tác này sẽ ghi đè save offline hiện tại của Day R bằng:\n" + fileName + " (" + fileCount + " file)\n\nSave hiện tại trên máy sẽ được tự động sao lưu trước khi thay thế.\n\nCẢNH BÁO BAN: Không bao giờ nạp save offline/mod lên tài khoản Play Games online.\n\nTiếp tục?"
                : "This will overwrite Day R's active offline save with:\n" + fileName + " (" + fileCount + " file(s))\n\nYour current Day R save will be automatically backed up to the vault first before replacement.\n\nACCOUNT BAN WARNING: Never restore offline/modded saves onto a Play Games online account.\n\nContinue?";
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
                ? "Chưa nhận được báo cáo từ Day R.\n\nHãy vuốt tắt hoàn toàn Day R khỏi Đa nhiệm rồi bấm ĐỒNG BỘ & CHƠI."
                : "No diagnostic report received from Day R yet.\n\nMake sure Day R is fully closed (swipe away from Recents), then tap SYNC & LAUNCH DAY R.";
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
                ? "Cập nhật Day R Mod Manager v" + latestVer
                : "Update Day R Mod Manager v" + latestVer;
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
                    ? "Bản phát hành chưa đính kèm DayRModManager.apk — hãy mở trang GitHub Releases."
                    : "DayRModManager.apk is not attached to this release — open GitHub Releases to download.");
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
                ? "Đang tải DayRModManager v" + version + "..."
                : "Downloading DayRModManager v" + version + "...";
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
                ? "Đang tải danh sách mod từ GitHub (vinhelysia/dayr-mod-loader)..."
                : "Fetching mods from GitHub (vinhelysia/dayr-mod-loader)...";
    }

    public static String modsGitHubOffline(String l, String reason) {
        return isVi(l)
                ? "Không kết nối được GitHub (" + reason + "). Các mod đã cài trên máy vẫn hoạt động bình thường."
                : "GitHub unreachable (" + reason + "). Local installed mods still work offline.";
    }

    public static String modsGitHubEmpty(String l) {
        return isVi(l)
                ? "Chưa tìm thấy mod nào trong thư mục mods/ trên GitHub."
                : "No published mods found under mods/ on GitHub yet.";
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
                ? "Đã cài " + modName + "! Nhấn ĐỒNG BỘ & MỞ DAY R để nạp vào game."
                : "Installed " + modName + "! Tap SYNC & LAUNCH DAY R to load it in-game.";
    }

    public static String modsDepsLine(String l, String deps) {
        return isVi(l) ? "Phụ thuộc: " + deps : "Requires: " + deps;
    }
}

package com.rebase.dayrmodloader;

import android.content.Context;
import android.content.SharedPreferences;

import java.util.Locale;

public final class Strings {
    public static final String LANG_EN = "en";
    public static final String LANG_VI = "vi";
    private static final String PREFS = "dayr_ui_prefs";
    private static final String KEY_LANG = "ui_lang";

    private Strings() {}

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
                ? "BẢN OFFLINE NO-GPGS SẴN SÀNG (v" + ver + ")"
                : "OFFLINE NO-GPGS BASE APK READY (v" + ver + ")";
    }

    public static String targetOfflineDetail(String l) {
        return isVi(l)
                ? "Google Play Games đã tắt. Save local trên máy hoàn toàn an toàn."
                : "Signed Offline Mod build (GPGS disabled). Local saves are safe.";
    }

    public static String targetOfficialRisk(String l, String ver) {
        return isVi(l)
                ? "PHÁT HIỆN BẢN PLAY STORE / GPGS (NGUY CƠ BAN!)"
                : "OFFICIAL PLAY STORE / GPGS APK DETECTED (BAN RISK!)";
    }

    public static String targetOfficialDetail(String l, String ver) {
        return isVi(l)
                ? "Bản v" + ver + " đang cài là bản Play Store gốc. Vào tab CÀI BẢN OFFLINE để tạo & cài bản Offline 1 chạm trước!"
                : "Installed v" + ver + " uses Google Play Games auth. Open the INSTALL BASE tab to build & install the Offline No-GPGS APK in 1 tap.";
    }

    public static String targetNotInstalled(String l) {
        return isVi(l) ? "CHƯA CÀI DAY R" : "DAY R NOT INSTALLED";
    }

    public static String targetNotInstalledDetail(String l) {
        return isVi(l)
                ? "Cài Day R từ Play Store hoặc chọn file .xapk/.apk trong tab CÀI BẢN OFFLINE."
                : "Install Day R from Play Store (then patch in 1 tap), or pick a .xapk/.apk inside INSTALL BASE.";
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
                ? "TẠO BẢN OFFLINE NO-GPGS NGAY TRÊN ĐIỆN THOẠI (KHÔNG CẦN PC)"
                : "ON-DEVICE OFFLINE NO-GPGS BUILDER (NO PC REQUIRED)";
    }

    public static String installIntroBody(String l) {
        return isVi(l)
                ? "Tự động đọc Day R đang cài từ Play Store (hoặc file .xapk/.apk trên máy), tắt Google Play Games, chèn ModLoader v2 và ký APK ngay trên điện thoại. Chỉ cần làm 1 lần mỗi khi game có bản cập nhật mới — giữ nguyên save bằng cùng 1 chữ ký trên máy."
                : "Reads Play Store Day R directly off your phone (or any .xapk/.apk file), disables Google Play Games auth, injects ModLoader v2, and signs an installable Offline Base APK right on-device. Same local keystore keeps your saves across updates.";
    }

    public static String btnPatchInstalled(String l) {
        return isVi(l) ? "1-CHẠM VÁ DAY R ĐANG CÀI" : "1-TAP PATCH INSTALLED DAY R";
    }

    public static String btnBuildFromFile(String l) {
        return isVi(l) ? "CHỌN FILE .XAPK / .APK..." : "BUILD FROM .XAPK / .APK...";
    }

    public static String btnUninstallOfficial(String l) {
        return isVi(l) ? "1. GỠ BẢN PLAY STORE GỐC" : "1. UNINSTALL OFFICIAL DAY R";
    }

    public static String btnInstallOffline(String l) {
        return isVi(l) ? "2. CÀI BẢN OFFLINE ĐÃ VÁ" : "2. INSTALL OFFLINE DAY R APK";
    }

    public static String btnGoInstallTab(String l) {
        return isVi(l) ? "TẠO BẢN OFFLINE NGAY" : "BUILD OFFLINE APK";
    }

    public static String btnOpenInstallerSettings(String l) {
        return isVi(l) ? "CẤP QUYỀN CÀI APK" : "ALLOW UNKNOWN APPS";
    }

    public static String installBuiltNone(String l) {
        return isVi(l)
                ? "Chưa có APK Offline trên máy. Chọn 1-CHẠM VÁ hoặc CHỌN FILE .XAPK/.APK bên dưới."
                : "No Offline Base APK built on device yet. Use 1-Tap Patch or Build from .XAPK/.APK below.";
    }

    public static String installBuiltReady(String l, double mb, String shaShort) {
        return isVi(l)
                ? String.format(Locale.US, "APK Offline đã sẵn sàng trên máy (%.1f MB, khóa %s...)", mb, shaShort)
                : String.format(Locale.US, "Offline APK ready on device (%.1f MB, key %s...)", mb, shaShort);
    }

    public static String installStartingInstalled(String l) {
        return isVi(l) ? "Đang đọc các gói APK Day R đang cài..." : "Reading installed Day R APK splits...";
    }

    public static String installCopyingFile(String l) {
        return isVi(l) ? "Đang sao chép file .xapk / .apk đã chọn..." : "Copying selected .xapk / .apk file...";
    }

    public static String installDone(String l, String ver, int patched, double mb) {
        return isVi(l)
                ? String.format(Locale.US, "Hoàn tất! Bản Offline Day R v%s (%d module đã vá, %.1f MB). Tiếp theo: bấm bước 1 để gỡ bản gốc rồi bước 2 để cài.", ver, patched, mb)
                : String.format(Locale.US, "Done! Offline Day R v%s built (%d modules patched, %.1f MB). Next: tap step 1 to uninstall official Day R, then step 2 to install.", ver, patched, mb);
    }

    public static String installNeedSourceError(String l) {
        return isVi(l)
                ? "Chưa cài Day R từ Play Store trên máy (hoặc máy chặn đọc gói cài). Hãy dùng nút CHỌN FILE .XAPK / .APK..."
                : "Day R is not currently installed on this phone (or split APKs are unreadable). Use BUILD FROM .XAPK / .APK... instead.";
    }

    public static String installNeedUninstallFirst(String l) {
        return isVi(l)
                ? "Bản Day R Play Store gốc vẫn đang cài với chữ ký khác. Hãy bấm \"1. GỠ BẢN PLAY STORE GỐC\" trước khi cài bản Offline!"
                : "Official Play Store Day R is still installed with a different signature. Tap \"1. UNINSTALL OFFICIAL DAY R\" first!";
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
}

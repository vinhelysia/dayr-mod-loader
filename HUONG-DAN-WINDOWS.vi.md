# Hướng dẫn cài đặt Geiger Mod Loader + Geiger Launcher trên Windows

> File này chia thành 5 tin nhắn Discord cho cộng đồng **Geiger Modding**, mỗi phần dưới 2000 ký tự.
> Cách dùng: copy từ tiêu đề của phần cần gửi đến trước dòng `---` tiếp theo.

---

## 1/5 - Giới thiệu và tải về

# GEIGER MOD LOADER - WINDOWS LAUNCHER (FORGE CORE V4.0)
**Hướng dẫn cài đặt | gói game hỗ trợ 1.920.1.2+**

**LƯU Ý QUAN TRỌNG**
Sản phẩm này **MIỄN PHÍ 100% CHO CỘNG ĐỒNG** (VinhElysia / Geiger Modding, giấy phép phi thương mại — nghiêm cấm mua bán). Nếu ai thu tiền bán cho bạn thì bạn đã bị lừa đảo!
Chỉ dùng mod/save với hồ sơ offline. Không đăng nhập Google Play Games hoặc dùng save online trong bản mod - có thể bị khóa tài khoản.
Bản offline chạy song song và không ảnh hưởng tới app Play Store chính thức.

**Tải về (chỉ tải từ GitHub chính thức):**
https://github.com/vinhelysia/geiger-mod-loader/releases
- `Geiger-Launcher.exe` -> Geiger Launcher (Windows)
- `GeigerModManager.apk` -> Geiger Mod Loader (Android)

**Bộ này có gì?**
- Forge Core v4.0: mod `.zip`/`.json`, phụ thuộc phiên bản, Kho Mod trực tuyến, Cập nhật tất cả 1 chạm.
- Geiger Launcher (Windows): tự tải Solar2D, vá runtime, quản lý mod + save.
- Geiger Mod Loader (Android): tạo app Geiger Offline riêng, đồng bộ mod, kho save.

**TÓM TẮT NHANH**
- Tải EXE -> chọn `.xapk/.apk` -> bấm CÀI & CHƠI.
- Cần file game `.xapk/.apk` (ưu tiên 1.920.1.2). Không cần root.

---

## 2/5 - Cài đặt trên Windows

**Yêu cầu:** Windows 10/11 64-bit (khuyến nghị), dung lượng trống vài GB, có mạng ở lần cài đầu, file game `.xapk` hoặc `.apk` (ưu tiên 1.920.1.2).

**1. Đặt launcher**
- Tải `Geiger-Launcher.exe` từ Releases.
- Bỏ vào thư mục riêng, ví dụ `D:\Geiger\` - nên tránh `Program Files` nếu không có quyền ghi.
- Nếu SmartScreen chặn: More info -> Run anyway (Thông tin thêm -> Vẫn chạy). File hiện chưa ký số.

**2. Chọn game**
- Mở `Geiger-Launcher.exe`.
- Tab TRÒ CHƠI -> Chọn .xapk / .apk, hoặc kéo-thả file game vào cửa sổ.
- Chưa có file? Bấm **Tải .xapk (Uptodown)** ([link Uptodown](https://day-r.en.uptodown.com/android)) hoặc **APKPure** ([link APKPure](https://apkpure.com/day-r-survival-last-survivor/com.gm_shaber.dayr)) để tải gói game miễn phí chính thức.

**3. Cài và chơi**
- Bấm CÀI & CHƠI.
- Launcher tự tải Solar2D portable, giải nén game vào `pc-runtime`, vá `resource.car` rồi mở game.
- Lần sau: mở launcher -> CHƠI NGAY.

**4. Đổi ngôn ngữ**
- Bấm EN | VI trên thanh tiêu đề.

**Lưu ý**
- Không di chuyển/xóa `pc-runtime`, `solar2d-runtime`, `launcher_config.json` sau khi cài. Nếu di chuyển cả thư mục, vào CÀI ĐẶT chỉnh lại đường dẫn.
- Tab BẢN VÁ (PATCHES) - Caps, Premium, BelAZ... là tùy chọn, không bắt buộc để chơi.
- Nếu antivirus chặn: thêm ngoại lệ cho thư mục launcher.

---

## 3/5 - Cài mod trên Windows

**Định dạng:** `.zip` hoặc `.json`, tương thích ModLoader v2/v3.
ZIP hợp lệ có `mod.json` + `init.lua` ở gốc, hoặc nằm trong một thư mục cấp đầu.

**Các bước**
1. Thoát game.
2. Tab MOD -> Nhập Mod (.zip / .json) -> chọn file.
3. Tick/bỏ tick cạnh từng mod để bật/tắt.
4. Bấm CHƠI NGAY.

**Cách khác**
- Chép mod thủ công vào `pc-runtime/Resources/mods/` -> bấm Làm mới Index.
- Bấm Mở thư mục Mods để mở nhanh thư mục.

**Nguồn mod**
- Tab MOD -> Kho GitHub (EN: GitHub Catalog) để tải mod có sẵn.
- Hoặc dùng mod trong repo: thư mục `mods/` (các file `.zip`).
- Chỉ dùng mod tương thích phiên bản game; mod lỗi thời có thể không load.

**Nếu mod không hiện**
- Kiểm tra mod đã bật và đúng phiên bản.
- Bấm Làm mới Index.
- Xem log trong tab TRÒ CHƠI.

---

## 4/5 - Save trên Windows và chuyển sang Android

**Nguyên tắc:** thoát game trước khi nhập/nạp save; giữ bản ZIP gốc; bật đúng mod mà save cần trước khi load.

**Vị trí save Windows**
Launcher tự tìm thư mục save Windows cục bộ và backup save hiện có vào `save-backups/` trước khi nhập.

**Windows -> Android**
1. Windows: tab TRÒ CHƠI -> Xuất Save (.zip).
2. Chép ZIP sang điện thoại.
3. Android: tab LƯU GAME -> NHẬP SAVE (.ZIP) -> chọn file.
4. Ở mục vừa nhập -> NẠP VÀO GAME -> Sao lưu & Nạp Save.

**Android -> Windows**
1. Android: tab LƯU GAME -> Sao lưu hiện tại -> Mở & Trích xuất.
2. Quay lại app -> XUẤT .ZIP -> chép ZIP sang PC.
3. Windows: tab TRÒ CHƠI -> Nhập Save (.zip) -> CHƠI NGAY.

**Lưu ý**
- Save online / save có GPGS không dùng được với bản mod.
- Save cũ chưa ghi danh sách mod: bật đúng mod trước khi load.
- Nếu thiếu mod, app sẽ cảnh báo - đừng bỏ qua.

---

## 5/5 - Cập nhật, xử lý sự cố, FAQ

**Cập nhật launcher**
- Launcher tự kiểm tra GitHub Releases.
- Hoặc CÀI ĐẶT -> Kiểm tra bản mới.

**Cập nhật game**
1. Xuất save ZIP.
2. Thoát game.
3. Tab TRÒ CHƠI -> Kiểm tra cập nhật.
4. Có bản mới -> Chọn .xapk/.apk mới & Cập nhật.

**Xử lý sự cố**
- Thiếu Solar2D -> CÀI ĐẶT -> Tải Solar2D Portable.
- Đổi file game -> TRÒ CHƠI -> Cập nhật / Kiểm tra.
- Mod không hiện -> kiểm tra đã bật, đúng phiên bản; Làm mới Index; xem log tab TRÒ CHƠI.
- Crash -> Mở Crash Log trong phần diagnostics.
- Antivirus chặn -> thêm ngoại lệ cho thư mục launcher.

**FAQ**
- Có cần root không? Không.
- Có phải gỡ app Play Store không? Không. Bản offline không ghi đè app chính thức.
- Có chơi online / GPGS được không? Không nên. Chỉ dùng hồ sơ offline.
- Dùng save cũ được không? Được, qua ZIP, nhưng phải là save offline và bật đúng mod.
- UI ghi "ModLoader V2" nhưng giới thiệu v3.2? Nhãn UI cũ; engine thực tế là v3.2 (theo README/code).

**Checklist**
- [ ] Đã cài đúng Geiger-Launcher.exe
- [ ] Đã có file game .xapk/.apk
- [ ] Đã bật đúng mod
- [ ] Đã Làm mới Index
- [ ] Đã thoát game trước khi đổi mod/save
- [ ] Không đăng nhập GPGS / tài khoản online

**Link**
- Releases: https://github.com/vinhelysia/geiger-mod-loader/releases
- Repo: https://github.com/vinhelysia/geiger-mod-loader

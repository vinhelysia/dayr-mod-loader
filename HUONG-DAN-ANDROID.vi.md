# Hướng dẫn cài đặt Day R Mod Loader + Launcher trên Android

> File này chia thành 5 tin nhắn Discord, mỗi phần dưới 2000 ký tự.
> Cách dùng: copy từ tiêu đề của phần cần gửi đến trước dòng `---` tiếp theo.

---

## 1/5 - Giới thiệu và tải về

# DAY R SURVIVAL - MOD LOADER + LAUNCHER (ANDROID)
**Hướng dẫn cài đặt | game 1.920.1.2**

**LƯU Ý QUAN TRỌNG**
Sản phẩm này **MIỄN PHÍ 100% CHO CỘNG ĐỒNG** (tác giả VinhElysia, giấy phép phi thương mại — nghiêm cấm mua bán). Nếu ai thu tiền bán cho bạn thì bạn đã bị lừa đảo!
Chỉ dùng mod/save với hồ sơ offline. Không đăng nhập Google Play Games hoặc dùng save online trong bản mod - có thể bị khóa tài khoản.
Bản mod chạy song song với Day R chính thức, không ghi đè app Play Store.

**Tải về (chỉ tải từ GitHub chính thức):**
https://github.com/vinhelysia/dayr-mod-loader/releases
- `DayRModManager.apk` -> Android
- `DayR-Launcher.exe` -> Windows (nếu cần)

**Bộ này có gì?**
- ModLoader v3.2: mod `.zip`/`.json`, phụ thuộc phiên bản, GitHub Mod Browser, Sandbox Map.
- Mod Manager Android: tạo Day R Offline riêng, sync mod, kho save.
- Launcher Windows: tự tải Solar2D, vá game, quản lý mod + save.

**TÓM TẮT NHANH**
- Cài APK -> tab CÀI BẢN OFFLINE -> tạo bản Offline -> cài -> tab MOD -> ĐỒNG BỘ & CHƠI.
- Cần file game `.xapk/.apk` (ưu tiên 1.920.1.2) hoặc bản Day R đã cài từ Play Store. Không cần root.

---

## 2/5 - Cài đặt trên Android

**Yêu cầu:** Android 8.0+, vài GB trống, cho phép cài app ngoài store, không cần root.

**1. Cài Mod Manager**
- Tải `DayRModManager.apk` từ Releases.
- Mở file -> nếu bị chặn: Cài đặt -> Cho phép từ nguồn này -> quay lại -> Cài đặt.
- Play Protect có thể cảnh báo app ngoài store; chỉ tiếp tục nếu tải từ GitHub chính thức.
- Mở app Day R Mod Loader; bấm EN | vi để đổi tiếng Việt.

**2. Tạo bản Day R Offline**
- Tab CÀI BẢN OFFLINE.
- Máy đã có Day R từ Play Store -> bấm 1-CHẠM TẠO BẢN DAY R OFFLINE ĐỘC LẬP.
- Không đọc được app đã cài -> bấm TẠO TỪ FILE .XAPK / .APK... rồi chọn file game.
- Bản Offline có package riêng `com.gm_shaber.dayr.offline`, chạy song song, không cần gỡ bản Play Store.

**3. Cài bản Offline**
- Bấm CÀI / CẬP NHẬT DAY R OFFLINE APK.
- Nếu Android hỏi quyền: bật Cho phép từ nguồn này cho Mod Loader -> quay lại -> bấm cài lần nữa.
- Không xóa dữ liệu app Mod Loader - app dùng lại khóa ký khi cập nhật.

**4. Chơi**
- Tab MOD -> ĐỒNG BỘ & CHƠI.
- Vuốt đóng Day R Offline khỏi Recents trước khi sync nếu game đang mở.

**Tùy chọn:** muốn build APK ngay trên PC? Dùng tab ANDROID của launcher Windows, bật ModLoader + tắt GPGS, bấm XUẤT APK ANDROID, rồi chép APK sang điện thoại. Giữ `mod_signing.p12` để cập nhật đè.

---

## 3/5 - Cài mod trên Android

**Định dạng:** `.zip` hoặc `.json`, tương thích ModLoader v2/v3.
ZIP hợp lệ có `mod.json` + `init.lua` ở gốc, hoặc nằm trong một thư mục cấp đầu.

**Các bước**
1. Vuốt đóng Day R Offline khỏi Recents.
2. Tab MOD -> NHẬP MOD (.ZIP/.JSON) -> chọn file.
3. Bật/tắt từng mod.
4. ĐỒNG BỘ & CHƠI -> xác nhận cảnh báo.

**Nguồn mod**
- Dùng mod trong repo: thư mục `mods/` (các file `.zip`).
- Hoặc tải mod từ GitHub Mod Browser trên launcher Windows rồi chép sang điện thoại.
- Chỉ dùng mod tương thích phiên bản game; mod lỗi thời có thể không load.

**Nếu mod không hiện**
- Bấm XEM LOG sau khi sync.
- Kiểm tra mod đã bật và đúng phiên bản.
- Tắt game hẳn rồi sync lại.

---

## 4/5 - Save trên Android và chuyển sang Windows

**Nguyên tắc:** thoát game trước khi nhập/nạp save; giữ bản ZIP gốc; bật đúng mod mà save cần trước khi load.

**Vị trí save**
- Android lưu trong kho của Mod Manager (tab LƯU GAME).
- Save PC nằm ở `%APPDATA%\DayR\Documents`.

**Android -> Windows**
1. Android: tab LƯU GAME -> LẤY SAVE TỪ DAY R -> Mở & Trích xuất.
2. Quay lại app -> XUẤT .ZIP -> chép ZIP sang PC.
3. Windows: tab TRÒ CHƠI -> Nhập Save (.zip) -> CHƠI NGAY.

**Windows -> Android**
1. Windows: tab TRÒ CHƠI -> Xuất Save (.zip).
2. Chép ZIP sang điện thoại.
3. Android: tab LƯU GAME -> NHẬP SAVE (.ZIP) -> chọn file.
4. Ở mục vừa nhập -> NẠP VÀO GAME -> Sao lưu & Nạp Save.

**Lưu ý**
- Save online / save có GPGS không dùng được với bản mod.
- Save cũ chưa ghi danh sách mod: bật đúng mod trước khi load.
- Nếu thiếu mod, app sẽ cảnh báo - đừng bỏ qua.

---

## 5/5 - Cập nhật, xử lý sự cố, FAQ

**Cập nhật bản Offline**
1. Xuất save ZIP.
2. Tab CÀI BẢN OFFLINE -> tạo lại từ gói game mới.
3. Bấm CÀI / CẬP NHẬT DAY R OFFLINE APK.
4. Giữ nguyên dữ liệu Mod Loader để dùng lại khóa ký.

**Cập nhật Mod Manager**
- App tự kiểm tra GitHub Releases, hoặc bấm nút tải trên thanh tiêu đề.

**Xử lý sự cố**
- Không đọc được game đã cài -> TẠO TỪ FILE .XAPK / .APK...
- Cài APK bị chặn -> bật Cho phép từ nguồn này.
- Chỉ có Day R Premium (Pairip) -> 1-chạm không chạy: bật Mở khóa Premium (Basic + Extra), dùng file Day R miễn phí (`com.gm_shaber.dayr`) để build; giữ bản Premium gốc.
- Mod không hiện -> XEM LOG, tắt game hẳn rồi sync lại.
- Hết dung lượng -> giải phóng vài GB rồi build lại.

**FAQ**
- Có cần root không? Không.
- Có phải gỡ Day R Play Store không? Không. Bản Offline là app riêng, chạy song song.
- Có chơi online / GPGS được không? Không nên. Chỉ dùng hồ sơ offline.
- Dùng save cũ được không? Được, qua ZIP, nhưng phải là save offline và bật đúng mod.
- Có cần PC để cài Android không? Không. Mod Manager chạy độc lập trên điện thoại.
- UI ghi "ModLoader V2" nhưng giới thiệu v3.2? Nhãn UI cũ; engine thực tế là v3.2 (theo README/code).

**Checklist**
- [ ] Đã cài đúng DayRModManager.apk
- [ ] Đã tạo bản Day R Offline
- [ ] Đã cài / cập nhật APK Offline
- [ ] Đã bật đúng mod
- [ ] Đã ĐỒNG BỘ & CHƠI
- [ ] Không đăng nhập GPGS / tài khoản online

**Link**
- Releases: https://github.com/vinhelysia/dayr-mod-loader/releases
- Repo: https://github.com/vinhelysia/dayr-mod-loader

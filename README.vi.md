# Geiger Mod Loader (Phiên bản Cộng đồng)

[English](README.md) · **Tiếng Việt**

**Geiger Mod Loader** (`Geiger Launcher` trên Windows và `Geiger Mod Loader` / `Geiger Offline` trên Android) là công cụ nạp mod ngoại tuyến do cộng đồng **Geiger Modding** phát triển (**Forge Core v4.0**), hỗ trợ phụ thuộc mod theo phiên bản, kho tải mod trực tuyến, nút **Cập nhật tất cả** 1 chạm và trao đổi save `.zip` giữa PC và điện thoại.

Dự án hỗ trợ gói cài đặt game gốc phiên bản `1.920.1.2+` do bạn tự cung cấp.

> Chỉ dùng mod và bản lưu đã nhập với hồ sơ chơi ngoại tuyến (`Geiger Offline` trên Android / `pc-runtime` trên Windows). Giữ nguyên tài khoản trực tuyến và Google Play Games trong ứng dụng chính thức.

> **Miễn phí 100% & Mở cho Cộng đồng (Geiger Modding · Phi thương mại):** Sản phẩm này cùng toàn bộ mod chính thức của VinhElysia được phát hành **hoàn toàn miễn phí** tại [github.com/vinhelysia/geiger-mod-loader](https://github.com/vinhelysia/geiger-mod-loader) và **nghiêm cấm mua bán**. **Nếu bạn phải trả tiền để mua, bạn đã bị lừa đảo.**

### Nguồn tải gói game gốc miễn phí (`com.gm_shaber.dayr`, `1.920.1.2+`)
- **Uptodown (Khuyên dùng — tải trực tiếp `.xapk`, không cần VPN, có kho bản cũ):** [day-r.en.uptodown.com/android](https://day-r.en.uptodown.com/android) ([kho phiên bản](https://day-r.en.uptodown.com/android/versions))
- **APKPure (`.xapk` bản miễn phí):** [apkpure.com (`com.gm_shaber.dayr`)](https://apkpure.com/day-r-survival-last-survivor/com.gm_shaber.dayr)
- **Google Play Store (Vùng US / Quốc tế):** [play.google.com (`com.gm_shaber.dayr`)](https://play.google.com/store/apps/details?id=com.gm_shaber.dayr&gl=US)

> Cần bản hướng dẫn chia sẵn cho Discord? Xem [Windows](HUONG-DAN-WINDOWS.vi.md) và [Android](HUONG-DAN-ANDROID.vi.md).

## Cài đặt trên Windows (Geiger Launcher)

1. Tải [`DayR-Launcher.exe` từ trang Releases](https://github.com/vinhelysia/geiger-mod-loader/releases). Đặt tệp vào thư mục mà bạn có quyền ghi.
2. Mở **Geiger Launcher**. Trong tab **CHƠI NGAY**, bấm **Chọn file .xapk / .apk** hoặc kéo thả gói game vào cửa sổ launcher.
3. Bấm **CÀI & CHƠI**. Launcher tự tải Solar2D nếu cần, chuẩn bị `pc-runtime` và mở game. Những lần sau chỉ cần mở **Geiger Launcher** và bấm **CHƠI NGAY**.

Bấm **EN | VI** trên thanh tiêu đề để đổi ngôn ngữ. Trên macOS và Linux cần cài riêng Solar2D.

## Cài đặt trên Android (Geiger Mod Loader)

Yêu cầu Android 8.0 trở lên. Giữ nguyên ứng dụng Play Store nếu đã cài — **Geiger Offline** chạy song song như một ứng dụng độc lập.

1. Tải và cài [`DayRModManager.apk` từ trang Releases](https://github.com/vinhelysia/geiger-mod-loader/releases), rồi mở **Geiger Mod Loader**.
2. Mở phần thiết lập cài đặt trên tab **CHƠI NGAY**. Nếu đã cài game từ Google Play, bấm **Tạo nhanh từ game đang cài**; hoặc bấm **Chọn file .xapk / .apk...** từ máy.
3. Khi build xong, bấm **CÀI ĐẶT / CẬP NHẬT GEIGER OFFLINE** (nếu Android hỏi quyền, bật **Cho phép từ nguồn này** cho **Geiger Mod Loader**).
4. Bấm **CHƠI GEIGER OFFLINE**. Lặp lại mỗi khi bạn bật/tắt hoặc cập nhật mod.

## Cài hoặc cập nhật mod

Mở tab **TẢI MOD** (**Browse Catalog**) để tải các gói mod `.zip` trực tiếp hoặc bấm **Cập nhật tất cả** (`Update All`) ở tab **MOD CỦA TÔI / KHO MOD** để cập nhật toàn bộ mod đã cài chỉ với một chạm.

| Nền tảng | Cách thực hiện |
| --- | --- |
| Windows | Thoát game. Trong **KHO MOD**, dùng **Thêm Mod (.zip / .json)** hoặc **Tải Mod Online**, gạt bật/tắt, bấm **Cập nhật tất cả** khi có bản mới, rồi bấm **CHƠI NGAY**. |
| Android | Đóng **Geiger Offline** khỏi Đa nhiệm. Trong **MOD CỦA TÔI**, thêm hoặc tải mod, bấm **Cập nhật tất cả** khi có bản mới, rồi bấm **CHƠI NGAY**. |

Trên Windows, nút **Mở thư mục Mod** mở `pc-runtime/Resources/mods/`. Nếu chép mod thủ công, hãy bấm **Làm mới** trước khi vào game.

## Sao lưu hoặc chuyển bản lưu ngoại tuyến

Thoát game trước khi nhập/nạp save; hệ thống tự sao lưu bản hiện tại trước khi ghi đè. Save PC nằm ở `%APPDATA%\DayR\Documents`.

### Từ Windows sang Android

1. Trong **Geiger Launcher -> LƯU GAME**, bấm **Xuất Save (.zip)**.
2. Chép tệp ZIP sang điện thoại, vào **Geiger Mod Loader -> LƯU GAME -> Nhập .zip**.
3. Chọn bản lưu -> **Nạp vào Game -> Sao lưu & Nạp Save** để mở **Geiger Offline** kèm bản lưu.

### Từ Android sang Windows

1. Trong **Geiger Mod Loader -> LƯU GAME**, bấm **Sao lưu hiện tại -> Mở & Trích xuất**.
2. Bấm **Xuất .zip** ở bản lưu vừa trích rồi chép sang PC.
3. Trong **Geiger Launcher -> LƯU GAME**, bấm **Nhập Save (.zip)** rồi bấm **CHƠI NGAY**.

## Cập nhật và xử lý lỗi

- **Cập nhật app.** Cả hai ứng dụng tự kiểm tra bản mới từ GitHub Releases (hoặc vào **CÀI ĐẶT -> Kiểm tra bản mới** trên PC / nút **UPDATE** trên Android).
- **Mod không hiện.** Kiểm tra công tắc mod đã bật và xem **Nhật ký** (**Logs**) để kiểm tra kết quả nạp Forge Core v4.0.

## Tự biên dịch từ mã nguồn

Để biên dịch launcher và CLI cho Windows, cài Rust và Cargo rồi chạy lệnh sau từ thư mục gốc của kho mã nguồn:

```powershell
cargo build --locked --release --manifest-path dayr-launcher/Cargo.toml
```

Hai tệp `DayR-Launcher.exe` và `dayr-cli.exe` nằm trong `dayr-launcher/target/release/`. Chạy `dayr-cli --help` để xem các lệnh có sẵn.

Để tạo bản Android của trình quản lý mod dùng thử trên máy, cài JDK 17 và Android SDK Platform 34. Đặt `JAVA_HOME` trỏ đến thư mục JDK và `ANDROID_HOME` trỏ đến thư mục SDK, rồi chạy Gradle wrapper từ thư mục gốc của kho mã nguồn:

```powershell
cd android-mod-manager
.\gradlew.bat assembleDebug
```

Tính từ thư mục gốc của kho mã nguồn, tệp APK nằm ở `android-mod-manager/app/build/outputs/apk/debug/app-debug.apk`. Android yêu cầu dùng cùng khóa ký để cập nhật đè lên ứng dụng đã cài.

## Giấy phép

Phân phối theo giấy phép **[PolyForm Noncommercial License 1.0.0](LICENSE)** (`PolyForm-Noncommercial-1.0.0`) — xem thêm [NOTICE](NOTICE).

```text
Required Notice: Copyright (c) 2026 VinhElysia (https://github.com/vinhelysia/geiger-mod-loader).
Licensed under the PolyForm Noncommercial License 1.0.0 — 100% FREE for personal and community noncommercial use;
commercial sale, paid VIP/Discord/Telegram/Zalo/Patreon access, paywalls, and monetized download links are strictly prohibited.
```

- **Được phép (Cộng đồng & Phi thương mại):** Sử dụng miễn phí để chơi, xem và học mã nguồn, chỉnh sửa, tự tạo mod hoặc bản dịch riêng và chia sẻ lại hoàn toàn miễn phí cho cộng đồng (giữ nguyên tệp `LICENSE` và dòng `Required Notice:`).
- **Nghiêm cấm (Thương mại hóa & Trục lợi):** Bán phần mềm/mod/bộ cài, thu phí cài đặt hoặc mở khóa, khóa sau nhóm VIP trả phí (Patreon/Discord/Telegram/Zalo trả phí), gộp vào gói mod thu tiền hoặc gắn link rút gọn kiếm tiền.

# Day R Mod Loader

[English](README.md) · **Tiếng Việt**

Chơi **Day R Survival** trên Windows hoặc tạo ứng dụng **Day R Offline** riêng trên Android. Cả hai dùng **ModLoader v3.2** (hỗ trợ phụ thuộc theo phiên bản, trình duyệt mod GitHub tích hợp và chế độ Sandbox Map) và có thể chuyển bản lưu cục bộ qua tệp ZIP.

Dùng bản Day R đã cài hoặc gói cài đặt bạn có sẵn. Dự án hỗ trợ phiên bản game `1.920.1.2`. Nên dùng phiên bản này khi cài theo hướng dẫn.

> Chỉ dùng mod và bản lưu đã nhập với hồ sơ chơi ngoại tuyến. Hãy tiếp tục dùng tài khoản Day R trực tuyến và Google Play Games trong ứng dụng chính thức.

> **Miễn phí 100% & Mở cho Cộng đồng (Phi thương mại):** Sản phẩm này cùng toàn bộ mod chính thức của VinhElysia được phát hành **hoàn toàn miễn phí** tại [github.com/vinhelysia/dayr-mod-loader](https://github.com/vinhelysia/dayr-mod-loader) và **nghiêm cấm mua bán**. **Nếu bạn phải trả tiền để mua, bạn đã bị lừa đảo.**

> Cần bản hướng dẫn chia sẵn cho Discord? Xem [Windows](HUONG-DAN-WINDOWS.vi.md) và [Android](HUONG-DAN-ANDROID.vi.md).

## Cài đặt trên Windows

1. Tải [`DayR-Launcher.exe` từ trang Releases](https://github.com/vinhelysia/dayr-mod-loader/releases). Đặt tệp vào thư mục mà bạn có quyền ghi.
2. Mở launcher. Trong tab **TRÒ CHƠI**, bấm **Chọn .xapk / .apk** hoặc kéo thả gói cài đặt Day R vào cửa sổ launcher.
3. Bấm **CÀI & CHƠI**. Launcher sẽ tải Solar2D nếu cần, chuẩn bị thư mục `pc-runtime` và mở game. Những lần sau, mở launcher rồi bấm **CHƠI NGAY**.

Nếu launcher đang dùng tiếng Anh, bấm **EN | VI** để chuyển sang tiếng Việt. Tính năng cài đặt tự động dành cho Windows. Trên macOS và Linux, bạn cần tự cài Solar2D để dùng launcher.

## Cài đặt trên Android

Trình quản lý mod yêu cầu Android 8.0 trở lên. Nếu máy đã có Day R từ Google Play, hãy giữ nguyên bản đó. **Day R Offline** được cài song song dưới dạng ứng dụng riêng.

1. Tải và cài [`DayRModManager.apk` từ trang Releases](https://github.com/vinhelysia/dayr-mod-loader/releases), rồi mở trình quản lý mod.
2. Mở tab **CÀI BẢN OFFLINE**. Nếu Day R đã được cài từ Google Play, bấm **1-CHẠM TẠO BẢN DAY R OFFLINE ĐỘC LẬP**. Nếu có sẵn tệp cài đặt game, bấm **TẠO TỪ FILE .XAPK / .APK...** rồi chọn tệp.
3. Khi tạo xong, bấm **CÀI / CẬP NHẬT DAY R OFFLINE APK**. Nếu Android hỏi quyền cài đặt, bật **Cho phép từ nguồn này** cho trình quản lý mod, quay lại ứng dụng rồi bấm cài lần nữa.
4. Trong trình quản lý mod, mở tab **MOD** và bấm **ĐỒNG BỘ & CHƠI**. Bấm lại nút này sau khi thay đổi danh sách mod đang bật.

Nếu trình quản lý mod đang dùng tiếng Anh, bấm **EN | vi** để chuyển sang tiếng Việt.

## Cài hoặc tắt mod

Chọn mod `.zip` hoặc `.json` tương thích với ModLoader v2/v3 từ tab **Duyệt GitHub** tích hợp hoặc nguồn bạn tin cậy. Với mod dạng thư mục, tệp ZIP có thể chứa `mod.json` và `init.lua` ngay ở cấp ngoài cùng hoặc bên trong một thư mục cấp đầu tiên.

| Nền tảng | Cách thực hiện |
| --- | --- |
| Windows | Thoát game. Trong tab **MOD**, bấm **Nhập Mod (.zip / .json)** và chọn tệp. Dùng ô đánh dấu cạnh mỗi mod để bật hoặc tắt, rồi bấm **CHƠI NGAY**. |
| Android | Vuốt đóng **Day R Offline** trong danh sách ứng dụng gần đây. Trong tab **MOD** của trình quản lý, bấm **NHẬP MOD (.ZIP/.JSON)** và chọn tệp. Bật hoặc tắt từng mod tùy ý, bấm **ĐỒNG BỘ & CHƠI** rồi xác nhận nếu được hỏi. |

Trên Windows, nút **Mở thư mục Mods** mở thư mục mod đang dùng, thường là `pc-runtime/Resources/mods/`. Nếu tự chép tệp vào đó, bấm **Làm mới Index** trước khi mở game.

## Sao lưu hoặc chuyển bản lưu ngoại tuyến

Thoát game trước khi nhập hoặc nạp bản lưu. Khi nạp, các tệp lưu cục bộ trùng tên sẽ được thay thế. Hãy giữ một bản sao riêng của tệp ZIP đã xuất và bật lại các mod mà bản lưu cần trước khi mở bản lưu trong game.

### Từ Windows sang Android

1. Trong tab **TRÒ CHƠI** của launcher Windows, bấm **Xuất Save (.zip)**.
2. Chép tệp ZIP sang điện thoại. Trong trình quản lý mod trên Android, mở tab **LƯU GAME**, bấm **NHẬP SAVE (.ZIP)** và chọn tệp. Bản lưu sẽ được thêm vào kho lưu.
3. Ở mục vừa nhập, bấm **NẠP VÀO GAME**, rồi bấm **Sao lưu & Nạp Save**. Trình quản lý sẽ mở **Day R Offline** để nạp bản lưu.

### Từ Android sang Windows

1. Trong trình quản lý mod, mở tab **LƯU GAME**, bấm **LẤY SAVE TỪ DAY R**, rồi chọn **Mở & Trích xuất**. **Day R Offline** sẽ mở để trích xuất bản lưu cục bộ.
2. Quay lại trình quản lý mod, bấm **XUẤT .ZIP** ở mục vừa tạo rồi chép tệp ZIP sang máy tính.
3. Trong tab **TRÒ CHƠI** của launcher Windows, bấm **Nhập Save (.zip)**, chọn tệp rồi bấm **CHƠI NGAY** để kiểm tra bản lưu vừa nhập.

Trên Windows, bản lưu thường nằm trong `%APPDATA%\DayR\Documents`. Trước khi nhập, launcher sao lưu các tệp lưu hiện có vào thư mục `save-backups/` nằm cạnh thư mục chạy game. Trên Android, trình quản lý lưu một bản sao của bản lưu hiện tại trong tab **LƯU GAME** trước khi nạp bản khác.

## Cập nhật và xử lý lỗi

- **Cập nhật trên Windows.** Cả hai ứng dụng tự kiểm tra bản cập nhật mới từ GitHub Releases (hoặc dùng **CÀI ĐẶT -> Kiểm tra bản mới** / nút tải trên thanh tiêu đề Android). Để cập nhật game, xuất bản lưu ra tệp ZIP, thoát game rồi bấm **Kiểm tra cập nhật** trong tab **TRÒ CHƠI**. Nếu có thông báo cập nhật, bấm **Chọn .xapk/.apk mới & Cập nhật**. Bạn cũng có thể đổi gói cài đặt nguồn trong tab **CÀI ĐẶT**, sau đó bấm **Cập nhật / Kiểm tra** trong tab **TRÒ CHƠI**.
- **Cập nhật trên Android.** Xuất bản lưu ra tệp ZIP, tạo lại bản Offline từ gói cài game mới trong tab **CÀI BẢN OFFLINE**, rồi bấm **CÀI / CẬP NHẬT DAY R OFFLINE APK**. Giữ nguyên dữ liệu của trình quản lý mod để ứng dụng dùng lại khóa ký khi cập nhật đè lên bản đang cài.
- **Android không đọc được game đã cài.** Bấm **TẠO TỪ FILE .XAPK / .APK...** và chọn gói cài đặt trên máy.
- **Mod không xuất hiện trong game.** Kiểm tra xem mod đã bật và có hỗ trợ phiên bản game đang dùng hay chưa. Thoát rồi mở lại game từ launcher hoặc trình quản lý mod. Trên Android, bấm **XEM LOG** sau khi đồng bộ. Trên Windows, xem phần nhật ký trong tab **TRÒ CHƠI**.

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
Required Notice: Copyright (c) 2026 VinhElysia (https://github.com/vinhelysia/dayr-mod-loader).
Licensed under the PolyForm Noncommercial License 1.0.0 — 100% FREE for personal and community noncommercial use;
commercial sale, paid VIP/Discord/Telegram/Zalo/Patreon access, paywalls, and monetized download links are strictly prohibited.
```

- **Được phép (Cộng đồng & Phi thương mại):** Sử dụng miễn phí để chơi, xem và học mã nguồn, chỉnh sửa, tự tạo mod hoặc bản dịch riêng và chia sẻ lại hoàn toàn miễn phí cho cộng đồng (giữ nguyên tệp `LICENSE` và dòng `Required Notice:`).
- **Nghiêm cấm (Thương mại hóa & Trục lợi):** Bán phần mềm/mod/bộ cài, thu phí cài đặt hoặc mở khóa, khóa sau nhóm VIP trả phí (Patreon/Discord/Telegram/Zalo trả phí), gộp vào gói mod thu tiền hoặc gắn link rút gọn kiếm tiền.

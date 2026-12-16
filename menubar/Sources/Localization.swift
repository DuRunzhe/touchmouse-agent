import Foundation
import SwiftUI

// MARK: - 多语言

/// 轻量内嵌多语言表：不依赖 Bundle 本地化资源，语言与 AgentIndicator 对齐。
enum AppStrings {
    /// Every selectable language code, in picker order. `auto` follows the system locale.
    static let languageCodes: [String] = [
        "auto", "zh-Hans", "zh-Hant", "en", "ja", "ko", "id", "ms", "vi", "es", "fr", "it", "de",
        "ru", "tr",
    ]

    static let updateTitles: [String: String] = [
        "zh-Hans": "软件更新",
        "zh-Hant": "軟體更新",
        "en": "Software Update",
        "ja": "ソフトウェアアップデート",
        "ko": "소프트웨어 업데이트",
        "id": "Pembaruan Perangkat Lunak",
        "ms": "Kemas Kini Perisian",
        "vi": "Cập nhật phần mềm",
        "es": "Actualización de software",
        "fr": "Mise à jour logicielle",
        "it": "Aggiornamento software",
        "de": "Software-Update",
        "ru": "Обновление ПО",
        "tr": "Yazılım Güncellemesi",
    ]

    static let aboutAlphaTitles: [String: String] = [
        "zh-Hans": "获取 Alpha 版本",
        "zh-Hant": "取得 Alpha 版本",
        "en": "Get the alpha version",
        "ja": "Alpha 版を入手",
        "ko": "Alpha 버전 받기",
        "id": "Dapatkan versi alpha",
        "ms": "Dapatkan versi alfa",
        "vi": "Tải phiên bản alpha",
        "es": "Obtener la versión alfa",
        "fr": "Obtenir la version alpha",
        "it": "Ottieni la versione alpha",
        "de": "Alpha-Version erhalten",
        "ru": "Получить альфа-версию",
        "tr": "Alpha sürümünü al",
    ]

    static let accessibilityTexts: [String: [String: String]] = [
        "zh-Hans": ["qrCodeLabel": "配对二维码", "capEnabled": "已开启", "capDisabled": "未开启"],
        "zh-Hant": ["qrCodeLabel": "配對 QR Code", "capEnabled": "已開啟", "capDisabled": "未開啟"],
        "en": ["qrCodeLabel": "Pairing QR code", "capEnabled": "Enabled", "capDisabled": "Disabled"],
        "ja": ["qrCodeLabel": "ペアリング QR コード", "capEnabled": "有効", "capDisabled": "無効"],
        "ko": ["qrCodeLabel": "페어링 QR 코드", "capEnabled": "활성화됨", "capDisabled": "비활성화됨"],
        "id": ["qrCodeLabel": "Kode QR pemasangan", "capEnabled": "Aktif", "capDisabled": "Nonaktif"],
        "ms": ["qrCodeLabel": "Kod QR pemasangan", "capEnabled": "Diaktifkan", "capDisabled": "Dinyahdayakan"],
        "vi": ["qrCodeLabel": "Mã QR ghép nối", "capEnabled": "Đã bật", "capDisabled": "Đã tắt"],
        "es": ["qrCodeLabel": "Código QR de emparejamiento", "capEnabled": "Activado", "capDisabled": "Desactivado"],
        "fr": ["qrCodeLabel": "QR code d'appairage", "capEnabled": "Activé", "capDisabled": "Désactivé"],
        "it": ["qrCodeLabel": "Codice QR di abbinamento", "capEnabled": "Attivo", "capDisabled": "Disattivato"],
        "de": ["qrCodeLabel": "Pairing-QR-Code", "capEnabled": "Aktiviert", "capDisabled": "Deaktiviert"],
        "ru": ["qrCodeLabel": "QR-код сопряжения", "capEnabled": "Включено", "capDisabled": "Отключено"],
        "tr": ["qrCodeLabel": "Eşleştirme QR kodu", "capEnabled": "Etkin", "capDisabled": "Devre dışı"],
    ]

    static let updateErrorTexts: [String: [String: String]] = [
"zh-Hans": ["errorUpdateBadResponse": "更新服务器返回了无效响应。", "errorUpdateBadRelease": "无法读取最新版本信息。", "errorUpdateChecksum": "下载的更新包未通过校验。", "errorUpdateExtract": "无法解压更新包。", "errorUpdateInstall": "无法替换已安装的应用。"],
"zh-Hant": ["errorUpdateBadResponse": "更新伺服器回傳了無效回應。", "errorUpdateBadRelease": "無法讀取最新版本資訊。", "errorUpdateChecksum": "下載的更新套件未通過校驗。", "errorUpdateExtract": "無法解壓縮更新套件。", "errorUpdateInstall": "無法取代已安裝的應用程式。"],
"en": ["errorUpdateBadResponse": "The update server returned an invalid response.", "errorUpdateBadRelease": "Could not read the latest release information.", "errorUpdateChecksum": "The downloaded update failed its checksum.", "errorUpdateExtract": "Could not extract the update archive.", "errorUpdateInstall": "Could not replace the installed app."],
"ja": ["errorUpdateBadResponse": "更新サーバーが無効なレスポンスを返しました。", "errorUpdateBadRelease": "最新リリース情報を取得できませんでした。", "errorUpdateChecksum": "ダウンロードしたアップデートのチェックサムが一致しません。", "errorUpdateExtract": "アップデートを展開できませんでした。", "errorUpdateInstall": "インストール済みのアプリを置き換えられませんでした。"],
"ko": ["errorUpdateBadResponse": "업데이트 서버가 잘못된 응답을 반환했습니다.", "errorUpdateBadRelease": "최신 릴리스 정보를 읽을 수 없습니다.", "errorUpdateChecksum": "다운로드한 업데이트의 체크섬이 일치하지 않습니다.", "errorUpdateExtract": "업데이트 압축을 풀 수 없습니다.", "errorUpdateInstall": "설치된 앱을 교체할 수 없습니다."],
"id": ["errorUpdateBadResponse": "Server pembaruan mengembalikan respons yang tidak valid.", "errorUpdateBadRelease": "Tidak dapat membaca informasi rilis terbaru.", "errorUpdateChecksum": "Pembaruan yang diunduh gagal pemeriksaan checksum.", "errorUpdateExtract": "Tidak dapat mengekstrak arsip pembaruan.", "errorUpdateInstall": "Tidak dapat mengganti aplikasi yang terpasang."],
"ms": ["errorUpdateBadResponse": "Pelayan kemas kini mengembalikan respons yang tidak sah.", "errorUpdateBadRelease": "Tidak dapat membaca maklumat keluaran terkini.", "errorUpdateChecksum": "Kemas kini yang dimuat turun gagal semakan checksum.", "errorUpdateExtract": "Tidak dapat mengekstrak arkib kemas kini.", "errorUpdateInstall": "Tidak dapat menggantikan aplikasi yang dipasang."],
"vi": ["errorUpdateBadResponse": "Máy chủ cập nhật trả về phản hồi không hợp lệ.", "errorUpdateBadRelease": "Không thể đọc thông tin bản phát hành mới nhất.", "errorUpdateChecksum": "Gói cập nhật đã tải không vượt qua kiểm tra checksum.", "errorUpdateExtract": "Không thể giải nén gói cập nhật.", "errorUpdateInstall": "Không thể thay thế ứng dụng đã cài đặt."],
"es": ["errorUpdateBadResponse": "El servidor de actualizaciones devolvió una respuesta no válida.", "errorUpdateBadRelease": "No se pudo leer la información de la última versión.", "errorUpdateChecksum": "La actualización descargada no superó la verificación de suma de comprobación.", "errorUpdateExtract": "No se pudo extraer el archivo de actualización.", "errorUpdateInstall": "No se pudo reemplazar la aplicación instalada."],
"fr": ["errorUpdateBadResponse": "Le serveur de mises à jour a renvoyé une réponse non valide.", "errorUpdateBadRelease": "Impossible de lire les informations de la dernière version.", "errorUpdateChecksum": "La mise à jour téléchargée n'a pas passé la vérification de somme de contrôle.", "errorUpdateExtract": "Impossible d'extraire l'archive de mise à jour.", "errorUpdateInstall": "Impossible de remplacer l'application installée."],
"it": ["errorUpdateBadResponse": "Il server degli aggiornamenti ha restituito una risposta non valida.", "errorUpdateBadRelease": "Impossibile leggere le informazioni sull'ultima versione.", "errorUpdateChecksum": "L'aggiornamento scaricato non ha superato il controllo del checksum.", "errorUpdateExtract": "Impossibile estrarre l'archivio dell'aggiornamento.", "errorUpdateInstall": "Impossibile sostituire l'app installata."],
"de": ["errorUpdateBadResponse": "Der Update-Server hat eine ungültige Antwort zurückgegeben.", "errorUpdateBadRelease": "Die Informationen zur neuesten Version konnten nicht gelesen werden.", "errorUpdateChecksum": "Das heruntergeladene Update hat die Prüfsummenprüfung nicht bestanden.", "errorUpdateExtract": "Das Update-Archiv konnte nicht entpackt werden.", "errorUpdateInstall": "Die installierte App konnte nicht ersetzt werden."],
"ru": ["errorUpdateBadResponse": "Сервер обновлений вернул неверный ответ.", "errorUpdateBadRelease": "Не удалось прочитать информацию о последнем релизе.", "errorUpdateChecksum": "Загруженное обновление не прошло проверку контрольной суммы.", "errorUpdateExtract": "Не удалось распаковать архив обновления.", "errorUpdateInstall": "Не удалось заменить установленное приложение."],
"tr": ["errorUpdateBadResponse": "Güncelleme sunucusu geçersiz bir yanıt döndürdü.", "errorUpdateBadRelease": "En son sürüm bilgileri okunamadı.", "errorUpdateChecksum": "İndirilen güncelleme sağlama toplamı denetiminden geçemedi.", "errorUpdateExtract": "Güncelleme arşivi çıkarılamadı.", "errorUpdateInstall": "Yüklü uygulama değiştirilemedi."],
    ]

    static let table: [String: [String: String]] = {
        var merged = coreTable.merging(extraTable) { _, new in new }
        for (locale, title) in updateTitles {
            merged[locale, default: [:]] ["updateTitle"] = title
        }
        for (locale, title) in aboutAlphaTitles {
            merged[locale, default: [:]] ["aboutAlpha"] = title
        }
        for (locale, entries) in accessibilityTexts {
            for (key, value) in entries {
                merged[locale, default: [:]] [key] = value
            }
        }
        for (locale, entries) in updateErrorTexts {
            for (key, value) in entries {
                merged[locale, default: [:]] [key] = value
            }
        }
        return merged
    }()

    static func nativeName(_ code: String) -> String {
        switch code {
        case "zh-Hans": return "简体中文"
        case "zh-Hant": return "繁體中文"
        case "en": return "English"
        case "ja": return "日本語"
        case "ko": return "한국어"
        case "id": return "Bahasa Indonesia"
        case "ms": return "Bahasa Melayu"
        case "vi": return "Tiếng Việt"
        case "es": return "Español"
        case "fr": return "Français"
        case "it": return "Italiano"
        case "de": return "Deutsch"
        case "ru": return "Русский"
        case "tr": return "Türkçe"
        default: return code
        }
    }

    /// Resolve the stored selection (`auto` or a language code) to a table key.
    static func resolve(_ selection: String) -> String {
        if selection != "auto" && table[selection] != nil { return selection }
        for preferred in Locale.preferredLanguages {
            let lower = preferred.lowercased()
            if lower.hasPrefix("zh-hant") || lower.hasPrefix("zh-tw")
                || lower.hasPrefix("zh-hk") || lower.hasPrefix("zh-mo") {
                return "zh-Hant"
            }
            if lower.hasPrefix("zh") { return "zh-Hans" }
            if lower.hasPrefix("en") { return "en" }
            if lower.hasPrefix("ja") { return "ja" }
            if lower.hasPrefix("ko") { return "ko" }
            if lower.hasPrefix("id") { return "id" }
            if lower.hasPrefix("ms") { return "ms" }
            if lower.hasPrefix("vi") { return "vi" }
            if lower.hasPrefix("es") { return "es" }
            if lower.hasPrefix("fr") { return "fr" }
            if lower.hasPrefix("it") { return "it" }
            if lower.hasPrefix("de") { return "de" }
            if lower.hasPrefix("ru") { return "ru" }
            if lower.hasPrefix("tr") { return "tr" }
        }
        return "en"
    }

    static func text(_ key: String, locale: String) -> String {
        if let value = table[locale]?[key] { return value }
        if let value = table["en"]?[key] { return value }
        return key
    }

    // MARK: Tables

    static let coreTable: [String: [String: String]] = [
        "zh-Hans": [
            "needsPermission": "需要授权",
            "stopped": "已停止",
            "connected": "已连接",
            "waiting": "等待连接",
            "start": "启动",
            "restart": "重启",
            "logs": "日志",
            "quit": "退出",
            "settings": "设置",
            "about": "关于",
            "accessibilityGuide": "TouchMouse 需要「辅助功能」权限，才能控制指针、点击、滚动与键盘。授权前不显示配对信息。",
            "step1Title": "打开系统设置",
            "step1Detail": "点击下方按钮",
            "step2Title": "勾选 TouchMouse",
            "step2Detail": "隐私与安全性 → 辅助功能",
            "step3Title": "回到这里",
            "step3Detail": "授权后自动继续，无需重启",
            "openSettings": "打开系统设置",
            "recompileNote": "改代码后重新编译的 App 需要重新勾选（签名变化会让系统忘记授权）。",
            "phoneNotConnected": "手机尚未连接",
            "pairingCode": "配对码",
            "pairingHint": "用 iPhone 扫描二维码，或在 App 里选择设备后输入配对码。",
            "durSeconds": "%d 秒",
            "durMinutes": "%d 分 %d 秒",
            "durHours": "%d 小时 %d 分",
            "starting": "启动中…",
            "errorAgentMissing": "找不到内置的 tm-agent",
            "errorStartFailed": "启动失败：%@",
            "capabilities": "能力",
            "capAccessibility": "辅助功能",
            "capAutomation": "自动化",
            "capPointer": "指针 / 点击 / 右键 / 滚动",
            "capKeyboard": "键盘 / 文本 / 缩放",
            "capMission": "Mission Control / 通知中心",
            "capEnhanced": "App Exposé / 切换桌面 / 显示桌面",
            "allEnabled": "全部能力已开启",
            "detectingAutomation": "正在检测「自动化」权限…",
            "enableEnhanced": "开启增强手势",
            "automationHint": "在「系统设置 → 隐私与安全性 → 自动化」中允许 TouchMouse 控制 System Events。",
            "language": "语言",
            "followSystem": "跟随系统",
            "startup": "登录时启动",
            "startupEnabled": "已开启登录时启动。",
            "startupDisabled": "已关闭登录时启动。",
            "startupFailed": "无法修改登录时启动设置，请检查 App 安装位置。",
            "openLoginItems": "打开登录项设置",
            "aboutVersion": "版本",
            "aboutDesc": "把 iPhone / iPad 当作 Mac 的触控板与鼠标\n通过 Wi-Fi 局域网连接，无需在电脑上安装客户端。",
            "aboutCopyright": "版权所有 © 2026 TouchMouse contributors",
            "projectHome": "项目主页",
            "reportIssue": "问题反馈",
            "releases": "版本发布",
            "checkUpdates": "检查更新",
            "checking": "正在检查更新…",
            "upToDate": "已是最新版本",
            "updateAvailable": "更新到 %@",
            "downloading": "正在下载更新…",
            "verifying": "正在校验更新…",
            "extracting": "正在解压更新…",
            "installing": "正在安装更新…",
            "updateDone": "更新完成，正在重启…",
            "updateFailed": "更新失败",
            "updateCheckFailed": "检查更新失败",
            "close": "关闭",
            "updateUnsupported": "仅从 .app 包运行时支持自动更新。",
        ],
        "zh-Hant": [
            "needsPermission": "需要授權",
            "stopped": "已停止",
            "connected": "已連線",
            "waiting": "等待連線",
            "start": "啟動",
            "restart": "重新啟動",
            "logs": "日誌",
            "quit": "結束",
            "settings": "設定",
            "about": "關於",
            "accessibilityGuide": "TouchMouse 需要「輔助使用」權限，才能控制指標、點擊、捲動與鍵盤。授權前不顯示配對資訊。",
            "step1Title": "開啟系統設定",
            "step1Detail": "點擊下方按鈕",
            "step2Title": "勾選 TouchMouse",
            "step2Detail": "隱私權與安全性 → 輔助使用",
            "step3Title": "回到這裡",
            "step3Detail": "授權後自動繼續，無需重新啟動",
            "openSettings": "開啟系統設定",
            "recompileNote": "重新編譯的 App 需要重新勾選（簽章變更會讓系統忘記授權）。",
            "phoneNotConnected": "手機尚未連線",
            "pairingCode": "配對碼",
            "pairingHint": "用 iPhone 掃描 QR Code，或在 App 裡選擇裝置後輸入配對碼。",
            "durSeconds": "%d 秒",
            "durMinutes": "%d 分 %d 秒",
            "durHours": "%d 小時 %d 分",
            "starting": "啟動中…",
            "errorAgentMissing": "找不到內建的 tm-agent",
            "errorStartFailed": "啟動失敗：%@",
            "capabilities": "功能",
            "capAccessibility": "輔助使用",
            "capAutomation": "自動化",
            "capPointer": "指標 / 點擊 / 右鍵 / 捲動",
            "capKeyboard": "鍵盤 / 文字 / 縮放",
            "capMission": "Mission Control / 通知中心",
            "capEnhanced": "App Exposé / 切換桌面 / 顯示桌面",
            "allEnabled": "所有功能已開啟",
            "detectingAutomation": "正在偵測「自動化」權限…",
            "enableEnhanced": "開啟增強手勢",
            "automationHint": "在「系統設定 → 隱私權與安全性 → 自動化」中允許 TouchMouse 控制 System Events。",
            "language": "語言",
            "followSystem": "跟隨系統",
            "startup": "登入時啟動",
            "startupEnabled": "已開啟登入時啟動。",
            "startupDisabled": "已關閉登入時啟動。",
            "startupFailed": "無法變更登入時啟動設定，請檢查 App 的安裝位置。",
            "openLoginItems": "開啟登入項目設定",
            "aboutVersion": "版本",
            "aboutDesc": "將 iPhone / iPad 當作 Mac 的觸控板與滑鼠\n透過 Wi-Fi 區域網路連線，電腦端無需安裝用戶端。",
            "aboutCopyright": "版權所有 © 2026 TouchMouse contributors",
            "projectHome": "專案首頁",
            "reportIssue": "問題回報",
            "releases": "版本發布",
            "checkUpdates": "檢查更新",
            "checking": "正在檢查更新…",
            "upToDate": "已是最新版本",
            "updateAvailable": "更新至 %@",
            "downloading": "正在下載更新…",
            "verifying": "正在驗證更新…",
            "extracting": "正在解壓縮更新…",
            "installing": "正在安裝更新…",
            "updateDone": "更新完成，正在重新啟動…",
            "updateFailed": "更新失敗",
            "updateCheckFailed": "檢查更新失敗",
            "close": "關閉",
            "updateUnsupported": "僅從 .app 套件執行時支援自動更新。",
        ],
        "en": [
            "needsPermission": "Permission needed",
            "stopped": "Stopped",
            "connected": "Connected",
            "waiting": "Waiting for connection",
            "start": "Start",
            "restart": "Restart",
            "logs": "Logs",
            "quit": "Quit",
            "settings": "Settings",
            "about": "About",
            "accessibilityGuide": "TouchMouse needs Accessibility access to control the pointer, clicks, scrolling and keyboard. Pairing details are hidden until access is granted.",
            "step1Title": "Open System Settings",
            "step1Detail": "Click the button below",
            "step2Title": "Tick TouchMouse",
            "step2Detail": "Privacy & Security → Accessibility",
            "step3Title": "Come back here",
            "step3Detail": "It continues automatically; no restart needed",
            "openSettings": "Open System Settings",
            "recompileNote": "A rebuilt app must be re-enabled (changing the signature makes macOS forget the permission).",
            "phoneNotConnected": "Phone not connected",
            "pairingCode": "Pairing code",
            "pairingHint": "Scan the QR code with your iPhone, or pick the computer in the app and enter the pairing code.",
            "durSeconds": "%d sec",
            "durMinutes": "%d min %d sec",
            "durHours": "%d h %d min",
            "starting": "Starting…",
            "errorAgentMissing": "Built-in tm-agent not found",
            "errorStartFailed": "Failed to start: %@",
            "capabilities": "Capabilities",
            "capAccessibility": "Accessibility",
            "capAutomation": "Automation",
            "capPointer": "Pointer / click / right click / scroll",
            "capKeyboard": "Keyboard / text / zoom",
            "capMission": "Mission Control / Notification Center",
            "capEnhanced": "App Exposé / Switch Desktop / Show Desktop",
            "allEnabled": "All capabilities enabled",
            "detectingAutomation": "Checking Automation permission…",
            "enableEnhanced": "Enable enhanced gestures",
            "automationHint": "Allow TouchMouse to control System Events in System Settings → Privacy & Security → Automation.",
            "language": "Language",
            "followSystem": "Follow System",
            "startup": "Launch at login",
            "startupEnabled": "Launch at login enabled.",
            "startupDisabled": "Launch at login disabled.",
            "startupFailed": "Unable to change the launch-at-login setting. Check the app location and try again.",
            "openLoginItems": "Open Login Items Settings",
            "aboutVersion": "Version",
            "aboutDesc": "Turn your iPhone or iPad into a trackpad and mouse for your Mac.\nWorks over Wi-Fi with no client needed on the computer.",
            "aboutCopyright": "Copyright © 2026 TouchMouse contributors",
            "projectHome": "Project Home",
            "reportIssue": "Report an Issue",
            "releases": "Releases",
            "checkUpdates": "Check for updates",
            "checking": "Checking for updates…",
            "upToDate": "Up to date",
            "updateAvailable": "Update to %@",
            "downloading": "Downloading update…",
            "verifying": "Verifying update…",
            "extracting": "Extracting update…",
            "installing": "Installing update…",
            "updateDone": "Update complete, restarting…",
            "updateFailed": "Update failed",
            "updateCheckFailed": "Could not check for updates",
            "close": "Close",
            "updateUnsupported": "Self-update is only available when running from the .app bundle.",
        ],
        "ja": [
            "needsPermission": "権限が必要",
            "stopped": "停止中",
            "connected": "接続済み",
            "waiting": "接続待ち",
            "start": "開始",
            "restart": "再起動",
            "logs": "ログ",
            "quit": "終了",
            "settings": "設定",
            "about": "このアプリについて",
            "accessibilityGuide": "TouchMouse がポインタ、クリック、スクロール、キーボードを操作するには「アクセシビリティ」権限が必要です。許可するまでペアリング情報は表示されません。",
            "step1Title": "システム設定を開く",
            "step1Detail": "下のボタンをクリック",
            "step2Title": "TouchMouse を有効にする",
            "step2Detail": "プライバシーとセキュリティ → アクセシビリティ",
            "step3Title": "ここに戻る",
            "step3Detail": "許可すると自動で続行します（再起動不要）",
            "openSettings": "システム設定を開く",
            "recompileNote": "再ビルドしたアプリは再度有効化が必要です（署名が変わると権限がリセットされます）。",
            "phoneNotConnected": "スマートフォン未接続",
            "pairingCode": "ペアリングコード",
            "pairingHint": "iPhone で QR コードを読み取るか、アプリでこのコンピュータを選択しペアリングコードを入力してください。",
            "durSeconds": "%d 秒",
            "durMinutes": "%d 分 %d 秒",
            "durHours": "%d 時間 %d 分",
            "starting": "起動中…",
            "errorAgentMissing": "内蔵の tm-agent が見つかりません",
            "errorStartFailed": "起動に失敗しました：%@",
            "capabilities": "機能",
            "capAccessibility": "アクセシビリティ",
            "capAutomation": "オートメーション",
            "capPointer": "ポインタ / クリック / 右クリック / スクロール",
            "capKeyboard": "キーボード / テキスト / ズーム",
            "capMission": "Mission Control / 通知センター",
            "capEnhanced": "App Exposé / デスクトップ切り替え / デスクトップを表示",
            "allEnabled": "すべての機能が有効です",
            "detectingAutomation": "「オートメーション」権限を確認中…",
            "enableEnhanced": "拡張ジェスチャーを有効にする",
            "automationHint": "「システム設定 → プライバシーとセキュリティ → オートメーション」で TouchMouse に System Events の制御を許可してください。",
            "language": "言語",
            "followSystem": "システムに従う",
            "startup": "ログイン時に起動",
            "startupEnabled": "ログイン時の起動を有効にしました。",
            "startupDisabled": "ログイン時の起動を無効にしました。",
            "startupFailed": "ログイン時の起動設定を変更できません。アプリの場所を確認して再試行してください。",
            "openLoginItems": "ログイン項目の設定を開く",
            "aboutVersion": "バージョン",
            "aboutDesc": "iPhone / iPad を Mac のトラックパッドとマウスに\nWi-Fi 経由で接続でき、コンピュータ側にクライアントは不要です。",
            "aboutCopyright": "Copyright © 2026 TouchMouse contributors",
            "projectHome": "プロジェクトホーム",
            "reportIssue": "問題を報告",
            "releases": "リリース",
            "checkUpdates": "アップデートを確認",
            "checking": "アップデートを確認中…",
            "upToDate": "最新です",
            "updateAvailable": "%@ にアップデート",
            "downloading": "アップデートをダウンロード中…",
            "verifying": "アップデートを検証中…",
            "extracting": "アップデートを展開中…",
            "installing": "アップデートをインストール中…",
            "updateDone": "アップデート完了。再起動しています…",
            "updateFailed": "アップデートに失敗しました",
            "updateCheckFailed": "アップデートを確認できませんでした",
            "close": "閉じる",
            "updateUnsupported": "自動アップデートは .app バンドルから実行した場合のみ利用できます。",
        ],
        "ko": [
            "needsPermission": "권한 필요",
            "stopped": "중지됨",
            "connected": "연결됨",
            "waiting": "연결 대기 중",
            "start": "시작",
            "restart": "재시작",
            "logs": "로그",
            "quit": "종료",
            "settings": "설정",
            "about": "정보",
            "accessibilityGuide": "TouchMouse가 포인터, 클릭, 스크롤, 키보드를 제어하려면 '손쉬운 사용' 권한이 필요합니다. 권한이 부여되기 전에는 페어링 정보가 표시되지 않습니다.",
            "step1Title": "시스템 설정 열기",
            "step1Detail": "아래 버튼 클릭",
            "step2Title": "TouchMouse 체크",
            "step2Detail": "개인정보 보호 및 보안 → 손쉬운 사용",
            "step3Title": "여기로 돌아오기",
            "step3Detail": "권한을 부여하면 자동으로 계속됩니다",
            "openSettings": "시스템 설정 열기",
            "recompileNote": "다시 빌드한 앱은 권한을 다시 허용해야 합니다(서명이 바뀌면 권한이 초기화됨).",
            "phoneNotConnected": "휴대폰 연결 안 됨",
            "pairingCode": "페어링 코드",
            "pairingHint": "iPhone으로 QR 코드를 스캔하거나, 앱에서 이 컴퓨터를 선택하고 페어링 코드를 입력하세요.",
            "durSeconds": "%d초",
            "durMinutes": "%d분 %d초",
            "durHours": "%d시간 %d분",
            "starting": "시작 중…",
            "errorAgentMissing": "내장 tm-agent를 찾을 수 없습니다",
            "errorStartFailed": "시작 실패: %@",
            "capabilities": "기능",
            "capAccessibility": "손쉬운 사용",
            "capAutomation": "자동화",
            "capPointer": "포인터 / 클릭 / 오른쪽 클릭 / 스크롤",
            "capKeyboard": "키보드 / 텍스트 / 확대·축소",
            "capMission": "Mission Control / 알림 센터",
            "capEnhanced": "App Exposé / 데스크톱 전환 / 데스크톱 보기",
            "allEnabled": "모든 기능이 활성화됨",
            "detectingAutomation": "'자동화' 권한 확인 중…",
            "enableEnhanced": "고급 제스처 켜기",
            "automationHint": "'시스템 설정 → 개인정보 보호 및 보안 → 자동화'에서 TouchMouse가 System Events를 제어하도록 허용하세요.",
            "language": "언어",
            "followSystem": "시스템 설정 따르기",
            "startup": "로그인 시 자동 실행",
            "startupEnabled": "로그인 시 자동 실행이 켜졌습니다.",
            "startupDisabled": "로그인 시 자동 실행이 꺼졌습니다.",
            "startupFailed": "로그인 시 자동 실행 설정을 변경할 수 없습니다. 앱 위치를 확인한 후 다시 시도하세요.",
            "openLoginItems": "로그인 항목 설정 열기",
            "aboutVersion": "버전",
            "aboutDesc": "iPhone / iPad를 Mac의 트랙패드와 마우스로 사용\nWi-Fi로 연결되며 컴퓨터에 클라이언트 설치가 필요 없습니다.",
            "aboutCopyright": "Copyright © 2026 TouchMouse contributors",
            "projectHome": "프로젝트 홈",
            "reportIssue": "문제 신고",
            "releases": "릴리스",
            "checkUpdates": "업데이트 확인",
            "checking": "업데이트 확인 중…",
            "upToDate": "최신 버전입니다",
            "updateAvailable": "%@로 업데이트",
            "downloading": "업데이트 다운로드 중…",
            "verifying": "업데이트 확인 중…",
            "extracting": "업데이트 압축 해제 중…",
            "installing": "업데이트 설치 중…",
            "updateDone": "업데이트 완료. 재시작 중…",
            "updateFailed": "업데이트 실패",
            "updateCheckFailed": "업데이트를 확인할 수 없습니다",
            "close": "닫기",
            "updateUnsupported": "자동 업데이트는 .app 번들에서 실행할 때만 사용할 수 있습니다.",
        ],
    ]
}

/// Global observable language selection shared by all windows.
final class L10n: ObservableObject {
    static let shared = L10n()

    @Published var selection: String {
        didSet { UserDefaults.standard.set(selection, forKey: "language") }
    }

    private init() {
        selection = UserDefaults.standard.string(forKey: "language") ?? "auto"
    }

    var locale: String { AppStrings.resolve(selection) }

    func t(_ key: String) -> String { AppStrings.text(key, locale: locale) }
}

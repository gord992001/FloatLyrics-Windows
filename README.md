# FloatLyrics Windows 0.1.0

適用於 Windows 10 1809 以上與 Windows 11 x64。解壓縮後直接執行 FloatLyrics.exe。這是未簽章測試版，請先確認下載來源。

## 第一次使用

1. 在 Chrome 或 Edge 開啟 https://music.youtube.com/ 並播放音樂。首次測試請先暫停其他影音分頁。
2. 開啟 FloatLyrics，確認上方顯示的歌名。預設跟隨 Windows 目前的媒體工作階段。若抓錯播放器，請右鍵選「媒體來源」，選擇 Chrome 或 Edge。瀏覽器沒有提供網站網址時，無法區分同一瀏覽器的音樂與一般影片。
3. 拖曳視窗移動。右上角圖釘切換置頂，三點按鈕或右鍵開啟設定，減號隱藏到系統匣。左鍵點一下系統匣的綠色音波圖案即可再顯示，右鍵能調整選項或結束。
4. 背景預設 65%，字級 24，預設不置頂。可選單行、雙行、三行、純歌詞、視窗寬度、字體、字色、陰影和粗體。背景設成 0% 後，請在文字上按右鍵或用系統匣選單。

## 操作

| 操作 | 功能 |
| --- | --- |
| Ctrl + Alt + L | 開關滑鼠穿透。若快捷鍵被其他程式占用，請用系統匣右鍵。穿透狀態在重新啟動後會解除。 |
| Ctrl + 滾輪 | 縮放歌詞 |
| Shift + 滾輪 | 每次調整 5% 背景不透明度 |
| 滾輪 | 同步時調整不透明度，純文字或無播放時間時手動換行 |
| 空白鍵、左方向鍵、右方向鍵 | 視窗有焦點時切換播放、上一首、下一首。需播放器支援。 |
| Esc | 隱藏視窗 |
| 歌詞與同步 | 手動重查、清除快取、每次提前或延後 0.25 秒，最多 10 秒。時間差套用到所有歌曲。 |

只有 LRCLIB 提供時間標記、播放器也提供進度時才自動換行。無法匹配時可試著改播專輯版。現場版、MV、翻唱或歌名附加說明可能找不到歌詞。若切換螢幕後看不見視窗，請用系統匣選單移回主螢幕。

## 資料與移除

程式從 Windows GSMTC 讀取媒體資訊，不讀取 Google 密碼或 Cookie。未命中快取時，會把目前媒體的標題、演出者透過 HTTPS 傳給 [LRCLIB](https://lrclib.net/docs) 搜尋。這可能包含非音樂的影片標題。專輯與長度只在本機比對。設定和歌詞存在 %LOCALAPPDATA%\FloatLyrics，清快取不會刪除設定。

登入啟動預設關閉。若已開啟，移動或刪除 EXE 前先在選單取消，再結束程式。刪除 EXE 和上面的資料夾即可完整移除。

## 開發與驗證

使用 Rust 1.90.0、windows-rs、Win32、Direct2D、DirectWrite、WIC 與 WinHTTP。獨立工作執行緒接收媒體通知及查詢歌詞，播放中每 8 秒、閒置每 30 秒補查一次媒體狀態。只在下一行到達或顯示內容改變時更新，隱藏時停用換行計時。快取使用本機 JSON 檔案。

在 Windows x64 安裝 Rust MSVC 工具鏈、Visual Studio C++ Build Tools 和 Windows SDK 後執行下列指令。

```powershell
cargo test --locked
cargo build --locked --release
Start-Process .\target\release\floatlyrics.exe -ArgumentList '--smoke-test' -PassThru -Wait | Select-Object ExitCode
```

視窗測試的正常結束碼為 0。它會建立透明視窗並切換三種背景不透明度與置頂，不連線播放器。GitHub Actions 在 main 推送和 PR 時建置。推送 v 開頭的版本標籤，或在 main 推送提交訊息恰為 Release vX.Y.Z 的版本提交後，會自動發行通過建置的 ZIP。每次建置另在 Windows 執行器量測無播放器時的閒置占用，結果記在 Actions 摘要。

選用的實際資料測試需將 LRCLIB 搜尋 Coldplay 的 Yellow 所得 JSON 檔案路徑指定給環境變數 LRCLIB_FIXTURE，再執行 `cargo test response_fixture -- --ignored`。資料檔不隨程式散布。

在自己的 Windows 裝置測試時，請依次檢查播放、暫停、快轉、切歌、置頂、背景 0%、穿透與還原。穩定播放及暫停各 5 分鐘後，可用工作管理員或 PowerShell 指令 `Get-Process FloatLyrics | Select-Object CPU,WorkingSet64,PrivateMemorySize64` 檢視資源。CPU 欄位是累計秒數，WorkingSet64 與 PrivateMemorySize64 單位是位元組。

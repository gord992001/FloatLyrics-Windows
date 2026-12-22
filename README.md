# FloatLyrics Windows 0.5.0

在 Windows 桌面顯示 YouTube Music 的同步歌詞。可以置頂、調整透明度和視窗大小，或雙擊歌詞切換成純歌詞模式。

[下載 Windows x64 版（ZIP）](https://github.com/gord992001/FloatLyrics-Windows/releases/download/v0.5.0/FloatLyrics-Windows-x64.zip) · [版本說明與 SHA-256 校驗檔](https://github.com/gord992001/FloatLyrics-Windows/releases/tag/v0.5.0) · [SaHua Lab](https://gord992001.github.io/sahua-lab/#floatlyrics-windows)

適用於 Windows 10 1809 以上與 Windows 11 x64。解壓縮後直接執行 FloatLyrics.exe。這是未簽章測試版，請先確認下載來源。

## 在獨立視窗登入 YouTube Music

從系統匣結束舊版，解壓縮後執行新版。按歌詞視窗左上角「播放器 ↗」即可開啟音樂首頁。第一次升級會採用「自動」，依序嘗試電腦已安裝的 Chrome 和 Edge。沒有偵測到支援的瀏覽器時，可改用系統預設瀏覽器。

- 在歌詞視窗或系統匣按右鍵，選「播放器模式」即可指定 Chrome、Edge 或內建 WebView2。選擇後會立即開啟，並記住選擇。勾選「啟動時開啟播放器」可自動開啟。
- 獨立視窗由 Chrome 或 Edge 管理，沿用該瀏覽器選定的設定檔。如果有多個設定檔，請核對登入的帳號。WebView2 的登入狀態與播放佇列不會轉移。FloatLyrics 不接收帳密、不讀取瀏覽器 Cookie。
- 若已開啟音樂視窗，可從工作列切換回去。重複按「播放器」可能再開一個視窗。關閉 FloatLyrics 不會關閉外部瀏覽器視窗，換播放器前請先暫停舊視窗。
- 在獨立視窗播放時，程式透過 Windows 媒體控制接收歌名與進度，優先選用剛開啟的瀏覽器。瀏覽器沒有提供時間或跳轉能力時，進度條可能停用。遇到其他影片搶走歌詞時，先暫停其他音訊，或從「媒體來源」指定瀏覽器。

## 切換介面、視窗縮放與播放進度

在歌詞區連按兩下滑鼠左鍵，即可在完整介面與純歌詞介面間切換。再按兩下就能切回來。雙擊速度沿用 Windows 設定。背景不透明度為 0% 時請點歌詞文字，開啟滑鼠穿透時先按 Ctrl + Alt + L 解除。也能從右鍵選單切換「只顯示歌詞」。

- 拖曳歌詞視窗四邊或四角可調整寬高，拖曳中間文字移動。字體大小用 Ctrl + 滾輪調整。視窗會記住位置、寬度，以及一般和純歌詞兩種模式各自的高度。最小高度隨字級和行數調整。
- 右鍵選「歌詞行數與視窗大小」→「還原預設大小」可回到寬度 600、自動高度。滑鼠穿透開啟時，先用 Ctrl + Alt + L 或系統匣選單解除穿透。
- 一般模式下，播放按鈕上方會顯示時間和進度。點選時間軸或拖曳圓點後放開即可跳轉。拖曳時切歌會取消這次跳轉。純歌詞模式會隱藏時間軸。
- 內建播放器使用網站的媒體時間，外部模式使用 Windows 媒體控制。若播放器未提供總長度或禁止跳轉，進度條會停用或僅顯示時間。歌詞提前或延後不改變實際播放時間。

## 內建 YouTube Music

右鍵選「播放器模式」→「內建 WebView2」，即可使用內嵌視窗。播放器上方選單可回音樂首頁、上一頁、下一頁、重新整理、顯示歌詞或改用 Chrome / Edge。

- 最小化可保留播放器，按 X 會結束內建播放並回到 Windows 媒體偵測。內建播放器開著時，懸浮歌詞優先跟隨它。想蓋在播放器上方，請啟用「永遠置頂」。
- 內建模式需要 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。網頁會啟用額外程序並增加記憶體占用。只用歌詞時可以保持播放器關閉。
- [Google 可能限制內嵌登入](https://support.google.com/accounts/answer/7675428?hl=zh-Hant)。如果遇到「這個瀏覽器或應用程式可能不安全」，請按播放器上方「改用 Chrome / Edge」。這會關閉內建視窗，切回自動選擇獨立視窗模式。請在瀏覽器登入及播放，登入狀態、播放佇列不會跨模式轉移。
- 內建模式使用獨立 WebView2 設定檔，登入狀態由 WebView2 管理。共用電腦請記得登出。如需重設，結束程式後只刪除 %LOCALAPPDATA%\FloatLyrics\PlayerProfile。清除歌詞快取不會登出。
- 程式只在 music.youtube.com 的主頁面讀取播放資訊及控制播放，不會讀取 Google 密碼或匯出 Cookie。音樂網站改版後可能影響歌名和上一首、下一首控制，屆時仍可用網頁原本的控制項。

## 使用外部瀏覽器

1. 在 Chrome 或 Edge 開啟 https://music.youtube.com/ 並播放音樂。首次測試請先暫停其他影音分頁。
2. 開啟 FloatLyrics，確認上方顯示的歌名。預設跟隨 Windows 目前的媒體工作階段。若抓錯播放器，請右鍵選「媒體來源」，選擇「只跟隨 Chrome」或「只跟隨 Microsoft Edge」。瀏覽器沒有提供網站網址時，無法區分同一瀏覽器的音樂與一般影片。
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

## v0.5.0 歌詞快取與設定

- 右鍵選「歌詞與同步」→「歌詞快取」，可查看磁碟用量和記憶體裡的歌曲數量。選「清除磁碟與記憶體快取」會保留正在顯示的歌詞、個人設定與瀏覽器登入狀態。
- 優先使用記憶體中最近的 100 首歌詞，再查本機檔案。磁碟上限 50 MB（50,000,000 位元組，按歌詞 JSON 檔案大小計算），啟動及寫入時優先移除最久沒用的歌詞。這個上限不包含檔案系統額外空間、Chrome、Edge 或 WebView2 的資料。
- 重播時不重寫歌詞內容。正常結束時，每個重複使用的檔案最多更新一次使用時間，供下次啟動排序。手動重新查詢會略過兩層快取。
- 連續更改設定會在操作停止約 2 秒後合併儲存。正常結束程式前會先儲存未寫入的變更，強制終止可能遺失最後的調整。

## 資料與移除

外部模式從 Windows GSMTC 讀取媒體資訊，不讀取 Google 密碼或 Cookie。未命中快取時，會把目前媒體的標題、演出者透過 HTTPS 傳給 [LRCLIB](https://lrclib.net/docs) 搜尋。這可能包含非音樂的影片標題。專輯與長度只在本機比對。設定和歌詞存在 %LOCALAPPDATA%\FloatLyrics，清快取不會刪除設定。

登入啟動預設關閉。若已開啟，移動或刪除 EXE 前先在選單取消，再結束程式。刪除 EXE 和上面的資料夾即可完整移除。

## 開發與驗證

使用 Rust 1.90.0、windows-rs、Win32、Direct2D、DirectWrite、WIC 與 WinHTTP。獨立工作執行緒接收媒體通知及查詢歌詞，播放中每 8 秒、閒置每 30 秒補查一次媒體狀態。只在下一行到達或顯示內容改變時更新，隱藏時停用換行計時。快取使用本機 JSON 檔案。

在 Windows x64 安裝 Rust MSVC 工具鏈、Visual Studio C++ Build Tools 和 Windows SDK 後執行下列指令。

```powershell
cargo test --locked
cargo build --locked --release
Start-Process .\target\release\floatlyrics.exe -ArgumentList '--smoke-test' -PassThru -Wait | Select-Object ExitCode
```

另以 --player-test 參數測試內建 WebView2 視窗。測試頁面在本機建立 4 秒無聲 WAV，驗證媒體資訊傳回 Rust 並跳至第 2 秒，全程未登入 Google。Windows CI 另以獨立的暫存設定檔測試 Chrome 和 Edge，開啟本機 HTML 並確認視窗標題。這項測試不驗證 Google 帳號登入。視窗測試的正常結束碼為 0。它會建立透明視窗並切換三種背景不透明度與置頂，不連線播放器。GitHub Actions 在 main 推送和 PR 時建置。推送 v 開頭的版本標籤，或在 main 推送提交訊息恰為 Release vX.Y.Z 的版本提交後，會自動發行通過建置的 ZIP。每次建置另在 Windows 執行器量測無播放器時的閒置占用，結果記在 Actions 摘要。

選用的實際資料測試需將 LRCLIB 搜尋 Coldplay 的 Yellow 所得 JSON 檔案路徑指定給環境變數 LRCLIB_FIXTURE，再執行 `cargo test response_fixture -- --ignored`。資料檔不隨程式散布。

在自己的 Windows 裝置測試時，請依次檢查播放、暫停、快轉、切歌、置頂、背景 0%、穿透與還原。穩定播放及暫停各 5 分鐘後，可用工作管理員或 PowerShell 指令 `Get-Process FloatLyrics | Select-Object CPU,WorkingSet64,PrivateMemorySize64` 檢視資源。CPU 欄位是累計秒數，WorkingSet64 與 PrivateMemorySize64 單位是位元組。

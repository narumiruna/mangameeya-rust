# MangaMeeya Rust

[English](README.md) | [正體中文](README.tw.md) | [日本語](README.ja.md)

以 Rust 與 [GPUI Kit](https://github.com/longbridge/gpui-kit) 完整改寫的離線漫畫閱讀器，同時支援 **Windows 與 macOS**。
閱讀可離線使用；可選的新版本檢查會連線至 GitHub。
介面直接由 GPU 繪製，不使用 Tauri、WebView、TypeScript 或 Node.js。

## 功能

- 開啟圖片、圖片資料夾、ZIP/CBZ 與 RAR/CBR；支援子資料夾與自然排序。
- English、日本語、正體中文介面，可在偏好設定即時切換並自動儲存。
- 單頁、雙頁跨頁、垂直連續頁面，以及右向左／左向右閱讀。
- 適合視窗、寬度、高度、原始尺寸，以及 10%–800% 縮放。
- EXIF 方向、90 度旋轉、亮度、對比、灰階與動畫圖片。
- 長圖片分割成 GPU textures，保留原始尺寸與解析度。
- 虛擬化縮圖列、檔案瀏覽器、最近開啟、每本書閱讀位置與書籤。
- 原生檔案選擇與儲存視窗、鍵盤、滾輪、畫面兩側點擊及全視窗拖放。
- 全螢幕、定時投影片及另存原始圖片。
- 單一主要閱讀視窗，另有獨立的偏好設定視窗。再次啟動會將新路徑交給現有閱讀視窗，即使偏好設定正在使用中也一樣；macOS 支援 Finder 的文件開啟事件。
- Windows 安裝程式與 macOS app bundle 均宣告圖片及漫畫檔案關聯。

來源圖片不會被修改；另存操作會拒絕覆寫本書的來源檔案，包括 symlink 與 hard link。
加密 RAR 會顯示錯誤，不會要求或保存密碼。
每頁原始資料限 128 MiB；解碼限 32 megapixels。動畫另限 256 frames 與合計 128 MiB 的解碼資料。
圖片資料由 Rust 直接載入，不經過 Base64 或 WebView IPC 傳輸。
載圖在背景執行。離開可見區的圖片會從 CPU cache 與 GPU atlas 釋放；連續頁面的尺寸資料會保留，以維持捲動位置。

## 執行

安裝 [Rust](https://rustup.rs/)。`rust-toolchain.toml` 固定 Rust 1.99.1；GPUI Kit 版本與其 GPUI snapshot 由 `Cargo.lock` 固定。

### Windows

需要 Windows 10／11、支援 DirectX 11 的 GPU，以及 Visual Studio Build Tools 的 **Desktop development with C++** 工作負載與 Windows SDK。

```powershell
cargo run --locked
cargo run --locked -- "C:\Comics\book.cbz"
```

不需要 WebView2 Runtime 或 Node.js。

### macOS

支援 macOS 12 以上的 Apple Silicon 與 Intel Mac。從原始碼建置需要完整 Xcode 與 Metal compiler，不只 Command Line Tools。
若 Xcode 尚未完成首次啟動或 Metal component 安裝，先在 Xcode 完成設定；以下命令不會代替使用者接受授權或開啟安裝提示。

```sh
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
xcrun --sdk macosx metal --version
cargo run --locked
cargo run --locked -- /path/to/book.cbz
```

## 操作

| 操作 | 按鍵 |
| --- | --- |
| 開啟漫畫／資料夾 | `Ctrl+O`／`Ctrl+Shift+O` |
| 另存原始圖片／關閉漫畫 | `Ctrl+S`／`Ctrl+W` |
| 檔案瀏覽／返回上一層 | `Backspace` |
| 開啟選取的檔案或資料夾 | `Enter`、雙擊 |
| 重新整理檔案瀏覽 | `F5` |
| 下一頁／上一頁 | `Space`、`PageDown`／`PageUp` |
| 依閱讀方向翻頁 | `←`、`→` |
| 捲動閱讀區 | `↑`、`↓`、滑鼠滾輪 |
| 第一頁／最後一頁 | `Home`／`End` |
| 單頁／雙頁、連續頁面、閱讀方向 | `S`、`C`、`D` |
| 適合視窗／寬度／高度／原尺寸 | `F`／`W`／`H`／`1` |
| 放大／縮小／100% | `+`／`-`／`0` |
| 旋轉 | `[`／`]` |
| 新增書籤／跳至書籤 | `B`／`Shift+B` |
| 投影片／縮圖／側欄 | `P`／`T`／`Tab` |
| 全螢幕／離開全螢幕 | `F11`／`Escape` |

macOS 同時支援 `Command+O`、`Command+Shift+O`、`Command+S`、`Command+W`、`Command+Q`、`Command+,` 與 `Control+Command+F`。
一般滾輪只捲動，不直接翻頁；按住 `Ctrl` 使用滾輪可縮放。

單頁與雙頁模式下，將滑鼠移到閱讀區的左側或右側邊緣（各占寬度的 12%）。只有能翻頁的一側會顯示箭頭。點擊該區域內的任意位置即可翻頁。

### 書籤

每本書有一個書籤。第一次按工具列的書籤按鈕會設定書籤。已有書籤時，按鈕會先開啟選單，讓你跳回書籤、更新到目前頁面或刪除書籤。只開啟選單不會改動書籤。選單開啟時，投影片會暫停翻頁，以免更新到其他頁面。

按 `B` 可直接設定或更新書籤；按 `Shift+B` 或選擇「書籤 → 跳至書籤」可返回；選擇「書籤 → 刪除本書書籤」可移除。

新設定的資料夾書籤會記住來源圖片，不只記住頁碼。變更「包含子資料夾」或自然排序後，仍會返回同一張圖片。重新開啟資料夾時，若圖片已刪除或被排除，程式會顯示錯誤並保留書籤，不會跳到另一張圖片。還原圖片或子資料夾設定，再重新開啟資料夾，即可再次使用。圖片重新命名或移動後，需要重新設定書籤。封存檔書籤仍使用原有的頁碼行為。

舊書籤仍可讀取。由於舊設定沒有來源圖片識別資料，在重新設定書籤前，仍保留頁碼行為。

### 檔案側欄

「檔案」與其他分頁、收合按鈕共用一列。瀏覽檔案樹不會切換中央畫面或暫停投影片。「閱讀中」標示目前開啟的書籍，書名顯示在狀態列，不再重複顯示於側欄底部。

- 點擊箭頭可展開或收合資料夾。多個分支可同時展開，縮排線標示層級。點擊資料夾名稱即可進入，檔案樹會標示目前資料夾。
- 單擊檔案只會選取。勾號表示選取項目，外框表示鍵盤焦點。雙擊檔案或在焦點所在的檔案列按 `Enter` 即可開啟。
- 底部按鈕開啟的是**選取的檔案**，不跟著焦點移動。「閱讀 02.zip」開啟該封存檔；「從 03.png 開始」開啟圖片所在的資料夾，並直接跳到這張圖片。未選取檔案，或選取的檔案因篩選或收合而隱藏時，按鈕會停用。
  - 選取符號連結時，按鈕顯示連結名稱，並依目標檔案的類型決定要開啟封存檔，還是從指定圖片開始閱讀。
- 若「更多」中有「閱讀本資料夾的圖片」，可用來閱讀目前資料夾的圖片。此操作依照「包含子資料夾」設定，不合併封存檔。

點擊路徑中的上層資料夾即可前往，用「⋯」選取省略的層級。選擇「編輯資料夾路徑」可輸入路徑（含 Windows 磁碟與 UNC 路徑）。按 `Enter` 前往，按 `Escape` 取消。路徑無效時會保留原位置，可修正後重試。

- 檔案樹只有一個根目錄。「上層」在樹內選取父資料夾；移至根目錄上方時會變更根目錄。在檔案系統根目錄停用此操作。「返回」恢復前一個側欄位置、選取、篩選與捲動位置，最多保留 32 個先前位置。
- 「定位目前書籍」清除篩選、載入並展開來源的上層路徑，將焦點移至書籍列。來源不在樹內時，以其所在資料夾作為新根目錄。若需顯示隱藏項目，會啟用顯示並提示。
- 「篩選名稱」欄內標示「限已載入」。篩選範圍包含已收合分支中載入的項目，不會掃描尚未瀏覽的資料夾。清除篩選後恢復原本的展開狀態。切換資料夾會清除篩選，按「返回」可還原。
- 長檔名縮短時會保留副檔名和能區分相似檔名的部分。將游標移到檔名上可查看完整路徑。
- 眼睛圖示表示是否顯示隱藏項目。點擊可切換顯示點號開頭的項目，以及 Windows 上具有 Hidden 或 System 屬性的項目。此設定與檔案樹狀態只保留於本次使用期間。

在檔案樹中，`↑`／`↓` 和 `Home`／`End` 只移動焦點，不改變選取項目。在資料夾列按 `Enter` 可進入該資料夾。`→` 展開資料夾或移至第一個子項目，`←` 收合或移至父資料夾。因篩選而展開的分支會保持展開，直到清除篩選。焦點在檔案側欄的文字輸入欄以外時，`Backspace` 和 `Alt+↑` 可移至上層。

### 中央檔案瀏覽

閱讀中按 `Backspace`，只把中央畫布改成黑底封面網格；上方工具列和左右面板維持原位，檔案瀏覽器的底列會常駐。選取檔案後按 `Enter` 或雙擊開書。資料夾會進入下一層；「檔案 → 閱讀此資料夾」才會閱讀中央目錄中的圖片。`Escape` 先關閉作用中的浮層，再返回目前書籍，最後才退出全螢幕。搜尋輸入保留正常文字編輯操作。

閱讀與瀏覽之間保留搜尋、排序、選取與捲動位置，以及書籍的頁碼、縮放、濾鏡與頁內位置。瀏覽時暫停投影片並停用閱讀控制。右側「瀏覽」分頁可調整封面大小、檔名與中繼資料顯示；這些瀏覽偏好不跨次啟動儲存。

在 **偏好設定 → 一般設定 → 檔案瀏覽** 選擇「排序後捲動位置」：

1. **保留捲動錨點**（預設）：跟隨頂端列的同一項目並保留列內位移，不一定是選取的書。
2. **回到頂端**：顯示第一列，列內位移為零。
3. **保留捲動偏移量**：維持距離列表頂端的捲動距離，並限制在有效捲動範圍內。

選項會儲存，於下次手動排序、變更升降冪、切換資料夾優先或洗牌時套用。變更此選項不會移動目前畫面。搜尋、重新整理、調整視窗大小與閱讀後返回仍維持原有行為。排序、搜尋與網格顯示選擇仍只在目前視窗保留。非預設值以 `top` 或 `offset` 儲存在 `preferences.browser_sort_scroll`；預設的 `anchor` 省略不寫入。降級至不支援此欄位的舊版前，先關閉程式並備份 `settings.json`，再只從工作副本移除 `preferences.browser_sort_scroll`。保留其他偏好與所有閱讀資料。

提供自然／文字名稱、修改／建立時間、大小、類型、已知頁數、已知閱讀進度、最近開啟與固定隨機順序。資料夾優先不受升降冪影響；未知值永遠置後。頁數只取已開書籍或可見封面索引，排序不掃描整個書庫。「最近開啟」不是最後閱讀時間。

預設網格只顯示封面與兩行檔名，不顯示 metadata。空間足夠時，標頭將目前資料夾、可點擊的上層路徑、結果數量、搜尋、排序與重新整理合併為單行；窄視窗使用兩行，讓控制項仍可操作。點「⋯」可選擇未直接顯示的上層資料夾。升降冪與「資料夾優先」可在排序選單調整；只有隨機排序顯示洗牌。按上方閱讀按鈕或 `Escape` 返回原書籍。

封面會區分等待、載入中、不支援與失敗；tooltip 保留完整檔名、顯示路徑與失敗原因。只請求可見列與附近列的封面，可見項目優先，最多 2 個實際工作、32 MiB retained-pixel cache；這不是整個程序的記憶體上限。密集高 DPI 網格會降低封面解析度以符合快取預算。資料夾封面只取第一層的第一張圖片。自動 ZIP／CBZ 封面支援 classic、單卷、Stored／Deflated，包含超過 64 MiB 的封存檔；以有限範圍讀取 footer 與 index，最多 4096 項、2 MiB combined metadata，選定的壓縮 member 最多 64 MiB，並保留既有解碼限制與 128 MiB 輸出上限。RAR／CBR、ZIP64、不支援的結構或超限 member 會顯示原因，不影響手動開書。按 `F5` 可重試並清除舊封面與頁數；不會修改來源漫畫。

### 工具列與面板

閱讀器只有一列常駐工具列。從左上角的「主選單」可開啟「檔案」、「檢視」、「縮放」、「移動」、「書籤」、「工具」與「說明」子選單。macOS 仍可使用原生選單列。

點選工具列圖示可直接切換到單頁、雙頁或連續模式。將游標移到圖示上可查看模式名稱。重複選取目前模式不會切換至其他模式。切換模式會保留目前的適應方式或自訂縮放；`S`、`C` 仍保留既有切換行為。
按 `F11` 進入全螢幕閱讀。上方工具列維持常駐，左右面板保留原本的開關狀態。將滑鼠移到畫面下緣、輕觸下緣，或用鍵盤將焦點移到底列的控制項，即可叫出底列，不會推動書頁。編輯頁碼、拖曳進度條或查看頁面資訊時，底列會保持顯示。發生錯誤時，底列會自動顯示。按 `Esc`、點擊漫畫或翻頁即可收起底列，再次叫出時仍能查看錯誤訊息。離開全螢幕後，底列恢復常駐。

介面使用 GPUI Kit、ActiveTheme 與 Lucide icons，跟隨系統切換淺色或深色外觀，兩者都採用中性色。

左右面板可獨立顯示或隱藏。拖曳邊界可調整完整側欄與右側面板的寬度。下次啟動時會恢復兩側的顯示狀態與偏好寬度。

- 開書後，「縮圖」預設以固定寬度 80 logical px 的縮圖列顯示。將游標移到縮圖上可查看完整檔名。只有設了書籤的那一頁會在頁碼旁顯示書籤圖示。目前頁面的縮圖以側線和淡底標示。雙頁模式下，側線會連接正在閱讀的兩頁。
- 按縮圖列頂端的展開按鈕可開啟完整側欄（216–320 logical px），包含「檔案」、「縮圖」（頁碼與檔名）及「最近」分頁。未開書時，側欄維持完整寬度。
- 按收合按鈕或 `T` 可返回縮圖列。按 `Tab` 可隱藏或顯示側欄。重新啟動後開書時，「縮圖」會恢復為窄版縮圖列。
- 右側「閱讀工具」預設隱藏；若先前已儲存為顯示，則仍會顯示。此面板有三個分頁：
  - **瀏覽**：封面大小、檔名顯示與行數，以及中繼資料顯示。
  - **影像**：亮度、對比、灰階、旋轉與「重設濾鏡」。重設濾鏡只重設亮度、對比與灰階，不重設旋轉或閱讀偏好。
  - **播放**：投影片播放／暫停及 1–120 秒間隔。

切換右側工具分頁不會重設數值或未送出的輸入；目前分頁不跨次啟動儲存。
「包含子資料夾」位於 **檔案 → 開啟選項**，沿用 `recursive_folder`；變更只影響下次開啟，不重新載入目前漫畫。

### 偏好設定視窗

從工具列的「偏好設定」、**工具 → 偏好設定** 或平台原生 Preferences 入口開啟。macOS 也可按 `Command+,` 開啟。
偏好設定視窗最多只能開啟一個；重複開啟會啟用現有視窗。
這是可調整大小的獨立一般視窗，不會阻擋閱讀視窗操作。
初始大小為 560 × 520 logical px，最小為 440 × 360，支援垂直捲動；大小、位置及開啟狀態不會儲存。
開啟或關閉時，不會變更閱讀面板的顯示狀態、寬度、目前工具分頁、已開啟的漫畫或閱讀狀態。

- **閱讀**：記住閱讀位置、閱讀方向，以及黑色、深灰或紙色的閱讀背景。背景只套用於閱讀區。在任一視窗變更閱讀方向，兩邊控制項都會同步；重複選取目前方向不會變更。
- **一般設定**：語言、啟動時繼續上次閱讀、檔案瀏覽捲動行為，以及損壞設定的備份與重設。
- **新版提醒**：已安裝版本、檢查狀態、「啟動時檢查新版」、手動「檢查新版」，以及有較新穩定版時的「開啟下載頁」按鈕。

變更會自動儲存並立即生效；但捲動行為於下次手動排序套用。變更此選項本身不會移動目前畫面。視窗中沒有「儲存」或「套用」按鈕。儲存錯誤會顯示在偏好設定中。
焦點位於偏好設定時，按 `Escape` 或 `Ctrl+W` 只會關閉該視窗；macOS 的 `Command+W` 與 Windows 的 `Alt+F4` 也相同。漫畫仍保持開啟，程式不會結束。
偏好設定使用中不會觸發閱讀器的翻頁或縮放快捷鍵。**檔案 → 關閉漫畫** 仍會關閉漫畫，而非偏好設定。
關閉閱讀視窗或選擇「結束」會關閉兩個視窗並結束程式；macOS 的 `Command+Q` 也會結束程式。

### 啟動時繼續上次閱讀

直接啟動 App 時，預設會開啟最近一本漫畫，回到上次儲存的頁面。若要改為顯示瀏覽畫面，請在 **偏好設定 → 一般設定** 關閉「啟動時繼續上次閱讀」。自動續讀也需要開啟「記住閱讀位置」。

以檔案或資料夾啟動時，指定的項目優先。若最近一本漫畫沒有儲存頁碼，會顯示瀏覽畫面；若漫畫已移走或無法開啟，會顯示錯誤，不會改開其他漫畫。「清除歷史」會取消尚未完成的自動續讀，直到再次開啟漫畫前都不會自動續讀。不會取消指定的開檔請求，也不會刪除已儲存的頁碼。

只有在關閉續讀時，才會寫入 `preferences.resume_on_startup: false`。若要使用不支援此設定的舊版，請先退出 App 並備份 `settings.json`，再從工作副本的 `preferences` 移除 `resume_on_startup`。保留閱讀位置、書籤和其他設定。

### 新版提醒

「啟動時檢查新版」預設啟用。程式每次完整啟動只檢查一次，不會定期檢查。再次啟動若只是將路徑交給現有閱讀視窗，不會重複啟動檢查。在 **偏好設定 → 新版提醒** 取消勾選，即可停用自動檢查；手動檢查仍可使用。

在偏好設定按「檢查新版」可手動檢查。**說明 → 檢查新版** 與原生應用程式選單的相同命令會開啟偏好設定並開始檢查。若有較新的穩定 SemVer 版本，偏好設定會顯示「開啟下載頁」按鈕，閱讀器也會顯示不阻擋操作的通知橫幅。關閉橫幅只會隱藏本次檢查的通知；若啟動檢查仍啟用，下次啟動程式會再次檢查。網路錯誤不會中斷閱讀；檢查狀態與錯誤會顯示在偏好設定。

檢查只使用 `https://api.github.com/repos/narumiruna/mangameeya-rust/releases/latest`，不使用認證資料。請求會在 `User-Agent` 標示程式版本、驗證 TLS、限制總逾時約 10 秒，並限制 JSON 回應大小。不會通知預先發行版。

程式不會下載或安裝發行檔案。只有使用者按下「開啟下載頁」時，才會在瀏覽器開啟固定的 [GitHub Releases 頁面](https://github.com/narumiruna/mangameeya-rust/releases)。請手動下載並安裝；首次支援這項通知的版本也需要手動安裝。套件簽署維持不變；updater SDK 研究仍暫緩。

### 開發者模式與 Pi

在偏好設定開啟「開發者模式」，預設關閉。旗標另存於 `settings.json` 同層的
`developer-mode.json`，不改變閱讀設定。Log 僅保留在記憶體，從模式開啟時開始擷取；
關閉後清除 log 並停止本機服務。已儲存的開啟旗標會在下次啟動建立新的未配對服務。

1. 在本專案目錄啟動 Pi，信任專案內的 `.pi/extensions/mangameeya-dev/index.ts`。
   若 Pi 已啟動，使用 `/reload` 載入 extension。
2. 在預期的 Pi session 執行 `/mangameeya-connect`。Pi 會探索本機 App；若找到多個，先選擇目標。
   在 App 檢查要求端 workspace 與 session，按「允許」才完成配對；「拒絕」或 Escape 取消。
   若無法探索，可在偏好設定點「複製 Pi 連線指令」，將完整指令貼到 Pi，作為手動備援。
3. 配對後，點偏好設定的「選取介面元素」或閱讀視窗工具列的準星 icon，移動游標標示目標，點選後輸入回饋。
   選取不會執行原本的控制項動作。
4. 確認元素與內容預覽後傳送。Enter 換行，Ctrl/Cmd+Enter 或「傳送至 Pi」送出；
   Escape 取消。文字上限為 8 KiB。
5. Pi 將其視為一般使用者訊息，先查程式碼與 log、評估要求，再依正常權限修改與驗證。
   Pi 忙碌時排為 follow-up，不中斷目前工作；結果在 Pi 查看。

Extension 提供 `mangameeya_logs`（嚴重程度、模組、文字篩選及有上限的游標分頁）
與 `mangameeya_status`。可用 `/mangameeya-disconnect` 或偏好設定按鈕中斷連線；
重連後，既有草稿須重新確認目的地才能傳送。

服務僅綁定 `127.0.0.1`。`~/.mangameeya/developer/` 下的探索紀錄只含連線位置與版本等資訊，
不含 token 或回饋。探索配對僅在 App 允許後授權該連線；60 秒未回應即失效。
顯示的 workspace 與 session 由要求端提供，僅允許你預期的 Pi session。
手動備援仍使用短效、一次性 token，不需再次允許。Pi 與 App 必須共用 home directory 與本機網路命名空間才能探索，
不要為了 WSL 或 container 改成對外監聽，也不要分享手動連線指令。切換 Pi session 會撤銷連線。
配對不能防止同一 OS 帳號下的惡意程式。

診斷與元素資訊不包含漫畫圖片、檔名、完整路徑、輸入值或任意子元素文字；主動傳送的回饋文字及要求查詢的
診斷可能送到 Pi 的模型供應商。Log 最多 5,000 筆／8 MiB，傳輸與佇列也有容量限制。
「已交給 Pi」不代表之後的輸入處理、模型執行或修改成功；傳送結果不明時不自動重送，請先查看 Pi。
關閉模式不能撤回已交出的要求。

可選取閱讀指令、主要內容區域、browser 項目與控制項、Files 列及偏好設定選項。動態項目使用匿名 ID；
區域 fallback 會明確標示。未註冊的遮擋式 popup、framework scrollbar 內部元件、
OS 標題列與原生檔案對話框不提供精確元素選取。

已驗證 Pi 1.6.0 與 Bun 1.3.14。Extension 測試：
`bun test ./.pi/extensions/mangameeya-dev/`。非互動式 `smoke.ts` 的最後一個參數為本機 Pi package
目錄，使用本機 stub provider，不呼叫付費模型。原生 API 驗證方式見
[production probe](crates/app/examples/support/developer_probe-production/README.md)。

### 縮放與頁碼

工具列的「縮放」按鈕先顯示目前模式，再以較淡的文字顯示實際縮放比例。按一下可開啟 Popover，切換適合視窗、寬度、高度或原始尺寸，也可輸入百分比或使用 `−`／`+` 調整。

- 百分比以目前頁面為準；雙頁尺寸不同時，兩頁的比例可能不同。載圖尺寸尚未取得時顯示 `—`。
- 手動輸入、放大／縮小或 `Ctrl`＋滾輪會切換為「自訂縮放」。放大／縮小與滾輪以目前實際比例計算，手動輸入則套用指定比例。手動縮放限 10%–800%；自動適應的比例不受此範圍限制。
- 輸入百分比後按 `Enter` 套用並關閉 Popover。選擇適應方式也會關閉；`−`／`+` 可連續調整。按 `Escape` 或點擊外部可關閉而不套用未送出的輸入。

底部左側平時顯示書名。操作成功後會顯示確認訊息，實際換頁後才恢復書名。預覽或取消試翻會保留確認訊息。翻頁不會清除錯誤訊息。

翻頁按鈕之間會顯示目前頁碼與總頁數。同時顯示兩頁時，頁碼會以範圍表示，例如 `12–13 / 24`，只有起始頁碼可編輯。書末只剩一頁時，會顯示 `24 / 24`。

由右向左閱讀時，左邊是「下一頁」，右邊是「上一頁」，往左拖曳進度條可往後讀。由左向右閱讀時，兩個按鈕對調，往右拖曳可往後讀。切換方向不會改變目前頁碼。

將滑鼠移到進度條上，即可預覽縮圖與頁碼。拖曳時只更新預覽，主畫面和已儲存的閱讀位置都會留在原頁。放開滑鼠才跳頁，放開前按 `Esc` 可取消。進度條取得鍵盤焦點時，可用方向鍵試翻，按 `Enter` 跳頁或按 `Esc` 取消。

底部另有閱讀進度與頁面資訊。縮放和面板開關位於上方工具列。
按右下角的「頁面資訊」可查看頁碼、檔名、圖片尺寸和來源檔案大小。雙頁模式會從起始頁依閱讀順序列出兩頁；單頁、連續模式或只剩末頁時只列目前頁面。將游標移到長檔名上可查看完整檔名。資訊尚未取得時顯示「未取得」。換頁時更新資訊，關閉或替換漫畫時關閉浮層並清除舊資料。
進度條旁只顯示百分比，算法是將起始頁碼除以總頁數，再四捨五入為整數百分比。例如 `12–13 / 24` 顯示 `50%`，無障礙標籤則是「閱讀進度 50%」。未開啟漫畫時顯示空狀態並停用頁碼導覽。

第一次點選頁碼會全選數字，再點一次可移動游標。修改雙頁的起始頁碼時，第二頁的頁碼會暫時隱藏。按 `Enter` 跳頁；按 `Esc` 或離開欄位會還原目前頁碼，不會跳頁。

投影片間隔在按下 `Enter` 或離開欄位後套用。

## 語言

在 **偏好設定 → 一般設定 → 語言** 選擇 **English**、**日本語** 或 **正體中文**。
選擇會立即生效，並以 `preferences.language` 儲存於 `settings.json`
（`en`、`ja` 或 `zh-Hant`）。預設使用英文；舊設定未包含此欄位時也相同。
兩個視窗會立即更新。選單、控制項、工具提示、無障礙標籤與閱讀器訊息會使用所選語言。
檔案名稱與技術錯誤詳細資料維持原樣。原生檔案對話框的控制項使用作業系統語言。
GPUI 元件文字會使用對應的 locale；GPUI 未提供的元件字串（包括日文文字編輯選單）會改用英文。

## 本機資料

閱讀偏好、閱讀位置、最近開啟與書籤存於使用者的 `settings.json`，以暫存檔及 atomic replacement 儲存。
既有設定無需轉換。預設的瀏覽捲動行為不會新增 JSON 欄位。

- Windows：`%APPDATA%\MangaMeeya\MangaMeeya Rust\config\settings.json`
- macOS：`~/Library/Application Support/org.MangaMeeya.MangaMeeya-Rust/settings.json`

實際路徑由 `directories::ProjectDirs` 決定。
新版提醒的 `check_on_startup` 布林值另存於相同設定目錄的 `release-notifications.json`。此檔案讀取或驗證失敗時，會停用自動檢查，並在 **偏好設定 → 新版提醒** 顯示錯誤；手動檢查仍可使用。更新檢查不會變更書籍資料或 `settings.json`。

設定檔損壞時會保留原檔並顯示錯誤；可在「偏好設定 → 一般設定」按「備份並重設設定」，先保留 `settings.json.corrupt-*` 再重設。
舊版 WebView local storage 不會被讀取、刪除或自動遷移。
單一程序的 lock 與經驗證的 loopback endpoint 也位於此目錄，關閉程式會移除 endpoint。

### 書籤資料與降版

`bookmarks` 保留原有的數字格式。新的資料夾書籤另存可選的 `bookmark_images` 資料，包含儲存的索引與無損原生圖片路徑。內容為空時不寫入此欄位。既有設定無需轉換即可讀取。

使用不支援此欄位的舊版前，請先關閉程式並備份 `settings.json`，再從工作副本移除頂層 `bookmark_images`。保留 `bookmarks`、`positions`、`recent` 與所有偏好。數字書籤仍可使用，但不再追蹤圖片身分。不要重設整份設定。

### 面板設定與降版

面板偏好存於 `preferences.panel_layout`，寬度以整數 logical px 儲存：

| 欄位 | 預設值 | 規則 |
| --- | --- | --- |
| `sidebar_width` | `224` | 僅適用於完整側欄，限制至 216–320 logical px |
| `inspector_width` | `256` | 限制至 240–360 logical px |
| `inspector_visible` | `false` | 右側閱讀工具的顯示狀態 |

左側顯示狀態仍使用既有的 `preferences.sidebar`，不需新增設定鍵。舊設定缺少 `panel_layout` 或部分子欄位時，使用預設值。
只有完成拖曳且寬度確實變更時才儲存。窄視窗會先限制右側、再限制左側的實際寬度，中央至少保留 280 logical px；這不會覆寫偏好寬度，放大視窗後會恢復。

舊版程式會拒絕新增欄位。降版時：

1. 關閉程式，先備份 `settings.json`。
2. 降版至本次桌面介面改版前、已支援三語系的基準版本時，只從降版用的工作副本移除 `preferences.panel_layout`；保留 `preferences.language` 及其他既有欄位。
3. 只有降版至尚未支援三語系的更舊版本時，才另外移除 `preferences.language`。

不要刪除最近開啟、閱讀位置、書籤或其他偏好，也不要為降版重設整份設定。

## 檢查

在 macOS 執行前先設定上述 `DEVELOPER_DIR`。

```sh
cargo fmt --all -- --check
cargo test --workspace --locked --all-features
cargo clippy --workspace --locked --all-targets --all-features -- -D warnings
cargo test --locked -p mangameeya-rust --test rendering
```

若只要測試媒體處理函式庫、不建置 GPUI Kit，請執行 `cargo test --locked -p mangameeya-media`。

一般測試涵蓋封存檔、排序、安全限制、匯出、設定、EXIF、動畫、閱讀狀態、launch IPC 及 GPUI 控制項互動。
`rendering` 使用正式 `ReaderView`，操作原生鍵盤與滑鼠事件。在 macOS 會以真實 Metal renderer 檢查像素，將圖片寫入 `target/ui-smoke/`，不需要螢幕錄製權限。
Windows 的同一測試使用原生 text system 檢查互動；不宣稱有 Metal 或離屏 GPU 渲染。

## 打包

### Windows NSIS

另外安裝 NSIS，再執行：

```powershell
pwsh -NoProfile -NonInteractive -File packaging/windows/build.ps1
```

輸出：`target/release/bundle/nsis/*-setup.exe`。
安裝只寫入目前使用者的目錄與 HKCU。檔案關聯加入 **Open With**，不變更既有預設程式；解除安裝保留閱讀資料。

### macOS app、ZIP 與 DMG

```sh
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
  bash packaging/macos/build.sh
# 指定 Intel build 前先安裝 target：
rustup target add x86_64-apple-darwin
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
  bash packaging/macos/build.sh x86_64-apple-darwin
```

輸出：`target/release/bundle/macos/<target>/`。
套件包含 `.app`、ZIP 與 DMG，並使用 ad-hoc signing 驗證本機完整性。這不是 Developer ID signing，也未 notarize；公開發行前仍需由帳號持有人簽署及 notarize。

## CI 與驗證範圍

`.github/workflows/ci.yml` 在 Linux x64、Windows x64、macOS arm64 與 macOS x86_64 檢查 Rust 格式、測試、production UI 互動與 Clippy。
Linux 使用 headless layout 與原生文字系統，不驗證 GPU rendering，也不產生安裝套件。
Windows 與 macOS 另建置並上傳原生套件；macOS 也驗證 Metal rendering。
Windows job 另以 silent install／uninstall 測試全部 11 個檔案關聯及預設關聯保留行為。
請以實際 workflow 結果判定各平台的安裝測試狀態；本機 cross-check 不等於 Windows 執行或安裝驗證。
完整驗證記錄與尚未執行的平台檢查見 [驗證記錄](docs/verification.md)。

版本發布使用 [changenote](https://github.com/narumiruna/changenote) 與 `.github/workflows/release.yml`。
合併變更前加入 [release note](.changenote/README.md)；合併產生的 Release PR 後，工作流程會驗證指定 commit、建立 GitHub Release，並附上三平台安裝套件。
啟用前需允許 Actions 建立 PR；操作、重試及簽署限制見 [發布流程](packaging/README.md#release-workflow)。

## 結構

- `crates/media/src/book.rs`：圖片、資料夾、ZIP／RAR、目錄瀏覽與安全匯出。
- `crates/app/src/reader.rs`：閱讀狀態、導航與版面計算。
- `crates/media/src/imaging.rs`：受限解碼、EXIF、動畫與像素處理。
- `crates/app/src/settings.rs`：使用者設定、atomic save 與損壞資料保護。
- `crates/app/src/i18n.rs`：English、日本語與正體中文的完整介面翻譯及安全參數替換。
- `crates/app/src/instance.rs`：單一程序與經驗證的 launch forwarding。
- `crates/app/src/ui.rs`、`crates/app/src/ui/tests.rs`：GPUI Kit 視窗、背景載入、texture tiles 與互動測試。
- `crates/app/tests/`：原生渲染測試；`crates/media/tests/`：封存檔測試資料。
- `packaging/`：原生套件；`tests/`：發布與更新元件檢查。

## 授權

本專案依 [GNU Affero General Public License v3.0](LICENSE) 授權。
GPUI Kit、GPUI 與 Lucide icons 保留各自的授權。MangaMeeya 名稱及原始應用程式相關權利屬各自權利人所有。

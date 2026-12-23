# Studio 版面與內建工具

第一次開啟時使用 `Studio` 版面。`Ctrl+Shift+L` 可切回上游的 `main` 版面。

## 功能對照 Orca

| Orca | 這裡 | 來源 |
| --- | --- | --- |
| Orchestrate Agents | 左下角「Orchestrate agents」：輸入目標，由一個 agent 分工、開 worktree、驗收 | 自製（`studio`） |
| 編排視覺化 | Agent Flow：即時顯示誰指派誰、訊息與模型 | [herdr-agent-flow](https://github.com/MarcozVD/herdr-agent-flow) |
| Built-in browser | Web tab：真正的 Chromium，人與 agent 共用 | [herdr-webtab](https://github.com/Stormxftw/herdr-webtab) |
| File editor | 編輯器：語法高亮、多游標、Markdown／PDF 預覽、變更標記 | [herdr-powertools](https://github.com/stefanoginella/herdr-powertools) |
| Git Integration、Review AI Output | Git 圖、stage／commit／push、分支、stash、並排 diff、行內評語、PR 與 CI 狀態 | herdr-powertools |
| GitHub issues | Issues 面板 | herdr-powertools |
| Quick open、搜尋 | Go To、Go to File、專案搜尋與取代 | herdr-powertools |
| Plugins | 左下角「Mods from GitHub」：搜尋、審閱、安裝、移除、分享 | 自製（`studio`） |
| Orca CLI | `herdr-portable` skill：讓 agent 操作視窗、終端與瀏覽器 | 自製 |

尚未涵蓋：手機 App、Slack／Linear bot、Design Mode（點選元素複製樣式）、排程、語音輸入、用量追蹤。見 [todo](../todo.md)。

## 快捷鍵

Windows／Linux 的預設。macOS 見 `keys.macos.json`，或在視窗內按 `Cmd+Shift+P`。

| 按鍵 | 動作 |
| --- | --- |
| `Ctrl+Shift+P` | 命令面板 |
| `Alt+E` | 編輯器 |
| `Alt+G` | Git 面板 |
| `Alt+O` | 開啟檔案 |
| `Alt+Shift+F` | 專案搜尋 |
| `Alt+P` | 前往 agent、分頁、終端 |
| `Ctrl+Shift+G` | Agent Flow |
| `Ctrl+Shift+Y` | 新的網頁分頁 |

若先前已有 `keys.json`，Herdr 不會改它。請用左下角按鈕、右上角按鈕或命令面板。

## 需要的程式

左下角扳手圖示「Agent control and tools」會列出缺少的程式與安裝指令。

| 程式 | 用途 |
| --- | --- |
| Git（Windows 需 Git for Windows） | Git 面板、編輯器、安裝 mod |
| ripgrep | 專案搜尋、開啟檔案 |
| Node.js 22 以上 | Web tab、Agent Flow |
| Chrome、Edge、Brave 或 Chromium | Web tab |
| GitHub CLI `gh` | Issues、PR、CI 狀態 |

## 更新

左下角第一個按鈕顯示目前版本。Herdr 每小時檢查一次本 repo 的 GitHub release。

1. 有新版時，按鈕變成 `Update vX.Y.Z`。按下後下載、核對 SHA-256、試跑新版，再替換檔案。
2. 完成後按鈕變成 `Restart`。按下重新開啟；終端持續執行。

任一步失敗都會還原舊檔。資料夾必須可寫入。

## Agent control

Herdr 每次啟動時，會為這台電腦上的 agent 安裝或更新 `herdr-portable` skill：

- Claude Code：`~/.claude/skills/herdr-portable`
- Codex、OpenCode、Pi 等：`~/.agents/skills/herdr-portable`

重新安裝或移除：左下角扳手圖示。永久關閉：在 `~/.config/herdr-app/settings.json` 設定 `"agent_control": false`。

## 安全

- mod 擁有與你相同的權限。安裝前的審閱畫面只列出程式碼用到的呼叫，**無法證明 mod 安全**。不認識的 repo 請先讀原始碼。
- 內建的社群 mod 固定在 `scripts/community-mods.json` 的 commit，不會自行更新。
- Web tab 的瀏覽器使用獨立 profile，並在 `127.0.0.1:9333` 開放給本機程式控制。不要在裡面登入不想讓 agent 使用的帳號。

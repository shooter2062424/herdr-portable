# Herdr Portable 使用說明

## 開始使用

1. 將 zip 完整解壓縮到要長期放置的資料夾。不要在 zip 內直接執行。
2. 開啟 app：

| 平台 | 開啟 |
| --- | --- |
| Windows x64 | `herdr-app.exe` |
| macOS（Apple Silicon） | `Herdr.app` |
| Linux x86_64／aarch64 | `./herdr-app`（需要桌面環境、Vulkan 驅動、glibc 2.35 以上） |

不需要另外安裝或啟動 herdr-core。內建工具與快捷鍵見 [studio.md](https://github.com/shooter2062424/herdr-portable/blob/main/docs/misc/studio.md)。

## 首次開啟的系統警告

程式沒有簽章。

- Windows SmartScreen：選「其他資訊」，再選「仍要執行」。
- macOS：在解壓縮後的資料夾執行 `xattr -dr com.apple.quarantine Herdr.app`，再開啟。

`SHA256SUMS` 附在 release 頁面，可用來核對下載的檔案。

## app 如何找到 core

依序使用第一個可執行的 herdr-core：

1. `settings.json` 的 `core` 設定
2. app 所在的資料夾
3. `PATH`、常見安裝位置

如果已經有 herdr-core 在執行，app 會直接連上它，不會再開第二個。**那一份若比 0.1.23 舊，重開機恢復功能要等它停止、改由 portable 版啟動後才有效**（重開機後自然如此）。

`hc` 指令也在同一個資料夾。要在任何終端使用它，請把該資料夾加入 `PATH`。

## 資料位置

「Portable」指免安裝，資料仍存放在使用者目錄，與一般安裝版共用：

| 內容 | Windows | macOS／Linux |
| --- | --- | --- |
| app 設定 | `%USERPROFILE%\.config\herdr-app` | `~/.config/herdr-app` |
| core 狀態 | `%LOCALAPPDATA%\herdr-core` | `~/.local/state/herdr-core` |
| resume hook | Claude Code 的 `settings.json` | 同左 |
| agent skill | `~/.claude/skills`、`~/.agents/skills` 內的 `herdr-portable` | 同左 |

## 更新

視窗左下角第一個按鈕會追蹤新版本。變成 `Update` 時按下即可，完成後按 `Restart`。終端持續執行。

也可以手動更新：關閉 Herdr，執行 `hc server stop`（會結束執行中的程式），再用新版覆蓋資料夾。

portable 版不送出使用統計。

## 移除

1. 在 `settings.json` 設定 `"resume_agents": false` 與 `"agent_control": false`，再開啟一次 Herdr。這會移除 Claude Code 的 hook 與 agent 的 skill。
2. 關閉 Herdr，執行 `hc server stop`。
3. 刪除資料夾。

若直接刪除資料夾，Claude Code 啟動時會找不到 hook 程式。此時請手動刪除 Claude Code `settings.json` 內 `args` 為 `["agent-hook"]` 的項目。

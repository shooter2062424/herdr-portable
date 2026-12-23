# 重開機後恢復 agent

想法源自 [Getting my agents back after a reboot](https://jankeesvw.com/blog/2026/getting-my-agents-back-after-a-reboot/)：用 Claude Code 的 hook 記下哪個終端在跑哪個 session，重開機後在同一個終端執行 `claude --resume <id>`。

## 流程

1. herdr-core 0.1.23 起，程式可以用 OSC 7577 告訴終端「如何恢復我」。Claude Code 目前不會自己說，所以由 Herdr 代它說。
2. Herdr 啟動時，在 Claude Code 的 `settings.json` 加入一個 `SessionStart` hook，執行 `herdr-app agent-hook`。其他設定不變。資料夾搬移後，下次啟動會更新路徑。
3. Claude Code 開始或切換 session 時，hook 以該 Claude 程序的名義回報 `claude --resume <session id>` 與所在資料夾。core 會驗證權杖，並確認該程序真的在這個終端裡。
4. 使用者離開 Claude 後，core 發現程序結束，自動捨棄記錄。
5. 重開機、core 當掉或終端遺失後，core 在原本的資料夾直接執行該指令。離開 Claude 後會回到 shell。

程式位置：`app/src/agent_resume.rs`。core 沒有修改。

## 各 agent 的支援

在 **Settings → Integrations** 可看到每個 agent 的狀態。

| Agent | 方式 | 驗證 |
| --- | --- | --- |
| Claude Code | Herdr 的 hook，自動安裝 | 替身程式，三個平台 |
| Gemini | Herdr 的 hook，在 Integrations 按 Install | 真的 Gemini CLI 0.74.1（Linux）；替身程式，三個平台 |
| Codex 0.176 以上 | Codex 自己回報；Windows 版不回報 | 真的 Codex 0.180.0（Linux） |
| Copilot | 自己回報 | 真的 Copilot CLI 1.0.129（Linux） |
| Pi 1.7 以上 | 自己回報 | 真的 Pi 1.11.0（Linux） |
| Qoder、oh-my-pi | 自己回報 | 只確認會回報（Qoder）或讀過原始碼（oh-my-pi） |
| Cursor、Antigravity、Grok | Herdr 的 hook，在 Integrations 按 Install | 依官方文件撰寫，未以真的程式驗證 |
| OpenCode、Amp、Goose、Kimi | 不支援 | |

hook 寫入的檔案：

| Agent | 檔案 |
| --- | --- |
| Claude Code | `~/.claude/settings.json` |
| Gemini | `~/.gemini/settings.json` |
| Cursor | `~/.cursor/hooks.json` |
| Antigravity | `~/.gemini/config/hooks.json` |
| Grok | `~/.grok/hooks/herdr-portable.json` |

只加入一筆項目，其他設定不變。檔案無法解析時不會改動，並在 Integrations 顯示原因。

Claude Code 以外的 hook 沒有提供程序編號，所以 `agent-hook` 往上找第一個不是 shell 的父程序，再以它的名義回報。

## 與原文的差異

| 原文（tmux、Linux） | 這裡 | 原因 |
| --- | --- | --- |
| 每個窗格一個 JSON 檔 | core 的終端記錄 | core 已會存檔，並隨終端刪除 |
| 比對 transcript 修改時間與關機時間 | core 追蹤程序是否還在 | 不依賴未公開行為，且適用 Windows、macOS |
| 把指令打進 shell | core 直接啟動程式 | 不會打進其他程式的輸入提示 |

`claude -p` 與 SDK 執行不會被記錄。

## 關閉

在 **Settings → Integrations** 關閉「Resume after a reboot」，所有 hook 立即移除。等同在 `settings.json` 設定 `"resume_agents": false`。自己會回報的 agent 不受影響。

## 限制

- 要開啟 Herdr（或執行任一 `hc` 指令）後才會恢復，不會在登入時自動啟動。
- Claude Code 需要 2.1.139 以上（hook 的 `args` 欄位）。
- **不要以系統管理員或 root 執行 Herdr**：core 基於安全，此時不會恢復程式。
- Windows 的恢復需要 PowerShell。
- 恢復時不帶原本的命令列參數，例如 `--dangerously-skip-permissions` 或 `--model`。
- 還沒有任何對話的 session 沒有內容可恢復，`claude` 會顯示找不到該 session。
- 遠端機器與 WSL 裡需要 hook 的 agent 不會恢復，因為 hook 只裝在執行 app 的系統。

# 重開機後恢復 agent

做法源自 [Getting my agents back after a reboot](https://jankeesvw.com/blog/2026/getting-my-agents-back-after-a-reboot/)：用 Claude Code 的 hook 記下哪個終端在跑哪個 session，重開機後在同一個終端執行 `claude --resume <id>`。

## 流程

1. Herdr 啟動時，在 Claude Code 的 `settings.json` 加入 `SessionStart`、`SessionEnd` hook，兩者都執行 `herdr-app agent-hook`。其他設定不變。資料夾搬移後，下次啟動會更新路徑。
2. Claude Code 開始 session 時，hook 在所在終端加上標籤 `hc.resume=claude --resume <session id>`。標籤由 core 存檔，重開機後仍在。
3. 使用者自行離開 Claude（`/exit`、Ctrl+C、登出）時，hook 移除標籤。
4. 重開機後開啟 Herdr，core 在原本的資料夾為每個終端開新的 shell。有 `hc.resume` 標籤的終端，等提示字元出現後輸入該指令一次，並移除標籤。shell 啟動時若有程式在提問（例如 `ssh-add` 要密碼），會等它結束。使用者若先開始使用該 shell，就不輸入指令。Claude 恢復後，hook 會再次加上標籤。

程式位置：`app/src/agent_resume.rs`（hook）、`core/crates/herdr-core/src/kept.rs`（輸入指令）。

## 與原文的差異

| 原文（tmux、Linux） | 這裡 | 原因 |
| --- | --- | --- |
| 每個窗格一個 JSON 檔 | core 的終端標籤 | core 已會存檔，並隨終端刪除 |
| 比對 transcript 修改時間與 `journalctl` 關機時間 | `SessionEnd` 的 `reason` | 不依賴未公開行為，且適用 Windows、macOS |
| 開機後執行一次的腳本與標記檔 | core 開新 shell 時觸發，用過即移除標籤 | 不需要額外的開機設定 |

`claude -p` 與 SDK 執行不會被記錄。

## 關閉

在 `~/.config/herdr-app/settings.json` 設定 `"resume_agents": false`，重新開啟 Herdr。

## 限制

- 要開啟 Herdr（或執行任一 `hc` 指令）後才會恢復，不會在登入時自動啟動。
- 只支援 Claude Code，且需要 2.1.139 以上（hook 的 `args` 欄位）。
- Claude 若當掉或被強制結束，而它的 shell 還在，下次重開機仍會恢復該 session。
- 恢復時不帶原本的命令列參數，例如 `--dangerously-skip-permissions` 或 `--model`。
- hook 安裝前就開著的 session 沒有記錄，需重新開啟一次。
- 還沒有任何對話的 session 沒有內容可恢復，`claude` 會顯示找不到該 session。
- 遠端機器上的終端不會恢復，因為 hook 只裝在執行 app 的機器。

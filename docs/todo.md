# Todo

細節文件放在 [misc/](misc/)。

| item name | category | note |
| --- | --- | --- |
| Windows／macOS 程式簽章 | release | 目前未簽章，首次開啟會出現系統警告，部分網路會擋下載。需要憑證。見 [portable.md](misc/portable.md#首次開啟的系統警告) |
| 遠端機器與 WSL 的 agent resume | feature | hook 只裝在執行 app 的系統。見 [agent-resume.md](misc/agent-resume.md#限制) |
| OpenCode、Amp、Goose、Kimi 與 Windows 版 Codex 的 resume | feature | 各家尚未自行回報，也沒有適合的 hook。見 [agent-resume.md](misc/agent-resume.md#各-agent-的支援) |
| 以真的 Cursor、Antigravity、Grok 驗證 resume | test | hook 依官方文件撰寫。三者都要登入帳號或完成首次設定才會開始 session，無法在 CI 驗證 |
| Design Mode：點選網頁元素複製樣式給 agent | feature | Orca 有，Web tab 尚無。見 [studio.md](misc/studio.md#功能對照-orca) |
| Agent 用量追蹤 | feature | herdr-powertools 有 `agent-usage`，需先審查它讀取的帳號資料 |
| 排程執行 agent | feature | Orca 的 Automations |
| 手機 App、Slack／Linear bot | feature | Orca 有，範圍較大，尚未評估 |
| Web tab 自動設定 MCP | feature | 目前 agent 依 skill 說明自行連線 CDP |

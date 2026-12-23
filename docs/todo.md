# Todo

細節文件放在 [misc/](misc/)。

| item name | category | note |
| --- | --- | --- |
| Windows／macOS 程式簽章 | release | 目前未簽章，首次開啟會出現系統警告，部分網路會擋下載。需要憑證。見 [portable.md](misc/portable.md#首次開啟的系統警告) |
| 遠端機器與 WSL 的 agent resume | feature | hook 只裝在執行 app 的系統。見 [agent-resume.md](misc/agent-resume.md#限制) |
| Codex 等其他 agent 的 resume | feature | core 已支援 OSC 7577，缺各家的 hook。Pi 已內建 |
| Design Mode：點選網頁元素複製樣式給 agent | feature | Orca 有，Web tab 尚無。見 [studio.md](misc/studio.md#功能對照-orca) |
| Agent 用量追蹤 | feature | herdr-powertools 有 `agent-usage`，需先審查它讀取的帳號資料 |
| 排程執行 agent | feature | Orca 的 Automations |
| 手機 App、Slack／Linear bot | feature | Orca 有，範圍較大，尚未評估 |
| Web tab 自動設定 MCP | feature | 目前 agent 依 skill 說明自行連線 CDP |
| 設定畫面加入 `resume_agents`、`agent_control` 開關 | feature | 目前需編輯 `settings.json` |

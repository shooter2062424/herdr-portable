# Todo

細節文件放在 [misc/](misc/)。

| item name | category | note |
| --- | --- | --- |
| Windows／macOS 程式簽章 | release | 目前未簽章，首次開啟會出現系統警告。需要購買憑證。見 [portable.md](misc/portable.md#首次開啟的系統警告) |
| 遠端機器的 agent resume | feature | hook 只裝在執行 app 的機器。見 [agent-resume.md](misc/agent-resume.md#限制) |
| 其他 agent（Codex、pi 等）的 resume | feature | core 的 `hc.resume` 標籤已通用，缺各家的 hook |
| 設定畫面加入 `resume_agents` 開關 | feature | 目前需編輯 `settings.json` |
| 新版更新通知 | feature | portable 版不會自動更新，需手動下載。見 [portable.md](misc/portable.md#更新) |

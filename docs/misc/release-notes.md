herdr-app 與 herdr-core 合併的免安裝版。下載對應平台的 zip，解壓縮後開啟 herdr-app 即可。

- **免安裝**：herdr-core 已包含在內。沒在執行時，app 會自動啟動它。
- **重開機後恢復 agent**：重開機前開著的 Claude Code session，會在原本的窗格自動恢復。為此 Herdr 會在 Claude Code 的 `settings.json` 加入兩個 hook，可用 `"resume_agents": false` 關閉。需要 Claude Code 2.1.139 以上。

包含 herdr-app 0.1.12 與 herdr-core 0.1.17。

程式沒有簽章，首次開啟會出現系統警告。處理方式、更新與移除步驟見 zip 內的 README。

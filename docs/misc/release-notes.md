herdr-app 與 herdr-core 合併的免安裝版，加上多 agent 開發所需的工具。下載對應平台的 zip，解壓縮後開啟 herdr-app 即可。

**v1.1.0 新增**：Integrations 頁、更新進度條、Codex 等更多 agent 的重開機恢復。

- **免安裝**：herdr-core 已包含在內。沒在執行時，app 會自動啟動它。
- **重開機後恢復 agent**：重開機前開著的 Claude Code、Codex、Copilot、Gemini、Pi session，會在原本的窗格恢復（Windows 版 Codex 尚不支援）。
- **Integrations 頁**：在 Settings 查看 14 種 agent 的安裝狀態，並安裝或重新安裝。
- **Studio 版面**：檔案編輯器（語法高亮）、Git 圖與並排 diff、專案搜尋、GitHub Issues、人與 agent 共用的瀏覽器分頁。
- **編排 agent**：給一個目標，由 lead agent 分工並驗收，Agent Flow 即時顯示誰在做什麼。
- **Mod 管理**：在視窗內搜尋、審閱、安裝與分享 GitHub 上的 mod。
- **一鍵更新**：左下角按鈕追蹤新版本，核對後就地替換，顯示進度，終端持續執行。

Herdr 會在 Claude Code 的 `settings.json` 加入一個 hook，並為 agent 安裝 `herdr-portable` skill。關閉方式與需要的程式（Git、ripgrep、Node.js）見 [studio.md](https://github.com/shooter2062424/herdr-portable/blob/main/docs/misc/studio.md)。

包含 herdr-app 0.1.21、herdr-core 0.1.23，以及社群的 herdr-powertools、herdr-agent-flow、herdr-webtab。

程式沒有簽章，首次開啟會出現系統警告。處理方式見下載檔內的 README。

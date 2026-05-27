# CloudSafe 需求文档

## 1. 项目概述
CloudSafe 是一款本地运行的隐私保护型 AI 助手，面向法律、医疗等敏感文档处理场景。它允许用户先将文档转换为 Markdown，在本地完成可控的脱敏替换，再通过内置浏览器将脱敏后的内容提交给云端大模型（如 DeepSeek），最后自动捕获 AI 回复并进行反向还原，生成可直接使用的结论。

## 2. 核心功能需求

### 2.1 图形化文件管理与缓冲
- 提供本地文件浏览器，支持单选、多选文件，将选中文件加入“待处理缓冲区”。
- 缓冲区显示文件列表，支持移除与清空。

### 2.2 文档格式转换
- 将缓冲区中的源文件（PDF、Word、TXT 等）转换为 Markdown 格式。
- 优先复用开源方案 `microsoft/markitdown`，通过 CLI 或集成方式调用；备选方案为 `pandoc`。

### 2.3 交互式脱敏处理
- 系统自动扫描转换后的 Markdown 文本，识别出可能包含的敏感信息（如人名、地名、号码、邮箱、机构名等）。
- **图形化脱敏界面**：
  - 以高亮方式展示所有待替换词。
  - 对每个待替换词给出系统建议的替换词（如 `PERSON_1`, `ORG_A`），支持用户手动修改。
  - 系统自动进行替换词查重，防止多义词映射冲突。
- 用户确认替换方案后，一次性全局应用到所有文档。
- 系统记录源文件特征（文件哈希 + 内容哈希），保证相同文件在多次处理中能复用一致的替换词映射。

### 2.4 内置浏览器与大模型交互
- 集成嵌入式浏览器（WebView），用户可在此登录任意大模型 Web 应用（如 DeepSeek Chat）。
- 用户将脱敏后的文本内容粘贴/上传至模型对话中进行处理。
- 支持多轮对话。

### 2.5 AI 结果捕获与回放
- 用户点击“结束 AI 处理”按钮后，系统自动提取浏览器当前会话中的所有用户提问与 AI 回复。
- 按对话轮次展示结果，用户可勾选希望保留的轮次。
- 将选中的结果整合为一个最终版本文本。

### 2.6 反向还原
- 用户触发“CloudSafe 反处理”后，系统利用脱敏阶段保存的映射表，将整合结果中的替换词还原为原始敏感信息。
- 还原后的文本即为可交付的结论。

### 2.7 项目管理与历史记录
- 每个处理任务（Session）保存以下信息到 SQLite：
  - 源文件列表及哈希特征。
  - Markdown 转换后的中间文件。
  - 脱敏映射表。
  - AI 返回的原始及勾选后的结果。
  - 反处理后的最终结果。
- 支持历史记录浏览，可删除某个 Session，删除时级联删除其所有关联文件与数据库记录。

## 3. 非功能需求
- **隐私与安全**：所有处理（转换、脱敏、结果捕获）均在本地完成，不上传原始文件。数据库及文件存储均采用本地路径。
- **跨平台**：支持 Windows、macOS、Linux，提供单一可执行文件或安装包。
- **技术栈**：Rust 实现核心逻辑，前端 UI 采用 Web 技术（如 React/Vue）并通过 Tauri 集成。
- **性能**：文件扫描与脱敏应对 100 页以内的文档保持流畅（< 3 秒扫描替换）。

## 4. 可复用开源框架/产品评估

| 模块               | 候选开源方案                         | 复用方式及理由 |
|-------------------|------------------------------------|---------------|
| 文件转 Markdown    | [`microsoft/markitdown`](https://github.com/microsoft/markitdown) | 提供 Python 库与 CLI，可打包为侧车进程通过 Rust 调用；支持 Office、PDF、HTML 等格式，贴合需求。 |
|                   | `pandoc`                           | 通用文档转换器，作为后备方案，支持极多格式。 |
| PII 检测与脱敏     | [`microsoft/presidio`](https://github.com/microsoft/presidio) | 功能全面的 PII 检测框架，虽然主要为 Python，但可本地部署为 HTTP 服务，由 Rust 后端调用其 API，获得高精度的实体识别。 |
|                   | 或基于正则 + 自定义词表的轻量 Rust 方案 | 对于可预定义的模式（电话、邮箱、身份证等），可在 Rust 内部实现，减少外部依赖。 |
| 浏览器嵌入         | [`tauri`](https://github.com/tauri-apps/tauri) 的 WebView | 使用 Tauri 框架直接获得跨平台 WebView 和系统能力，同时其 Rust 后端可管理所有文件、SQLite、进程调用。 |
| 数据库             | `rusqlite` 或 Tauri Plugin SQL     | SQLite 是项目指定的存储方案，通过 Tauri 插件可轻松从前端调用。 |
| 前端 UI 框架       | `React` + `Mantine` / `Ant Design` | 使用成熟组件库加速脱敏高亮、文件树、步骤向导等复杂 UI 构建。 |
| 文本差异/高亮      | `diff-match-patch` 或 `CodeMirror` | 可用于展示替换前后的差异对比。 |
| 结果捕获           | WebView 内注入 JavaScript         | 通过 Tauri 的消息机制，在用户点击结束时向 WebView 注入 JS 脚本来抓取聊天区域内容，回传给 Rust 后端。 |

---

### 2. `架构.md`

```markdown
# CloudSafe 架构设计

## 1. 技术栈总览
- **应用框架**：Tauri 2.x (Rust 后端 + Web 前端)
- **前端**：TypeScript + React 18 + Vite
- **UI 组件库**：Ant Design 5 (或 Mantine)
- **状态管理**：Zustand
- **Markdown 转换**：`microsoft/markitdown` (通过 Python 子进程调用，预置嵌入式 Python 或要求用户安装)
- **PII 检测**：Microsoft Presidio (本地 HTTP 服务) + 内置正则规则引擎
- **数据库**：SQLite，通过 `tauri-plugin-sql` 或后端 `rusqlite` 操作
- **浏览器**：Tauri 内置 WebView (基于系统 WebView2/WebKit)
- **打包**：Tauri Bundler 生成 .msi/.dmg/.AppImage
- **代码质量**：Rust 使用 `clippy`, `rustfmt`；前端使用 ESLint + Prettier

## 2. 系统模块划分

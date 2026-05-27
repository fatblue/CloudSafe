# CloudSafe

CloudSafe 是一款本地隐私保护型 AI 辅助工具，面向法律、医疗等敏感文档处理场景。用户可在本地完成文档转换、敏感信息脱敏、脱敏文件审阅编辑，以及脱敏结果的恢复还原，确保原始敏感数据始终不出本地。

## 工作流程

```
源文件 → 格式转换 → 敏感信息扫描 → 脱敏（可审阅编辑） → 导出脱敏文件
                                                              ↓
                                              （外部 AI 处理或其它用途）
                                                              ↓
              保存结果 ← 脱敏恢复 ← 导入处理结果文本 ←
```

### 模式一：脱敏处理
1. **选择文件** — 选取需要处理的文档（PDF、DOCX、XLSX、PPTX、TXT、MD、HTML、CSV 等）
2. **格式转换** — 将源文件转换为纯文本格式
3. **脱敏审阅** — 自动扫描敏感信息（身份证号、手机号、邮箱、银行卡号等），以高亮占位符形式展示，支持标记/取消标记敏感词
4. **应用脱敏** — 确认脱敏方案后生成脱敏文件，保存在源文件所在目录的 `脱敏处理/` 文件夹下

### 模式二：脱敏恢复
1. **选择历史 Session** — 选取之前脱敏处理的会话
2. **导入文本** — 粘贴或导入经过外部处理后的脱敏文本
3. **还原替换** — 使用 Session 中保存的映射表，将占位符还原为原始敏感信息
4. **保存结果** — 将还原后的文本保存到 `脱敏处理/还原结果/` 文件夹

> **注意**：CloudSafe 不内置 AI 对话功能。脱敏后的文件由用户自行使用外部工具处理，仅需将带有占位符的处理结果文本导入即可恢复。

## 支持的敏感信息类型

| 类别 | 示例 |
|------|------|
| 中国身份证号 | 110101199001011234 |
| 中国手机号码 | 13800138000 |
| 中国固定电话 | 010-12345678 |
| 电子邮箱 | user@example.com |
| 银行卡号 | 6222021234561234 |
| 中国护照号 | 123456789 |
| 车牌号 | 京A12345 |
| 统一社会信用代码 | 91110000MA12345678 |
| 美国社会安全号(SSN) | 123-45-6789 |
| 信用卡号 | 4111-1111-1111-1111 |
| 国际电话号码 | +86 13800138000 |
| IP 地址 | 192.168.1.1 |
| MAC 地址 | 00:1A:2B:3C:4D:5E |
| 网址 | https://example.com |
| 中国地址 | 北京市海淀区中关村大街1号 |
| 经纬度坐标 | 39.9042, 116.4074 |
| 中文姓名（带称谓） | 张三先生、李四律师 |
| 组织机构 | XX有限公司 |
| 微信号 | 微信号: mywechat123 |
| QQ 号 | 123456789 |
| 出生日期 | 1990-01-01 |

## 技术栈

- **应用框架**：Tauri 2.x（Rust 后端 + Web 前端）
- **前端**：TypeScript + React 18 + Vite + Ant Design 5
- **状态管理**：Zustand
- **后端**：Rust（regex、rusqlite、serde、anyhow）
- **文档转换**：原生 Rust（pdf-extract、zip + quick-xml、scraper）
- **PII 检测**：正则规则引擎（YAML 配置规则）
- **数据库**：SQLite（rusqlite）
- **ML NER**（可选）：redact-ner + ONNX（需本地模型文件，部分 CPU 需 AVX2 支持）

## 开发

```bash
# 前端
npm install
npm run dev        # 启动 Vite 开发服务器
npm run build      # 构建前端
npm run lint       # ESLint 检查

# Rust 后端
cd src-tauri
cargo build        # 编译
cargo test         # 运行测试
cargo clippy       # 代码规范检查

# 完整 Tauri 开发
cargo tauri dev

# 构建发布版本
cargo tauri build
```

## 项目结构

```
├── src/                    # React 前端
│   ├── components/         # UI 组件
│   │   ├── FileBrowser/    # 文件选择器
│   │   ├── FileBuffer/     # 文件缓冲区
│   │   ├── ConversionProgress/  # 转换进度
│   │   ├── MaskingView/    # 脱敏扫描与映射编辑
│   │   ├── MaskedFileList/ # 脱敏文件列表
│   │   ├── MaskedFileViewer/ # 脱敏文件审阅
│   │   ├── RestoreView/    # 脱敏恢复
│   │   ├── SessionList/    # 会话管理
│   │   └── ModelManager/   # 模型管理
│   ├── stores/             # Zustand 状态管理
│   ├── types/              # TypeScript 类型定义
│   └── i18n/               # 国际化
├── src-tauri/              # Rust 后端
│   ├── src/
│   │   ├── commands/       # Tauri 命令处理
│   │   ├── sanitizer/      # 脱敏核心（规则引擎、映射管理、合并去重、ML）
│   │   ├── converter/      # 文档格式转换
│   │   ├── session/        # 会话管理
│   │   ├── file_handler/   # 文件处理（复制、哈希、清理）
│   │   ├── db/             # SQLite 数据库操作
│   │   ├── result_capture/ # 结果捕获（保留兼容）
│   │   └── presidio_client/ # Presidio 客户端（可选）
│   └── Cargo.toml
├── rules.yaml              # 脱敏正则规则配置
├── requirement.md          # 原始需求文档
└── 脱敏设计方案.md          # 脱敏设计文档
```

## 架构特点

- **本地隐私优先**：所有处理在本地完成，不上传原始数据
- **可逆脱敏**：稳定占位符 `[CATEGORY_N]` 格式，支持完全还原
- **跨文件一致**：SHA-256 文件哈希保证相同文件多次处理映射一致
- **Session 管理**：所有文件、映射、结果按会话分组，支持级联删除
- **混合检测**（开发中）：正则规则 + ONNX ML 模型双引擎，合并去重

## 许可证

MIT

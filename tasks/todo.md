# PdfToolbox 剩余功能 — 任务清单

## Phase 0: 快速修复

- [x] **Task 0.1** — 更新二维码生成的前端提示（去除误导性文字）
  - [x] 修改 `src/ToolDetailView.tsx` 中 `qr-generator` 设置面板的描述文字
  - 验收：编译通过，提示更新 ✅
  - 实际：XS（~2 分钟）

- [x] **Task 0.2** — PDF转图像功能实现
  - [x] 添加 `save_base64_to_file` 函数（`pdf_ops.rs`）
  - [x] 添加 `save_image_base64` Tauri 命令（`commands.rs`）
  - [x] 注册命令（`lib.rs`）
  - [x] 前端 pdf.js 渲染 + canvas 导出 base64 逻辑（`ToolDetailView.tsx`）
  - [x] 自定义结果展示（显示生成图片数量）
  - [x] 编译测试通过
  - 注意：前端 pdf.js 渲染，无需新增原生依赖
  - 验收：多页 PDF 可导出为 PNG/JPG ✅

### ✅ Checkpoint: Phase 0 — 完成
- [x] Rust 编译通过（无警告）
- [x] TypeScript 编译通过
- [x] 二维码功能验证（实际已可用，仅需更新提示）
- [x] PDF 转图像功能验证（前端 pdf.js 渲染方案）
- [ ] 人类审查

## Phase 1: 新功能开发

- [x] **Task 1** — 网页转PDF (`web-to-pdf`)
  - [x] 实现 `web_to_pdf` 函数（`pdf_ops.rs`，ureq + LibreOffice）
  - [x] 添加 Tauri 命令（`commands.rs`）
  - [x] 注册命令（`lib.rs`）
  - [x] 添加 CMD_MAP + URL 输入 UI（`ToolDetailView.tsx`）
  - [x] 移除 pending 状态（`toolbox-config.json`）
  - 验收：输入 URL 生成 PDF ✅
  - 实际：M（5 文件，+ureq 依赖）

- [x] **Task 2** — PDF签署 (`sign`)
  - [x] 实现 `sign_pdf` 函数（`pdf_ops.rs`，图片 XObject 嵌入 + 内容流叠加）
  - [x] 添加 Tauri 命令（`commands.rs`）
  - [x] 注册命令（`lib.rs`）
  - [x] 添加 CMD_MAP + 签名图片选择 + 位置设置 UI（`ToolDetailView.tsx`）
  - [x] 移除 pending 状态（`toolbox-config.json`）
  - 验收：签名图片叠加到指定位置 ✅
  - 实际：M（5 文件）

### ✅ Checkpoint: Phase 1 — 已完成
- [x] 网页转PDF 可用
- [x] PDF签署 可用
- [ ] 人类审查 — PR #1 待审核

## Phase 2: 高复杂度

- [ ] **Task 3** — PDF编辑 MVP (`edit`)
  - [ ] 调研 PDF 内容流追加文本方案
  - [ ] 实现 Rust 后端
  - [ ] 前端编辑器 UI（基于 pdf.js 预览 + 文字添加）
  - 验收：可在 PDF 指定位置添加文字
  - 预估：L（5-8 文件）

### ✅ Checkpoint: Phase 2
- [ ] 全部验收标准满足
- [ ] 完整编译
- [ ] 人类审查

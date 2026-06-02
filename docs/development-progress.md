# PdfToolbox 开发进度跟踪

> 状态标记: ✅ 已完成 | 🔧 开发中 | ⏳ 待开发 | ❌ 阻塞
> 最后更新: 2026-05-21

---

## 实现状态总览

| 分类 | 总数 | ✅ 已完成 | ⏳ 待开发 |
|------|------|----------|----------|
| BASICS (PDF基础处理) | 20 | 9 | 11 |
| PAGES (页面与布局) | 9 | 6 | 3 |
| CONVERT_TO (转换为PDF) | 9 | 1 | 8 |
| CONVERT_FROM (从PDF转换) | 8 | 1 | 7 |
| CREATION (文档创建与辅助) | 8 | 2 | 6 |
| IMAGE_CONV (图像处理与转换) | 3 | 3 | 0 |
| **合计** | **57** | **22** | **35** |

---

## ✅ 已实现（有完整后端）

| 工具ID | 分类 | 命令 | 前端 | 说明 |
|--------|------|------|------|------|
| merge | BASICS | merge_pdfs | ✅ | 
| split | BASICS | split_pdf | ✅ | 
| compress | BASICS | compress_pdf | ✅ | 
| watermark | BASICS | add_watermark | ✅ | 
| page-num | BASICS | add_page_numbers | ✅ | 
| flatten | BASICS | flatten_pdf | ✅ | 
| protect | BASICS | protect_pdf | ✅ | stub: 返回错误 |
| unlock | BASICS | unlock_pdf | ✅ | 
| rotate | PAGES | rotate_pages | ✅ | 
| delete | PAGES | delete_pages | ✅ | 
| extract-pages | PAGES | extract_pages | ✅ | 
| reorder | PAGES | reorder_pages | ✅ | 
| resize | PAGES | resize_pdf | ✅ | 
| crop | PAGES | crop_pdf | ✅ | 
| img-to-pdf | CONVERT_TO | images_to_pdf | ✅ | 
| pdf-to-text | CONVERT_FROM | pdf_to_text | ✅ | 
| meta-remove | CREATION | —(复用flatten) | ✅ | 
| meta-edit | CREATION | set_pdf_info | ✅ | 
| fill | BASICS | fill_pdf_form | ✅ | |
| heic-to-jpg | IMAGE_CONV | heic_to_jpg | ✅ | 
| webp-to-jpg | IMAGE_CONV | webp_to_jpg | ✅ | 
| img-extract | IMAGE_CONV | extract_images | ✅ | 

---

## 🔧 正在开发

*当前无进行中的功能*

---

## ⏳ 待开发（按优先级排序）

### P0 — 核心 PDF 操作

- [ ] `form-creator` — 创建可填写表单
- [ ] `annotate` — 注释PDF
- [ ] `replace-text` — PDF文字替换
- [ ] `redact` — 标记密文
- [ ] `overlay` — PDF叠加
- [ ] `n-up` — 每页页面数
- [ ] `optimize` — 优化PDF
- [ ] `bookmark` — 添加书签
- [ ] `split-half` — 页面裁切为两半

### P1 — 安全与文档操作

- [ ] `protect` — 完善PDF加密
- [ ] `qr-generator` — 二维码生成
- [ ] `compare` — 比较PDF文件
- [ ] `sign` — PDF签署
- [ ] `pdf-to-img` — PDF转图像
- [ ] `repair` — 修复PDF
- [ ] `viewer` — 查看PDF (前端为主)

### P2 — 格式转换 (LibreOffice)

- [ ] `word-to-pdf` / `pdf-to-word`
- [ ] `ppt-to-pdf` / `pdf-to-ppt`
- [ ] `excel-to-pdf` / `pdf-to-excel`
- [ ] `txt-to-pdf`
- [ ] `markdown-to-pdf`
- [ ] `web-to-pdf`
- [ ] `pdf-to-html`
- [ ] `epub-to-pdf` / `pdf-to-epub`
- [ ] `rtf-to-pdf`

### P3 — 前端辅助

- [ ] `pwd-generator` (纯前端)
- [ ] `invoice-creator`
- [ ] `app-creator`
- [ ] `cam-to-pdf`

### P4 — 高级功能

- [ ] `ocr` — PDF文本识别
- [ ] `pdf-to-pdfa` — PDF/A转换
- [ ] `edit` — PDF编辑

---

## 开发规范

### 1. 实现一个新功能的步骤

```
① 在 Rust 后端实现核心逻辑 (pdf_ops.rs)
② 在 commands.rs 添加 Tauri 命令
③ 在 lib.rs 注册命令
④ 前端 ToolDetailView.tsx 更新 CMD_MAP
⑤ 测试前后端联动 (npm run tauri dev)
⑥ 更新本文件状态 ✅
⑦ 更新 toolbox-config.json status
```

### 2. 更新 toolbox-config.json

实现后移除或更新对应工具的 `status` 字段：

```json
// 实现前
{ "id": "fill", "name": "填写PDF表单", "status": "pending" }

// 实现后
{ "id": "fill", "name": "填写PDF表单" }
```

### 3. 测试检查清单

每次实现后验证：
- [ ] Rust 编译通过 (`cargo build`)
- [ ] Tauri 命令注册无误
- [ ] 前端按钮点击能调用到命令
- [ ] 输出文件生成在临时目录
- [ ] 错误场景返回中文提示
- [ ] 不支持的文件类型给出友好提示

### 4. 状态文件位置

| 文件 | 用途 |
|------|------|
| `docs/development-progress.md` | 开发进度跟踪（本文件） |
| `docs/backend-development-plan.md` | 详细设计文档 |
| `src/toolbox-config.json` | 工具配置（含status字段） |

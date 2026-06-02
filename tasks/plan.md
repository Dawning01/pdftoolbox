# 实施计划：PdfToolbox 剩余功能开发

## 概述

完成 PdfToolbox 中剩余的 3 个 `pending` 工具开发，并修复 2 个"已实现但功能受限"的工具。所有开发遵循现有架构模式：Rust 后端（`commands.rs` + `pdf_ops.rs`）→ 注册命令（`lib.rs`）→ 前端命令映射（`ToolDetailView.tsx`）→ 配置激活（`toolbox-config.json`）。

## 架构现状

### 已发现但未标记的问题

| 工具 | 状态 | 实际情况 |
|------|------|----------|
| **二维码生成** (`qr-generator`) | 配置中为"已完成" | 后端 **已实现**（`qrcode` crate 在 Cargo.toml），前端提示文字已过时 |
| **PDF转图像** (`pdf-to-img`) | 配置中为 `pending` | 前后端框架已搭好，但 Rust 实现直接返回错误（缺 poppler/cairo） |
| **网页转PDF** (`web-to-pdf`) | `pending` | 完全未实现 |
| **PDF签署** (`sign`) | `pending` | 完全未实现 |
| **PDF编辑** (`edit`) | `pending` | 完全未实现，复杂度最高 |

### 实现模式（所有功能遵循）

```
Rust pdf_ops.rs (核心逻辑) → commands.rs (Tauri 命令)
  → lib.rs (注册命令)
    → ToolDetailView.tsx (CMD_MAP + 文件过滤器 + 设置界面)
      → toolbox-config.json (移除 pending 状态)
```

## 任务列表

### Phase 0: 快速修复 — 消除误导性信息

#### Task 0.1: 更新二维码生成的前端提示

**描述：** `qr-generator` 的 Rust 后端已使用 `qrcode` crate 完整实现，但前端设置面板中仍有"需要添加 qrcode 库依赖后方可使用"的误导提示。去除该提示。

**验收标准：**
- [ ] `qr-generator` 设置面板不再显示"需要添加 qrcode 库依赖"的文字
- [ ] 功能正常运行（输入文本 → 生成二维码 PNG）

**验证：**
- [ ] 编译通过：`cargo check`
- [ ] TypeScript 检查：`npx tsc --noEmit`
- [ ] 手动测试：输入文本，生成二维码打开

**依赖：** 无

**涉及文件：**
- `src/ToolDetailView.tsx`

**预估范围：** XS（1 文件，仅修改提示文字）

#### Task 0.2: PDF转图像 — 实现后端渲染

**描述：** `pdf-to-img` 已有完整的 CMD_MAP、文件过滤器和设置 UI（格式选择），但 Rust 后端的 `pdf_to_images` 函数仅返回错误信息。需要实现真正的 PDF 页面渲染为图片的功能。方案：使用 `poppler`（通过 `pdf-extract` 的渲染功能）或嵌入 `mupdf` 库。

**验收标准：**
- [ ] Rust `pdf_to_images` 能实际渲染 PDF 页面为指定格式（PNG/JPG）
- [ ] 输出图片保持原始页面分辨率
- [ ] 支持多页 PDF，每页输出一张图片

**验证：**
- [ ] 编译通过：`cargo check`
- [ ] 选择多页 PDF → 以 PNG 格式导出 → 每页生成对应图片文件
- [ ] 切换 JPG 格式也正常工作

**依赖：** 无（已有命令框架）

**涉及文件：**
- `src-tauri/src/pdf_ops.rs` — 实现 pdf_to_images 逻辑
- `src-tauri/src/commands.rs` — 可能需调整参数（Option 已支持）

**预估范围：** M（3-5 文件，含依赖调研）

---

### Phase 1: 中等复杂度新功能

#### Task 1: 网页转PDF (web-to-pdf)

**描述：** 用户输入 URL，将网页内容渲染并保存为 PDF。在 Tauri 中可以利用 WebView 的打印功能，或使用 headless Chromium 方案。推荐方案：利用 Tauri 的 `WebviewWindow` API 加载 URL 后调用 `print()` 或另存为 PDF。注意隐私提示（用户需知晓 URL 被加载）。

**验收标准：**
- [ ] Rust 命令 `web_to_pdf(url: String)` 接受 URL 参数
- [ ] 能加载目标网页并生成 PDF
- [ ] 输出 PDF 在浏览器/PDF 阅读器中可正常打开
- [ ] 前端有 URL 输入框和"开始转换"按钮
- [ ] 文件选择器使用"url"模式（只需输入无需选文件）

**验证：**
- [ ] 编译通过：`cargo check` + `npx tsc --noEmit`
- [ ] 输入 `https://example.com` → 成功生成 PDF
- [ ] 生成 PDF 包含网页内容（文字、布局）

**依赖：** 无

**涉及文件：**
- `src-tauri/src/pdf_ops.rs` — 新增 `web_to_pdf` 函数
- `src-tauri/src/commands.rs` — 新增 `web_to_pdf` Tauri 命令
- `src-tauri/src/lib.rs` — 注册命令
- `src/ToolDetailView.tsx` — 添加 `web-to-pdf` 映射 + 设置 UI（URL 输入框）
- `src/toolbox-config.json` — 移除 `pending` 状态

**预估范围：** M（4-5 文件）

#### Task 2: PDF签署 (sign)

**描述：** 为 PDF 添加数字签名。支持两种模式：1）绘制手写签名（鼠标/触摸绘制）；2）导入签名图片。将签名作为图片覆盖到 PDF 页面上。简化版实现：用户选择签名图片或绘制 → 指定位置和页码 → 将图片叠加到 PDF 内容流上。

**验收标准：**
- [ ] Rust 命令 `sign_pdf(file, signature_image, page, x, y, width, height)` 接受参数
- [ ] 支持导入签名图片（PNG）
- [ ] 签名图片正确覆盖到指定页面的指定位置
- [ ] 前端有签名位置设置（页码、X/Y、宽高）

**验证：**
- [ ] 编译通过
- [ ] 选择 PDF → 导入签名图片 → 指定位置 → 生成带签名的 PDF
- [ ] 签名在 PDF 阅读器中可见

**依赖：** 无

**涉及文件：**
- `src-tauri/src/pdf_ops.rs` — 新增 `sign_pdf` 函数（复用图片叠加逻辑）
- `src-tauri/src/commands.rs` — 新增 `sign_pdf` 命令
- `src-tauri/src/lib.rs` — 注册命令
- `src/ToolDetailView.tsx` — 添加 CMD_MAP + 签名设置 UI
- `src/toolbox-config.json` — 移除 `pending`

**预估范围：** M（4-5 文件）

---

### Phase 2: 高复杂度功能

#### Task 3: PDF编辑 (edit) — MVP 版本

**描述：** PDF 编辑是一个大型功能。先实现 MVP：在 PDF 页面上添加/替换文本。使用 pdf.js 在前端渲染页面，用户选中区域后可输入新文本，后端将文本写入 PDF 内容流。

**验收标准：**
- [ ] 前端加载 PDF 预览（已有 PdfPreview 组件）
- [ ] 用户可在 PDF 页面选择位置添加文字
- [ ] Rust 后端支持在指定位置插入文本内容流

**验证：**
- [ ] 编译通过
- [ ] 打开 PDF → 选择位置 → 输入文字 → 保存 → 新 PDF 包含添加的文字

**依赖：** Task 0.1（涉及 PDF 内容流操作模式）

**涉及文件：**
- `src-tauri/src/pdf_ops.rs` — 新增文本插入函数
- `src-tauri/src/commands.rs` — 新增编辑命令
- `src-tauri/src/lib.rs` — 注册
- `src/ToolDetailView.tsx` — 编辑 UI（画布模式）
- `src/toolbox-config.json` — 移除 `pending`

**预估范围：** L（5-8 文件，含前端的编辑器 UI）

---

## 依赖关系图

```
Task 0.1 (qr 提示修复)
   └── 无依赖

Task 0.2 (PDF转图像渲染)
   └── 无依赖

Task 1 (网页转PDF)
   └── 无依赖

Task 2 (PDF签署)
   └── 无依赖

Task 3 (PDF编辑 MVP)
   └── 建议在熟悉 lopdf 内容流操作后开始
```

所有 Phase 0-1 的任务相互独立，可并行开发。

## 检查点

### 检查点：Phase 0 完成
- [ ] Rust 编译通过：`cargo check`
- [ ] TypeScript 编译通过：`npx tsc --noEmit`
- [ ] 二维码功能可实际使用
- [ ] 与人类确认 Phase 1 方案后再继续

### 检查点：Phase 1 完成
- [ ] `web-to-pdf` 可从 URL 生成 PDF
- [ ] `sign` 可将签名图片叠加到 PDF 上
- [ ] 所有新工具在前端正常显示和操作
- [ ] 与人类确认 Phase 2 是否继续

### 检查点：全部完成
- [ ] 所有验收标准满足
- [ ] 项目编译无错误
- [ ] 功能可在 Tauri dev 模式下手动测试

## 风险与缓解

| 风险 | 影响 | 缓解 |
|------|------|------|
| PDF 转图像需要系统级依赖 (poppler) | 高 | 评估 mupdf crate 或 pdf-extract 渲染功能作为替代 |
| 网页转 PDF 在 Tauri WebView 中实现复杂 | 中 | 调研 Tauri `WebviewWindow.print()` API 或使用 headless 方案 |
| PDF 数字签名标准复杂（PKCS#7 等） | 中（如做真实签名） | MVP 仅做图片覆盖签名，不做真正的数字签名证书验证 |
| PDF 编辑范围过大 | 高 | MVP 仅限文字添加，不涉及已有文字修改或图片编辑 |

## 开放问题

1. **PDF转图像**：调研可用的 Rust PDF 渲染方案（mupdf crate vs poppler binding vs pdf-extract 的 render 功能）？
2. **网页转PDF**：Tauri v2 是否有内置的 WebView 截取/打印为 PDF 的 API？还是需要调用系统浏览器？

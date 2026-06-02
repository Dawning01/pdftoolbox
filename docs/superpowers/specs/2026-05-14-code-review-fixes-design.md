# PdfToolbox 代码审查修复方案

## 概述

针对代码审查发现的 3 个关键问题、6 个重要问题和若干次要问题进行修复。采用逐文件修复策略，每个 fix 独立修改验证。

## 修复清单

### Phase 1: Rust 核心修复

#### Fix 1: images_to_pdf 嵌入图片数据

**文件**: `src-tauri/src/pdf_ops.rs`

**当前问题**: 内容流引用 `/I Do` 但从未定义 Image XObject。生成的 PDF 页面空白。

**修复方案**: 
1. 用 `image` crate 将图片编码为 JPEG 字节
2. 创建 `Stream` 对象，设置 `/Type /XObject`、`/Subtype /Image`、`/Width`、`/Height`、`/ColorSpace /DeviceRGB`、`/BitsPerComponent 8`
3. 使用 `add_object()` 添加到文档
4. 在页面字典的 `Resources` 中注册 `/I` → XObject 引用
5. 内容流 `/I Do` 保持不变

#### Fix 2: protect_pdf 移除副作用

**文件**: `src-tauri/src/pdf_ops.rs`

**当前问题**: 先 `doc.save(output_path)` 写入未加密文件，再返回 `Err`，造成文件泄露。

**修复方案**: 
- 移除 `doc.save()` 调用，直接返回 `Err("PDF 加密功能需要更完善的加密库支持。")`

#### Fix 3: 水印/页码资源定义

**文件**: `src-tauri/src/pdf_ops.rs`

**当前问题**: 水印内容流引用 `/GS1 gs`（透明度）和 `/F1 Tf`（字体），但页面 Resources 中未定义对应资源。透明度不生效，字体不可预测。

**修复方案**:
1. 在 `add_watermark` 中：为每个页面创建 ExtGState 字典（定义 `ca` = opacity）和字体字典（Type1 Helvetica），写入页面 Resources
2. 在 `add_page_numbers` 中：同样为每个页面创建字体字典并注入 Resources

#### Fix 4: 范围校验 + unwrap 替换

**文件**: `src-tauri/src/pdf_ops.rs`

**当前问题**:
- 页码范围 `5-3` 被静默忽略（无校验）
- `extract_pages` 空结果静默返回空文档
- `reorder_pages` 空数组返回空文档
- 生产路径 `id_map.get(old_id).unwrap()` 应使用 `expect()`

**修复方案**:
1. 所有范围解析后增加 `start <= end` 校验
2. `extract_pages` 在 `pages_to_keep.is_empty()` 时返回错误
3. `reorder_pages` 在 `new_order.is_empty()` 时返回错误
4. `unwrap()` → `expect("描述信息")`

#### Fix 5: 清理未使用依赖

**文件**: `src-tauri/Cargo.toml`

**当前问题**: `printpdf`、`base64`、`chrono` 三个 crate 未在代码中引用，增加编译时间。

**修复方案**: 从 `[dependencies]` 中移除三行。

### Phase 2: 前端修复

#### Fix 6: sign/overlay 标记 pending

**文件**: `src/ToolDetailView.tsx` + `src/toolbox-config.json`

**当前问题**: `sign` 和 `overlay` 被错误映射为 `merge_pdfs`，语义不符。

**修复方案**: 
- `toolbox-config.json` 中为 `sign` 和 `overlay` 添加 `"status": "pending"`
- `ToolDetailView.tsx` 的 `CMD_MAP` 中移除两者条目

#### Fix 7: replace-text 标记 pending

**文件**: `src/ToolDetailView.tsx` + `src/toolbox-config.json`

**当前问题**: 有设置 UI 但无后端命令映射，用户填写后报"未集成后端处理"。

**修复方案**: 
- `toolbox-config.json` 中为 `replace-text` 添加 `"status": "pending"`
- `ToolDetailView.tsx` 的 `renderSpecificSettings` 中移除 `replace-text` case

#### Fix 8: crop/resize 设置面板

**文件**: `src/ToolDetailView.tsx`

**当前问题**: CMD_MAP 中存在 `crop`/`resize` 条目且传递 `ui.x`/`ui.y`/`ui.width`/`ui.height`，但 `renderSpecificSettings` 中无对应 UI，用户无法控制参数。

**修复方案**:
- 为 `crop` 添加设置面板：X、Y、宽度、高度四个数字输入框
- 为 `resize` 添加设置面板：新宽度、新高度两个数字输入框
- 使用 `updateSetting` 写入 settings 状态

#### Fix 9: 类型安全增强

**文件**: `src/ToolDetailView.tsx`

**当前问题**: `settings` 状态使用 `Record<string, any>`，丧失类型检查。

**修复方案**: 改为 `Record<string, unknown>`，取值时配合类型断言。

### Phase 3: 配置修复

#### Fix 10: CSP 配置

**文件**: `src-tauri/tauri.conf.json`

**当前问题**: `"csp": null` 无限制，安全性较低。

**修复方案**: 
```json
"security": {
  "csp": "default-src 'self'; style-src 'self' 'unsafe-inline'"
}
```
Tailwind v4 运行时需要 `unsafe-inline` 样式。

### Phase 4: 验证

1. `cargo build --manifest-path src-tauri/Cargo.toml` — Rust 编译通过
2. `npx tsc --noEmit` — TypeScript 检查通过
3. `npm run build` — Vite 前端构建通过
4. `npx tauri build` — 全量构建，确认 exe/msi/nsis 产物正常

## 实施顺序

按 Fix 1 → 10 顺序逐个修改，每次修改后验证对应编译步骤。Fix 之间无依赖关系，可按任意顺序执行。

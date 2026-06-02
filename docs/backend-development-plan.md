# PdfToolbox 后端功能开发设计文档

> 版本: 1.0 | 最后更新: 2026-05-21
> 项目: Rust + Tauri 2.x + lopdf 本地 PDF 桌面应用

---

## 目录

1. [概述](#1-概述)
2. [全局技术规范](#2-全局技术规范)
3. [功能开发总览](#3-功能开发总览)
4. [P0-核心PDF操作](#4-p0-核心pdf操作)
5. [P1-安全与文档操作](#5-p1-安全与文档操作)
6. [P2-格式转换-LibreOffice](#6-p2-格式转换-libreoffice)
7. [P3-前端辅助功能](#7-p3-前端辅助功能)
8. [P4-高级功能与系统依赖](#8-p4-高级功能与系统依赖)
9. [附录-依赖清单](#9-附录-依赖清单)

---

## 1. 概述

### 1.1 文档目标

本文档为 PdfToolbox 尚未实现后端的功能模块提供完整的开发规范和设计指引。涵盖从技术选型、API 接口定义到实现步骤的完整方案。

### 1.2 实现状态总览

| 状态 | 数量 | 说明 |
|------|------|------|
| ✅ 已实现 | 19 | 有完整的 Rust 后端实现 |
| ⏳ 占位桩 | 3 | 命令已注册但返回错误 (protect, pdf-to-img, qr-generator) |
| ❌ 未实现 | 33 | 需要从零开发后端 |

### 1.3 优先级分组

| 优先级 | 分组 | 功能数 | 说明 |
|--------|------|--------|------|
| P0 | 核心PDF操作 | 10 | 基于 lopdf 可直接实现的 PDF 功能 |
| P1 | 安全与文档操作 | 6 | 需要增加 crate 或复杂度较高的操作 |
| P2 | 格式转换 | 9 | 依赖 LibreOffice 或专用渲染引擎 |
| P3 | 前端辅助 | 6 | 前端为主，后端辅助 |
| P4 | 高级功能/系统依赖 | 5 | OCR、PDF/A、EPUB 等强外部依赖 |

---

## 2. 全局技术规范

### 2.1 Rust 后端代码组织

所有 PDF 操作遵循现有分层结构：

```
src-tauri/src/
├── lib.rs          # Tauri Builder + 命令注册
├── commands.rs     # Tauri 命令层：参数校验、调用 pdf_ops、返回结果
└── pdf_ops.rs      # 核心逻辑层：纯 PDF 处理，不依赖 Tauri
```

**新增模块（当 pdf_ops.rs 过大时）**：

```
pdf_ops.rs          # 保持现有基础操作
convert_ops.rs      # 格式转换类 (LibreOffice 等)
render_ops.rs       # 渲染类 (PDF→图像, 网页→PDF)
crypto_ops.rs       # 加密/解密/签名
```

### 2.2 命令层规范 (commands.rs)

每条命令遵循以下模式：

```rust
#[tauri::command]
pub fn example_op(file: String, param: Type) -> Result<String, String> {
    // 1. 参数校验（提前返回 Err）
    // 2. 生成输出路径：pdf_ops::temp_path("pdf")
    // 3. 调用 pdf_ops::example_op(&file, &output, param)?
    // 4. 返回 output 路径字符串
    Ok(output)
}
```

**规范**：
- 所有 `Result` 错误类型使用 `String`，中文错误信息
- 输出文件路径统一用 `pdf_ops::temp_path(ext)` 生成
- 批量操作返回 `Vec<String>`（多个输出路径）
- 文件路径参数使用 `String` 而非 `PathBuf`（Tauri JS 侧兼容性）

### 2.3 核心逻辑层规范 (pdf_ops.rs)

```rust
pub fn example_op(input_path: &str, output_path: &str, param: Type) -> Result<(), String> {
    // 1. 加载文档 Document::load(input_path).map_err(|e| ...)?
    // 2. 处理逻辑
    // 3. doc.save(output_path).map_err(|e| ...)?
    Ok(())
}
```

### 2.4 错误处理规范

- 所有用户可见错误信息使用中文
- 技术错误（文件路径等）追加在中文信息后：`format!("无法加载文件: {}", e)`
- 不 panic，所有可失败操作通过 `?` 传播
- 对调用方返回友好提示，避免暴露内部路径

### 2.5 前端命令映射

在 `ToolDetailView.tsx` 的 `CMD_MAP` 中注册新命令：

```typescript
const CMD_MAP: Record<string, CmdDef> = {
  example_op: {
    cmd: 'example_op',
    args: (files, opts) => ({ file: files[0], param: opts.param }),
    output: 'single',
  },
};
```

`output` 类型：
- `'single'` — 返回单个文件路径，显示"打开文件"
- `'multiple'` — 返回路径数组，显示"打开所在文件夹"
- `'info'` — 返回 JSON 数据，前端展示
- `'none'` — 无输出文件（如密码生成器）

### 2.6 依赖管理

新增 Rust crate 时：
1. 在 `Cargo.toml` 添加依赖
2. 优先使用纯 Rust 库（避免系统依赖）
3. 如需系统依赖（LibreOffice、Tesseract），在 Cargo.toml 注释说明
4. 可选依赖使用 feature flags 控制

---

## 3. 功能开发总览

| ID | 功能 | 优先级 | 技术方案 | 新增依赖 | 难度 |
|----|------|--------|----------|----------|------|
| fill | 填写PDF表单 | P0 | lopdf 操作 AcroForm 字典 | 无 | ★★ |
| form-creator | 创建可填写表单 | P0 | lopdf 构建 AcroForm + XFA | 无 | ★★★ |
| annotate | 注释PDF | P0 | lopdf 内容流追加注释 | 无 | ★★★ |
| replace-text | PDF文字替换 | P0 | 解析内容流文本操作符 | 无 | ★★★ |
| redact | 标记密文 | P0 | 内容流图形覆盖 | 无 | ★★ |
| overlay | PDF叠加 | P0 | 合并页面内容流 | 无 | ★★★ |
| n-up | 每页页面数 | P0 | 内容流缩放+拼合 | 无 | ★★★ |
| optimize | 优化PDF | P0 | 压缩、去重、移除冗余 | 无 | ★★ |
| bookmark | 添加书签 | P0 | 构建大纲树 Outlines | 无 | ★★★ |
| split-half | 页面裁切为两半 | P0 | MediaBox 分割 + 页面复制 | 无 | ★★ |
| protect | 加密保护PDF | P1 | lopdf 加密机制 | lopdf 加密 | ★★ |
| qr-generator | 生成二维码 | P1 | qrcode + image crate | qrcode | ★ |
| compare | 比较PDF文件 | P1 | 文本/图像逐页比较 | similar | ★★★ |
| sign | PDF签署 | P1 | 数字签名/PAdES | 待定 | ★★★★★ |
| pdf-to-img | PDF转图像 | P1 | pdfium-render 或 poppler | pdfium-render | ★★★ |
| viewer | 查看PDF和文件 | P1 | 基于 pdfjs-dist（前端） | 无 | ★ |
| repair | 修复PDF | P1 | 结构重建/交叉引用修复 | 无 | ★★★ |
| word-to-pdf | Word转PDF | P2 | LibreOffice CLI 转换 | LibreOffice | ★★ |
| ppt-to-pdf | PowerPoint转PDF | P2 | LibreOffice CLI 转换 | LibreOffice | ★★ |
| excel-to-pdf | Excel转PDF | P2 | LibreOffice CLI 转换 | LibreOffice | ★★ |
| pdf-to-word | PDF转Word | P2 | LibreOffice CLI 转换 | LibreOffice | ★★ |
| pdf-to-ppt | PDF转PPT | P2 | LibreOffice CLI 转换 | LibreOffice | ★★ |
| pdf-to-excel | PDF转Excel | P2 | LibreOffice CLI 转换 | LibreOffice | ★★ |
| txt-to-pdf | 文本转PDF | P2 | lopdf 构建文本页面 | 无 | ★ |
| markdown-to-pdf | Markdown转PDF | P2 | markdown crate + 渲染 | markdown | ★★ |
| rtf-to-pdf | RTF转PDF | P2 | LibreOffice CLI 转换 | LibreOffice | ★★ |
| epub-to-pdf | EPUB转PDF | P2 | LibreOffice CLI 或 calibre | LibreOffice | ★★ |
| web-to-pdf | 网页转PDF | P2 | headless Chromium | headless_chrome | ★★★ |
| pdf-to-html | PDF转HTML | P2 | 文本提取 + HTML 模板 | 无 | ★★ |
| pdf-to-epub | PDF转EPUB | P2 | 文本提取 + EPUB 包装 | epub-builder | ★★ |
| pdf-to-pdfa | PDF转PDF/A | P4 | 验证与转换 | pdfa 库 | ★★★★ |
| ocr | PDF文本识别 | P4 | Tesseract OCR | leptess | ★★★ |
| edit | PDF编辑 | P4 | 复杂内容流解析+修改 | 无 | ★★★★★ |
| invoice-creator | 创建账单 | P3 | 前端表单 + 后端 PDF 渲染 | 无 | ★★ |
| app-creator | 求职申请书 | P3 | 前端表单 + 后端 PDF 渲染 | 无 | ★★ |
| cam-to-pdf | 摄像头创建PDF | P3 | 前端 WebRTC 拍照 + 后端合成 | 无 | ★★ |
| pwd-generator | 生成密码 | P3 | 纯前端实现 | 无 | ★ |

---

## 4. P0 — 核心 PDF 操作

本组所有功能基于 lopdf 实现，不需要新增外部依赖。

---

### 4.1 fill — 填写 PDF 表单

**难度**: ★★ | **优先级**: P0 | **类型**: 单文件处理

#### 技术方案

利用 AcroForm 字典和字段的 `/V` (value) 条目填充表单。前端传入字段名-值映射，后端遍历字段字典设置值。

#### API 定义

```rust
// commands.rs
#[tauri::command]
pub fn fill_pdf_form(file: String, fields: HashMap<String, String>) -> Result<String, String>
```

**参数**:
| 参数 | 类型 | 说明 |
|------|------|------|
| `file` | String | PDF 文件路径 |
| `fields` | HashMap<String, String> | 字段名到值的映射 { "field_name": "value" } |

**返回值**: `String` — 输出文件路径

**错误**: "PDF 中未找到可填写表单" / "字段 XXX 不存在于表单中"

#### 核心逻辑

```rust
pub fn fill_pdf_form(input_path: &str, output_path: &str, fields: &HashMap<String, String>) -> Result<(), String> {
    let mut doc = Document::load(input_path)?;
    doc.decompress();

    // 1. 获取 AcroForm 根字典
    let root = doc.trailer.get(b"Root")?.as_reference()?;
    let root_dict = doc.get_dictionary(root)?;
    let acroform_ref = root_dict.get(b"AcroForm")?.as_reference()?;
    let acroform = doc.get_dictionary_mut(acroform_ref)?;

    // 2. 获取 Fields 数组
    let fields_array_id = acroform.get(b"Fields")?.as_reference()?;
    let fields_array = doc.get_object_mut(fields_array_id)?.as_array_mut()?;

    // 3. 遍历字段引用，按名称匹配并设置 /V
    for field_ref in fields_array.iter_mut() {
        if let Ok(ref_id) = field_ref.as_reference() {
            if let Ok(field_dict) = doc.get_dictionary_mut(ref_id) {
                if let Ok(name_obj) = field_dict.get(b"T") {
                    if let Ok(name_bytes) = name_obj.as_str() {
                        let name = String::from_utf8_lossy(name_bytes).to_string();
                        if let Some(value) = fields.get(&name) {
                            field_dict.set("V", Object::String(value.as_bytes().to_vec(), StringFormat::Literal));
                            field_dict.set("Ff", Object::Integer(0)); // 清除只读标记
                        }
                    }
                }
            }
        }
    }

    doc.save(output_path)?;
    Ok(())
}
```

#### 实现步骤

1. 在 `pdf_ops.rs` 实现 `fill_pdf_form()`
2. 在 `commands.rs` 实现 `fill_pdf_form` 命令
3. 在 `lib.rs` 注册命令
4. 前端 `CMD_MAP` 添加映射（output: 'single'）
5. 测试：用含 AcroForm 的 PDF 验证

---

### 4.2 form-creator — 创建可填写表单

**难度**: ★★★ | **优先级**: P0 | **类型**: 新建文档

#### 技术方案

在前端定义表单字段布局，后端构建含 AcroForm 字典和字段小部件的 PDF。
关键点：构建 Widget 注释字典，关联字段名，设置 `/Type /Annot`。

#### API 定义

```rust
#[derive(Serialize, Deserialize)]
pub struct FormField {
    pub name: String,        // 字段名
    pub field_type: String,  // "text" | "checkbox"
    pub x: f32,              // 左坐标
    pub y: f32,              // 底部坐标
    pub width: f32,
    pub height: f32,
    pub value: Option<String>, // 默认值
    pub page: u32,            // 所在页码 (1-based)
}

#[tauri::command]
pub fn create_pdf_form(
    page_size: Option<String>,   // "A4" | "Letter"
    fields: Vec<FormField>,
) -> Result<String, String>
```

**返回值**: `String` — 输出文件路径

#### 核心逻辑

1. 创建一个空白 A4/Letter PDF 页面
2. 构建 AcroForm 根字典（包含 `/NeedAppearances true`）
3. 对每个字段：
   a. 创建字段字典（`/T` 字段名, `/FT` 类型, `/V` 值, `/Ff` 标志）
   b. 创建 Widget 注释字典（`/Type /Annot`, `/Subtype /Widget`, `/Rect`, `/P`）
   c. 字段与 Widget 双向关联
4. 将字段加入 AcroForm Fields 数组
5. Widget 注释加入页面 Annots 数组

#### 实现步骤

1. 定义 `FormField` 结构体（可放到 `commands.rs` 或新建 `types.rs`）
2. 实现 `create_pdf_form()` 核心逻辑
3. 注册命令
4. 前端构建表单设计器 UI

---

### 4.3 annotate — 注释 PDF

**难度**: ★★★ | **优先级**: P0 | **类型**: 单文件处理

#### 技术方案

在 PDF 页面上添加文本注释（/Subtype /Text）或高亮注释（/Subtype /Highlight）。
注释字典添加为页面 Annots 数组的条目。

#### API 定义

```rust
#[derive(Serialize, Deserialize)]
pub struct PdfAnnotation {
    pub annot_type: String,  // "text" | "highlight"
    pub page: u32,           // 1-based 页码
    pub x: f32, pub y: f32,  // 坐标
    pub width: f32, pub height: f32,
    pub content: String,     // 注释文本
    pub color: Option<String>, // 颜色 #RRGGBB
}

#[tauri::command]
pub fn annotate_pdf(file: String, annotations: Vec<PdfAnnotation>) -> Result<String, String>
```

**返回值**: `String` — 输出文件路径

#### 核心逻辑

```rust
pub fn annotate_pdf(input_path: &str, output_path: &str, annotations: &[PdfAnnotation]) -> Result<(), String> {
    let mut doc = Document::load(input_path)?;

    for annot in annotations {
        if annot.page == 0 || annot.page > doc.get_pages().len() as u32 {
            return Err(format!("页码 {} 无效", annot.page));
        }

        // 1. 获取页面的对象 ID
        let (_, page_id) = doc.get_pages().iter().nth((annot.page - 1) as usize).unwrap();

        // 2. 构建注释字典
        let mut annot_dict = Dictionary::new();
        annot_dict.set("Type", Object::Name("Annot".as_bytes().to_vec()));
        match annot.annot_type.as_str() {
            "text" => annot_dict.set("Subtype", Object::Name("Text".as_bytes().to_vec())),
            "highlight" => annot_dict.set("Subtype", Object::Name("Highlight".as_bytes().to_vec())),
            _ => return Err(format!("不支持的注释类型: {}", annot.annot_type)),
        }
        annot_dict.set("Rect", Object::Array(vec![
            Object::Real(annot.x), Object::Real(annot.y),
            Object::Real(annot.x + annot.width), Object::Real(annot.y + annot.height),
        ]));
        annot_dict.set("Contents", Object::String(annot.content.as_bytes().to_vec(), StringFormat::Literal));
        annot_dict.set("P", Object::Reference(*page_id));

        // 3. 可选颜色
        if let Some(color) = &annot.color {
            let (r, g, b) = hex_to_rgb(color)?;
            annot_dict.set("C", Object::Array(vec![
                Object::Real(r), Object::Real(g), Object::Real(b),
            ]));
        }

        let annot_id = doc.add_object(Object::Dictionary(annot_dict));

        // 4. 添加到页面的 Annots 数组
        if let Ok(dict) = doc.get_dictionary_mut(*page_id) {
            let mut annots = dict.get(b"Annots").ok()
                .and_then(|o| o.as_array().ok().cloned())
                .unwrap_or_else(Vec::new);
            annots.push(Object::Reference(annot_id));
            dict.set("Annots", Object::Array(annots));
        }
    }

    doc.save(output_path)?;
    Ok(())
}
```

---

### 4.4 replace-text — PDF 文字替换

**难度**: ★★★ | **优先级**: P0 | **类型**: 单文件处理

#### 技术方案

解析页面内容流中的文本操作符 `Tj`/`TJ`，查找匹配字符串并替换。
难点：PDF 内容流可能分段编码（同一文本跨多个 Tj 操作符）。

#### API 定义

```rust
#[derive(Serialize, Deserialize)]
pub struct TextReplacement {
    pub old_text: String,
    pub new_text: String,
    pub page: Option<u32>,  // None = 所有页面
}

#[tauri::command]
pub fn replace_pdf_text(file: String, replacements: Vec<TextReplacement>) -> Result<String, String>
```

**返回值**: `String` — 输出文件路径

#### 核心逻辑

```rust
pub fn replace_pdf_text(input_path: &str, output_path: &str, replacements: &[TextReplacement]) -> Result<(), String> {
    let mut doc = Document::load(input_path)?;
    doc.decompress();

    for (page_num, &page_id) in doc.get_pages().values().enumerate() {
        let page_idx = page_num as u32 + 1;

        // 检查此页面是否有替换
        let page_replacements: Vec<&TextReplacement> = replacements.iter()
            .filter(|r| r.page.is_none() || r.page == Some(page_idx))
            .collect();
        if page_replacements.is_empty() { continue; }

        // 获取页面内容流
        if let Ok(content) = doc.get_page_content(page_id) {
            let mut content_str = String::from_utf8_lossy(&content).to_string();

            for r in &page_replacements {
                // 在内容流文本操作符内查找并替换
                // PDF 文本出现在 (...)Tj 或 [(...)num (...)]TJ 中
                content_str = replace_in_pdf_content(&content_str, &r.old_text, &r.new_text);
            }

            doc.set_page_content(page_id, content_str.into_bytes())
                .map_err(|e| format!("设置页面内容失败: {}", e))?;
        }
    }

    doc.save(output_path)?;
    Ok(())
}
```

**辅助函数** `replace_in_pdf_content`：
- 使用正则（或手工解析）提取 `(...)` 内的文本
- 对括号内的字符串做替换
- 注意转义字符 `\(` 和 `\)` 需要跳过

---

### 4.5 redact — 标记密文

**难度**: ★★ | **优先级**: P0 | **类型**: 单文件处理

#### 技术方案

在指定区域上方绘制黑色（或自定义颜色）矩形，覆盖敏感文本。
通过内容流追加填充矩形指令实现。

#### API 定义

```rust
#[derive(Serialize, Deserialize)]
pub struct RedactRegion {
    pub page: u32,
    pub x: f32, pub y: f32,
    pub width: f32, pub height: f32,
    pub color: Option<String>,     // #000000 默认
}

#[tauri::command]
pub fn redact_pdf(file: String, regions: Vec<RedactRegion>) -> Result<String, String>
```

**返回值**: `String` — 输出文件路径

**核心逻辑**: 类似 add_watermark，但绘制实心矩形而非半透明文字。

```rust
let content = format!(
    "q {r} {g} {b} rg {x:.1} {y:.1} {w:.1} {h:.1} re f Q\n",
    ...
);
doc.add_page_contents(page_id, content.into_bytes());
```

---

### 4.6 overlay — PDF 叠加

**难度**: ★★★ | **优先级**: P0 | **类型**: 双文件处理

#### 技术方案

将一个 PDF（叠加层）的页面内容流合并到另一个 PDF（基础层）的对应页面上。
类似于水印但使用整个页面作为源。

#### API 定义

```rust
#[tauri::command]
pub fn overlay_pdf(
    base_file: String,      // 基础 PDF
    overlay_file: String,  // 叠加 PDF
    page_mapping: Option<String>, // "1=1,2=1" (叠加页→基础页)
    position: Option<String>, // "center" | "topleft" | "stretch"
    opacity: Option<f32>,
) -> Result<String, String>
```

**返回值**: `String` — 输出文件路径

#### 核心逻辑

1. 加载基础文档和叠加文档
2. 根据 page_mapping 确定页面对应关系（默认叠加第1页→所有基础页）
3. 对每对(叠加页, 基础页)：
   a. 提取叠加页的内容流
   b. 在内容流前插入 cm 变换（缩放到适配位置）
   c. 追加到基础页的内容流末尾
4. 保持基础文档的对象结构不变

---

### 4.7 n-up — 每页页面数

**难度**: ★★★ | **优先级**: P0 | **类型**: 单文件处理

#### 技术方案

将 N 个源页面缩放并拼合到一个目标页面上。常见模式：2-up (2列1行), 4-up (2x2)。
通过操作内容流的 cm（变换矩阵）和页面 MediaBox 实现。

#### API 定义

```rust
#[tauri::command]
pub fn n_up_pdf(
    file: String,
    columns: u32,        // 列数 (2)
    rows: u32,          // 行数 (1)
    page_size: Option<String>, // "A4" | "Letter"
    layout: Option<String>,   // "ltr" | "rtl" 阅读顺序
) -> Result<String, String>
```

**返回值**: `String` — 输出文件路径

#### 核心逻辑

1. 加载源文档，获取所有页面
2. 计算目标页面尺寸（源页面缩放后拼合）
3. 分组页码（每 N 页一组）
4. 对每组：
   a. 创建新页面（目标尺寸）
   b. 新建内容流：对每个子页面，添加 cm 变换
   c. 将源页面的内容流对象复制到新内容流
5. 构建新文档

---

### 4.8 optimize — 优化 PDF

**难度**: ★★ | **优先级**: P0 | **类型**: 单文件处理

#### 技术方案

- 移除未使用的对象（对 trailer 进行可达性分析）
- 压缩流（deflate 编码）
- 合并重复资源（字体等）
- 压缩交叉引用表

#### API 定义

```rust
#[tauri::command]
pub fn optimize_pdf(
    file: String,
    level: Option<String>,  // "standard" | "aggressive"
) -> Result<String, String>
```

**返回值**: `String` — 输出文件路径

#### 核心逻辑

```rust
pub fn optimize_pdf(input_path: &str, output_path: &str, level: &str) -> Result<(), String> {
    let doc = Document::load(input_path)?;

    match level {
        "standard" => {
            // 1. 压缩所有流
            doc.compress();
            // 2. 保存（自动压缩交叉引用表）
        }
        "aggressive" => {
            // 1. 解压所有流
            doc.decompress();
            // 2. 移除未引用对象
            // 3. 重新压缩
            doc.compress();
        }
        _ => return Err("无效的优化级别".to_string()),
    }

    doc.save(output_path)?;
    Ok(())
}
```

**注意**: lopdf 的 `compress()`/`decompress()` 已有基本实现。`aggressive` 模式需要额外实现 GC。

---

### 4.9 bookmark — 添加书签

**难度**: ★★★ | **优先级**: P0 | **类型**: 单文件处理

#### 技术方案

PDF 书签存储在文档大纲树（Outlines）中，根条目是 Catalog 字典中的 `/Outlines`。
大纲条目是 `/Type /Outlines` 字典，包含 `/First`, `/Last`, `/Count` 和子条目。

#### API 定义

```rust
#[derive(Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub page: u32,          // 1-based 页码
    pub parent: Option<u32>, // 父书签索引（扁平数组中的位置）
}

#[tauri::command]
pub fn add_bookmarks(file: String, bookmarks: Vec<Bookmark>) -> Result<String, String>
```

**返回值**: `String` — 输出文件路径

#### 核心逻辑

```rust
pub fn add_bookmarks(input_path: &str, output_path: &str, bookmarks: &[Bookmark]) -> Result<(), String> {
    let mut doc = Document::load(input_path)?;
    let pages_map = doc.get_pages();

    // 1. 构建大纲条目字典列表
    let mut outline_items: Vec<ObjectId> = Vec::new();
    let mut parent_items: HashMap<u32, Vec<ObjectId>> = HashMap::new();

    for (idx, bm) in bookmarks.iter().enumerate() {
        // 获取页面对象引用
        let page_ref = pages_map.get(&bm.page)
            .ok_or_else(|| format!("页码 {} 无效", bm.page))?;

        let mut item = Dictionary::new();
        item.set("Title", Object::String(bm.title.as_bytes().to_vec(), StringFormat::Literal));
        item.set("Type", Object::Name("Outlines".as_bytes().to_vec())); // sic
        item.set("Dest", Object::Array(vec![
            Object::Reference(*page_ref),
            Object::Name("XYZ".as_bytes().to_vec()),
            Object::Real(0.0), Object::Real(842.0), Object::Real(0.0),
        ]));
        item.set("Parent", Object::Reference(ObjectId(0, 0))); // placeholder

        let id = doc.add_object(Object::Dictionary(item));
        outline_items.push(id);

        // 记录父子关系
        match bm.parent {
            Some(p) => parent_items.entry(p).or_default().push(id),
            None => parent_items.entry(u32::MAX).or_default().push(id),
        }
    }

    // 2. 构建树结构（设置 /First, /Last, /Next, /Prev, /Parent）
    // 顶级条目 -> 根大纲
    let top_ids = parent_items.remove(&u32::MAX).unwrap_or_default();
    if top_ids.is_empty() {
        return Err("至少需要一个顶级书签".to_string());
    }

    let root_id = doc.new_object_id();
    let mut root = Dictionary::new();
    root.set("Type", Object::Name("Outlines".as_bytes().to_vec()));
    root.set("First", Object::Reference(top_ids[0]));
    root.set("Last", Object::Reference(*top_ids.last().unwrap()));
    root.set("Count", Object::Integer(top_ids.len() as i64));
    doc.objects.insert(root_id, Object::Dictionary(root));

    // 设置顶级条目之间的 /Next, /Prev
    // ... (遍历 top_ids 设置链式关系)

    // 3. 将根大纲关联到 Catalog
    if let Ok(root_ref) = doc.trailer.get(b"Root")?.as_reference() {
        if let Ok(catalog) = doc.get_dictionary_mut(root_ref) {
            catalog.set("Outlines", Object::Reference(root_id));
        }
    }

    doc.save(output_path)?;
    Ok(())
}
```

---

### 4.10 split-half — 页面裁切为两半

**难度**: ★★ | **优先级**: P0 | **类型**: 单文件处理

#### 技术方案

将每个页面分为左右两半（适用于书本扫描件），创建两个页面：左半页和右半页。

#### API 定义

```rust
#[tauri::command]
pub fn split_page_half(file: String) -> Result<String, String>
```

**返回值**: `String` — 合并后的 PDF 文件路径

#### 核心逻辑

1. 加载文档
2. 对每页：
   a. 获取 MediaBox（宽 w, 高 h）
   b. 创建左半页（MediaBox: [0, 0, w/2, h]，内容流 cm 变换）
   c. 创建右半页（MediaBox: [0, 0, w/2, h]，内容流 cm 平移缩放）
3. 所有新页面重组为输出文档

---

## 5. P1 — 安全与文档操作

---

### 5.1 protect — 加密保护 PDF（完善现有占位）

**难度**: ★★ | **优先级**: P1 | **类型**: 单文件处理

#### 技术方案

lopdf 0.35 支持基本的 RC4 加密（40-bit）。对于更强的 AES 加密，需要研究 lopdf 的加密支持程度。
如果 lopdf 不支持 AES-128，考虑使用 `aes-gcm` crate 手动实现加密字典。

#### API 定义

```rust
#[tauri::command]
pub fn protect_pdf(file: String, password: String, method: Option<String>) -> Result<String, String>
// method: "rc4" (默认) | "aes128" | "aes256"
```

**修正现有实现**：替换 pdf_ops.rs:910-916 的桩代码。

---

### 5.2 qr-generator — 生成二维码（完善现有占位）

**难度**: ★ | **优先级**: P1 | **类型**: 新建图像

#### 技术方案

添加 `qrcode` crate，生成 QR 码图像。

**Cargo.toml 新增依赖**：

```toml
qrcode = "0.14"
```

#### API 定义

```rust
#[tauri::command]
pub fn generate_qr(text: String, size: Option<u32>) -> Result<String, String>
// size: 像素尺寸，默认 300
```

#### 核心逻辑

```rust
pub fn generate_qr(text: &str, output_path: &str, size: u32) -> Result<(), String> {
    let code = QrCode::new(text).map_err(|e| format!("二维码生成失败: {}", e))?;
    let img = code.render()
        .min_dimensions(size, size)
        .dark_color(Color::Rgb(RGB::new(0, 0, 0)))
        .light_color(Color::Rgb(RGB::new(255, 255, 255)))
        .build();
    img.save(output_path).map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}
```

---

### 5.3 compare — 比较 PDF 文件

**难度**: ★★★ | **优先级**: P1 | **类型**: 双文件处理

#### 技术方案

文本级比较：逐页提取文本，用 `similar` crate 做 diff。
未来可扩展为图像级比较（需 pdf-to-img 先实现）。

**Cargo.toml 新增依赖**：

```toml
similar = "2"
```

#### API 定义

```rust
#[derive(Serialize)]
pub struct DiffResult {
    pub page: u32,
    pub additions: Vec<String>,
    pub deletions: Vec<String>,
    pub changes: Vec<(String, String)>, // (old, new)
}

#[tauri::command]
pub fn compare_pdfs(file_a: String, file_b: String) -> Result<Vec<DiffResult>, String>
```

**返回值**: `Vec<DiffResult>` — 差异列表（前端高亮展示，非文件路径）

---

### 5.4 pdf-to-img — PDF 转图像（完善现有占位）

**难度**: ★★★ | **优先级**: P1 | **类型**: 单文件处理

#### 技术方案

lopdf 本身无法渲染 PDF（它是结构操作库）。需要渲染引擎：

| 方案 | 优点 | 缺点 |
|------|------|------|
| `pdfium-render` | 纯 Rust、跨平台 | Cargo 编译慢，绑定 PDFium |
| `poppler` (系统命令) | 质量高、成熟 | 需要用户安装 `pdftoppm` |
| `resvg` | 纯 Rust | 只支持 SVG，需 SVG 中间格式 |

**推荐方案**: 优先使用 `poppler` 的 `pdftoppm` 命令（fallback），可选集成 `pdfium-render`。

#### API 定义

```rust
#[tauri::command]
pub fn pdf_to_images(
    file: String,
    format: Option<String>,  // "png" | "jpg"
    dpi: Option<u32>,       // 默认 150
    pages: Option<String>,  // "all" | "1-3" | "1,3,5"
) -> Result<Vec<String>, String>
```

---

### 5.5 repair — 修复 PDF

**难度**: ★★★ | **优先级**: P1 | **类型**: 单文件处理

#### 技术方案

PDF 修复包括：
- 重建交叉引用表（xref）
- 修复无效的对象引用
- 修复页面树/目录结构
- 去除损坏的流

#### API 定义

```rust
#[tauri::command]
pub fn repair_pdf(file: String, aggressive: Option<bool>) -> Result<String, String>
```

**返回值**: `String` — 修复后的文件路径

#### 核心逻辑

1. 尝试 `Document::load()`，捕获错误
2. 如果 xref 损坏，线性扫描文件查找 `obj`/`endobj` 重建对象表
3. 验证 Catalog 和 Pages 树结构，缺失则重建
4. 删除无法解析的对象
5. 保存为新文件

---

## 6. P2 — 格式转换 (LibreOffice)

### 6.1 通用方案: LibreOffice CLI 转换

适用于: word-to-pdf, ppt-to-pdf, excel-to-pdf, rtf-to-pdf,
        pdf-to-word, pdf-to-ppt, pdf-to-excel

#### 技术方案

所有依赖 LibreOffice 的转换使用同一架构：通过 `std::process::Command` 调用
`soffice` 命令行进行转换。

```rust
pub enum ConvertDirection {
    ToPdf,
    FromPdf(String), // 目标格式扩展名
}

pub fn convert_via_libreoffice(input_path: &str, output_ext: &str, dir: ConvertDirection) -> Result<String, String> {
    let output_dir = temp_dir();
    let output_path = Path::new(&output_dir)
        .join(format!("converted.{}", output_ext))
        .to_string_lossy()
        .to_string();

    let status = std::process::Command::new("soffice")
        .arg("--headless")
        .arg("--convert-to")
        .arg(output_ext)
        .arg("--outdir")
        .arg(&output_dir)
        .arg(input_path)
        .status()
        .map_err(|e| format!("LibreOffice 未安装或执行失败: {}\n请从 https://libreoffice.org 下载安装", e))?;

    if !status.success() {
        return Err("LibreOffice 转换失败，请检查文件格式".to_string());
    }

    Ok(output_path)
}
```

#### 命令列表

| 功能 | output_ext | 说明 |
|------|-----------|------|
| word-to-pdf | "pdf" | .doc/.docx → PDF |
| ppt-to-pdf | "pdf" | .ppt/.pptx → PDF |
| excel-to-pdf | "pdf" | .xls/.xlsx → PDF |
| rtf-to-pdf | "pdf" | .rtf → PDF |
| pdf-to-word | "docx" | PDF → .docx |
| pdf-to-ppt | "pptx" | PDF → .pptx |
| pdf-to-excel | "xlsx" | PDF → .xlsx |

**注意事项**：
- LibreOffice 必须安装且 `soffice` 在 PATH 中
- 首次启动 LibreOffice 较慢（约 5-10 秒）
- 转换为新格式：
  - 创建 `convert_ops.rs` 模块统一管理
  - 命令名清除 `-` 为 `_`：如 `word_to_pdf`

---

### 6.2 txt-to-pdf — 文本转 PDF

**难度**: ★ | **P2**

使用 lopdf 构建文本页面，每页约 50 行。

```rust
#[tauri::command]
pub fn text_to_pdf(file: String, page_size: Option<String>, font_size: Option<u32>) -> Result<String, String>
```

实现：逐行读取文本，构建 PDF 内容流（Tj 操作符），分页处理。

---

### 6.3 markdown-to-pdf — Markdown 转 PDF

**难度**: ★★ | **P2**

使用 `markdown` crate 将 Markdown 渲染为简单 HTML 或直接转换为 PDF 内容流。
或者：通过 LibreOffice（需要先转 DOCX）或 Pandoc（如果有）。

**Cargo.toml 新增依赖**：

```toml
markdown = "1.0"   # 或 pulldown-cmark
```

方案：Markdown → HTML → 嵌入 PDF（用 lopdf 构建文本页面）。
更好方案：Markdown → LibreOffice (需要 pandoc 或 writer 过滤器)。

---

### 6.4 web-to-pdf — 网页转 PDF

**难度**: ★★★ | **P2**

**方案一**: `headless_chrome` crate（控制 Chrome/Chromium）
**方案二**: 使用系统命令 `wkhtmltopdf`（需要用户安装）

推荐方案二作为初始实现，因为更简单。

```rust
#[tauri::command]
pub fn web_to_pdf(url: String, options: WebToPdfOptions) -> Result<String, String>

pub struct WebToPdfOptions {
    pub page_size: Option<String>,  // "A4"
    pub landscape: Option<bool>,
    pub margins: Option<String>,   // "10mm"
}
```

---

### 6.5 pdf-to-html — PDF 转 HTML

**难度**: ★★ | **P2**

提取文本 + 图像，构建响应式 HTML 页面。

```rust
#[tauri::command]
pub fn pdf_to_html(file: String) -> Result<String, String>
```

核心逻辑：逐页提取文本，包装 HTML 模板，嵌入图片（base64 内联）。

---

### 6.6 epub-to-pdf / pdf-to-epub

**难度**: ★★ | **P2**

- epub-to-pdf: 使用 LibreOffice 转换或 `epub` crate 提取后重建
- pdf-to-epub: 提取文本 + `epub-builder` crate 生成 EPUB

**Cargo.toml 新增依赖**：

```toml
epub-builder = "0.7"   # PDF→EPUB
```

---

## 7. P3 — 前端辅助功能

这些功能以后端辅助为主，核心逻辑在前端。

### 7.1 invoice-creator — 创建账单

前端实现表单 UI，收集用户输入，调用后端生成 PDF。

```rust
#[tauri::command]
pub fn create_invoice_pdf(data: InvoiceData) -> Result<String, String>

pub struct InvoiceData {
    pub title: String,
    pub invoice_no: String,
    pub date: String,
    pub from: CompanyInfo,
    pub to: CompanyInfo,
    pub items: Vec<InvoiceItem>,
    pub tax_rate: Option<f32>,
    pub notes: Option<String>,
    pub logo_path: Option<String>,
}

pub struct InvoiceItem {
    pub description: String,
    pub quantity: u32,
    pub unit_price: f32,
}
```

核心逻辑：用 lopdf 构建多页 PDF（表格、文本布局、可选 logo 图片）。

### 7.2 app-creator — 求职申请书

类似 invoice-creator，前端表单收集信息，后端构建 PDF。

```rust
#[tauri::command]
pub fn create_application_pdf(data: ApplicationData) -> Result<String, String>
```

包含：姓名、联系方式、教育经历、工作经历、技能等。

### 7.3 cam-to-pdf — 摄像头创建 PDF

前端使用 WebRTC / `getUserMedia` 拍照，将 base64 图像传到后端合成为 PDF。

命令复用 `images_to_pdf`（已有实现），前端负责捕获图像。

### 7.4 pwd-generator — 生成密码

**纯前端实现**，无需 Rust 后端。

```typescript
// 在前端 src/utils/password.ts 中实现
function generatePassword(length: number, options: PasswordOptions): string
```

### 7.5 viewer — 查看 PDF 和文件

基于已集成的 `pdfjs-dist`，纯前端实现。无需新增后端命令。
`read_pdf_bytes` 命令已存在用于预览。

---

## 8. P4 — 高级功能与系统依赖

### 8.1 ocr — PDF 文本识别

**难度**: ★★★ | **P4**

**方案**: Tesseract OCR + `leptess` crate（Rust 绑定）。

```toml
# Cargo.toml
leptess = "0.14"   # 需要 tesseract 系统库 + 语言包
```

处理流程：
1. PDF → 图像（调用 pdf_to_images）
2. 每张图像 → Tesseract OCR → 文本
3. 文本覆盖在原图像上（不可见文本层）

### 8.2 pdf-to-pdfa — PDF/A 转换

**难度**: ★★★★ | **P4**

PDF/A 是长期归档格式，要求：
- 所有字体必须嵌入
- 无加密
- 无音频/视频
- 颜色空间受限制
- 元数据需 XMP 格式

需要专门的 PDF/A 库或复杂的 lopdf 操作。

### 8.3 edit — PDF 编辑

**难度**: ★★★★★ | **P4**

直接编辑 PDF 的文本/图像内容是最复杂的功能。需要：
- 完整解析 PDF 内容流操作符
- 识别文本位置/字体/大小
- 修改后重新编码内容流
- 处理 CID/TTF 字体编码

建议：如果确实需要此功能，考虑集成商业库或使用系统级编辑器。

---

## 9. 附录: 依赖清单

### 9.1 需要新增的 Rust crate

| Crate | 版本 | 用途 | 优先级 |
|-------|------|------|--------|
| `qrcode` | 0.14 | 二维码生成 | P1 |
| `similar` | 2 | PDF 文本比较 | P1 |
| `markdown` / `pulldown-cmark` | latest | Markdown→PDF | P2 |
| `epub-builder` | 0.7 | PDF→EPUB | P2 |
| `pdfium-render` | latest | PDF→图像渲染 | P1 |
| `leptess` | 0.14 | OCR 文本识别 | P4 |
| `headless_chrome` | latest | 网页→PDF | P2 |

### 9.2 需要安装的系统依赖

| 依赖 | 用途 | 安装方式 | 优先级 |
|------|------|----------|--------|
| LibreOffice | Office 文档 ↔ PDF | https://libreoffice.org | P2 |
| Tesseract OCR | PDF 文本识别 | `apt install tesseract` / 官方安装包 | P4 |
| Poppler (pdftoppm) | PDF→图像 | `apt install poppler-utils` / 官方安装包 | P1 |
| Chromium/Chrome | 网页→PDF | 系统浏览器 | P2 |

### 9.3 功能优先级路线图

```
v1.1 (P0 核心PDF操作)
├── fill          — 填写PDF表单
├── form-creator  — 创建可填写表单
├── annotate      — 注释PDF
├── replace-text  — PDF文字替换
├── redact        — 标记密文
├── overlay       — PDF叠加
├── n-up          — 每页页面数
├── optimize      — 优化PDF
├── bookmark      — 添加书签
└── split-half    — 页面裁切为两半

v1.2 (P1 安全与文档操作)
├── protect       — 完善PDF加密
├── qr-generator  — 二维码生成
├── compare       — 比较PDF文件
├── pdf-to-img    — PDF转图像
├── repair        — 修复PDF
└── viewer        — PDF预览(前端)

v2.0 (P2 格式转换)
├── word-to-pdf / pdf-to-word
├── ppt-to-pdf / pdf-to-ppt
├── excel-to-pdf / pdf-to-excel
├── txt-to-pdf
├── markdown-to-pdf
├── web-to-pdf
├── pdf-to-html
├── epub-to-pdf / pdf-to-epub
└── rtf-to-pdf

v2.1 (P3 前端辅助)
├── pwd-generator (纯前端)
├── invoice-creator
├── app-creator
└── cam-to-pdf

v3.0 (P4 高级功能)
├── ocr
├── pdf-to-pdfa
└── edit (长期目标)
```

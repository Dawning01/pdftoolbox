# PdfToolbox

一个基于 **Rust + Tauri 2.x** 的本地 PDF 处理桌面应用。所有操作在本地完成，无需联网。

## 技术栈

- **前端**: React 19 + TypeScript 5.8 + Vite 6 + Tailwind CSS v4 + motion (Framer Motion)
- **后端**: Rust + Tauri 2.11 + `lopdf` (PDF 处理) + `image` (图像处理) + `pdf-extract` (文本提取)
- **桌面**: Tauri 2.x (WebView2), 支持 Windows/macOS/Linux

## 常用命令

```bash
npm run dev          # 启动 Vite 前端开发服务器 (port 3000)
npm run tauri dev    # 启动 Tauri 开发模式 (含前端 + Rust 热重载)
npm run tauri build  # 生产构建，生成安装包 (exe/msi/dmg)
npm run build        # 仅构建前端
npm run lint         # TypeScript 类型检查
```

## 项目结构

```
pdftoolbox/
├── src/                       # React 前端
│   ├── App.tsx                # 主页：搜索、分类导航、工具卡片网格
│   ├── ToolDetailView.tsx     # 工具详情页：文件选择 + 设置 + Tauri 命令调用
│   ├── types.ts               # Tool/Category 接口定义
│   ├── toolbox-config.json    # 配置驱动：工具定义清单
│   ├── main.tsx               # React 入口
│   └── index.css              # Tailwind 样式
├── src-tauri/                 # Rust 后端
│   ├── src/
│   │   ├── main.rs            # Windows 入口
│   │   ├── lib.rs             # Tauri Builder + 命令注册
│   │   ├── commands.rs        # Tauri 命令处理层
│   │   └── pdf_ops.rs         # PDF 处理核心 (merge/split/compress/rotate 等)
│   ├── Cargo.toml             # Rust 依赖
│   ├── tauri.conf.json        # Tauri 窗口/构建配置
│   └── capabilities/          # 权限配置 (dialog/shell)
├── vite.config.ts
└── package.json
```

## 架构说明

### 数据流

```
用户选择文件 (Tauri 原生对话框) → 文件路径传给前端
  → 用户点击处理 → invoke Tauri 命令 (含路径 + 设置参数)
    → Rust 后端处理 (lopdf) → 输出到临时目录 → 返回路径给前端
      → 前端显示完成状态 → 用户打开文件/所在文件夹
```

### 分割功能特殊数据流

```
用户选择分割模式（按页分割/指定页码分割）
  → 用户点击处理 → invoke split_pdf (含 pages_per_group 或 ranges)
    → Rust 后端在 %TEMP%/pdftoolbox/{文件名}_{时间戳}/ 目录下创建多个 PDF
    → 返回 SplitResult { files: [{path, name, pages}], output_dir }
      → 前端显示文件卡片横向轮播 → 点击切换主预览
```

### 配置驱动

工具定义在 `src/toolbox-config.json`，和原来的 web 原型共用同一配置格式。前端根据 `tool.id` 映射到对应的 Tauri 命令。

### 命令映射

`ToolDetailView.tsx` 中的 `CMD_MAP` 将每个工具 ID 映射到 Rust 命令和参数。

### 已实现的 Rust 后端命令

| 命令 | 功能 | PDF 处理库 |
|------|------|-----------|
| `merge_pdfs` | 合并 PDF | lopdf (对象拷贝 + ID 重映射) |
| `split_pdf` | 拆分 PDF（指定页码分组） | lopdf (删除无关页面) |
| `split_pdf_by_pages` | 按页分割 PDF（每 N 页一组） | lopdf (删除无关页面) |
| `compress_pdf` | 压缩 PDF | lopdf (流压缩/解压) |
| `rotate_pages` | 旋转页面 | lopdf (修改 Rotate 字典) |
| `delete_pages` | 删除页面 | lopdf (delete_pages) |
| `extract_pages` | 提取页面 | lopdf (反向删除) |
| `reorder_pages` | 重排页面 | lopdf (新文档 + 对象拷贝) |
| `add_watermark` | 添加水印 | lopdf (内容流追加) |
| `add_page_numbers` | 添加页码 | lopdf (内容流追加) |
| `pdf_to_text` | 提取文本 | pdf-extract |
| `images_to_pdf` | 图片转 PDF | lopdf + image |
| `crop_pdf` | 裁剪页面 | lopdf (修改 MediaBox) |
| `resize_pdf` | 调整页面大小 | lopdf (修改 MediaBox) |
| `flatten_pdf` | 扁平化 PDF | lopdf (移除 AcroForm) |
| `protect_pdf` | 加密 PDF | 暂不支持 (lopdf 加密有限) |
| `unlock_pdf` | 解密 PDF | lopdf (decrypt) |
| `get_pdf_info` | 读取元数据 | lopdf (trailer Info) |
| `set_pdf_info` | 设置元数据 | lopdf (Info 字典) |
| `heic_to_jpg` | HEIC 转 JPG | image (需 libheif) |
| `webp_to_jpg` | WebP 转 JPG | image |
| `extract_images` | 提取图片 | lopdf (XObject 解析) |

### 未实现/待定功能

- `edit` / `ocr` / `repair` / `split-half` 等标记为 `status: "pending"`
- Word/PPT/Excel 互转需要 LibreOffice 集成
- QR 码生成需要 `qrcode` crate
- PDF/A 转换需要额外 lib

## Tauri v2 注意事项

### 命令参数命名

**前端 invoke 传参必须使用 camelCase**，Tauri v2 会自动映射到 Rust 的 snake_case 参数名。

```typescript
// Rust: fn split_pdf_pages(file: String, pages_per_group: u32)
// 前端调用：
await invoke('split_pdf_pages', {
  file: 'path.pdf',
  pagesPerGroup: 2,  // camelCase → Rust pages_per_group
});
```

如果传 snake_case 键名（如 `pages_per_group`），Tauri 会将该键视为额外参数忽略，Rust 端 `Option` 参数收到 `None`，非 `Option` 参数报错 `missing required key`。

所有现有命令的参数名恰好是 camelCase = snake_case 的短词（`file`、`level`、`pages`、`angle`），所以此问题此前未暴露。

### Rust 命令设计

避免一个命令包含多个 `Option` 参数来区分不同模式。应拆分为**独立的 Tauri 命令**，每个命令的参数尽量为必填（非 `Option`），减少反序列化歧义：

```rust
// ❌ 不推荐：多 Option 参数
fn split_pdf(file: String, ranges: Option<String>, pages_per_group: Option<u32>)

// ✅ 推荐：独立命令 + 必填参数
fn split_pdf_pages(file: String, pages_per_group: u32)
fn split_pdf_ranges(file: String, ranges: Option<String>)
```

## 编码规范

### Rust 函数注释

所有 Rust 函数（`pdf_ops.rs` 和 `commands.rs`）必须使用中文 `///` 文档注释说明功能。注释位于 `#[tauri::command]` 属性之前，简要描述函数用途、参数含义和注意事项。

```rust
/// 合并多个 PDF 文件为一个：加载所有 PDF，重映射对象 ID 避免冲突，合并页面树到同一文档
pub fn merge_pdfs(input_paths: &[String], output_path: &str) -> Result<(), String> {

/// 添加页码：支持六种位置（top-left/center/right，bottom-left/center/right），可指定起始数字
#[tauri::command]
pub fn add_page_numbers(
```

- `pdf_ops.rs`：核心处理函数，用 `///` 说明算法和边界情况
- `commands.rs`：Tauri 命令层，用 `///` 说明前端调用时需传入的参数和默认值
- 测试辅助函数也用 `///` 注释说明用途
- 错误消息使用中文

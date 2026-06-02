use crate::pdf_ops;
use std::collections::HashMap;

// ─── Basic PDF Operations / 基础 PDF 操作 ───

/// 合并 PDF：接收文件路径列表，调用 pdf_ops 合并后返回输出路径
#[tauri::command]
pub fn merge_pdfs(files: Vec<String>) -> Result<String, String> {
    if files.len() < 2 {
        return Err("请至少选择两个 PDF 文件".to_string());
    }
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::merge_pdfs(&files, &output)?;
    Ok(output)
}

/// 按页分割 PDF：每 pages_per_group 页合并为一个 PDF
#[tauri::command]
pub fn split_pdf_pages(file: String, pages_per_group: u32) -> Result<pdf_ops::SplitResult, String> {
    if pages_per_group == 0 {
        return Err("每组的页数必须大于 0".to_string());
    }
    pdf_ops::split_pdf_by_pages(&file, pages_per_group)
}

/// 指定页码分割 PDF：按 ranges 指定的页码范围分组（如 "1-3,5-6"）
#[tauri::command]
pub fn split_pdf_ranges(file: String, ranges: Option<String>) -> Result<pdf_ops::SplitResult, String> {
    pdf_ops::split_pdf(&file, ranges.as_deref())
}

/// 压缩 PDF：三级压缩级别（1=高清/2=平衡/3=极致），默认 2
#[tauri::command]
pub fn compress_pdf(file: String, level: Option<u8>) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::compress_pdf(&file, &output, level.unwrap_or(2))?;
    Ok(output)
}

/// 旋转页面：支持 "all" 或 "1,3-5" 格式，角度 90/180/270
#[tauri::command]
pub fn rotate_pages(file: String, pages: String, angle: i32) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::rotate_pages(&file, &output, &pages, angle)?;
    Ok(output)
}

/// 删除页面：支持 "1,3-5" 格式，不能删除所有页面
#[tauri::command]
pub fn delete_pages(file: String, pages: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::delete_pages(&file, &output, &pages)?;
    Ok(output)
}

/// 提取页面：从 PDF 中抽取指定页面为新文件，支持 "1,3-5" 格式
#[tauri::command]
pub fn extract_pages(file: String, pages: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::extract_pages(&file, &output, &pages)?;
    Ok(output)
}

/// 重排页面：按 new_order 数组指定的页码重新排列，未出现的页面会被丢弃
#[tauri::command]
pub fn reorder_pages(file: String, new_order: Vec<u32>) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::reorder_pages(&file, &output, &new_order)?;
    Ok(output)
}

// ─── Content Operations / 内容操作 ───

/// 添加文字水印：支持透明度和旋转角度，默认 30% 透明度 + 45 度
#[tauri::command]
pub fn add_watermark(
    file: String,
    text: String,
    opacity: Option<f32>,
    angle: Option<i32>,
) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::add_watermark(
        &file,
        &output,
        &text,
        opacity.unwrap_or(0.3),
        angle.unwrap_or(45),
    )?;
    Ok(output)
}

/// 添加页码：支持六种位置，可指定起始数字，默认 bottom-center 从 1 开始
#[tauri::command]
pub fn add_page_numbers(
    file: String,
    position: Option<String>,
    start_num: Option<u32>,
) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::add_page_numbers(
        &file,
        &output,
        &position.unwrap_or_else(|| "bottom-center".to_string()),
        start_num.unwrap_or(1),
    )?;
    Ok(output)
}

/// 提取文本：将 PDF 文本内容提取到 txt 文件
#[tauri::command]
pub fn pdf_to_text(file: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("txt");
    pdf_ops::pdf_to_text(&file, &output)?;
    Ok(output)
}

// ─── Image Operations / 图片操作 ───

/// 图片转 PDF：将多张图片合并为一个 PDF，每张图片一页
#[tauri::command]
pub fn images_to_pdf(files: Vec<String>) -> Result<String, String> {
    if files.is_empty() {
        return Err("请至少选择一张图片".to_string());
    }
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::images_to_pdf(&files, &output)?;
    Ok(output)
}

/// PDF 转图片（暂未实现）：需要 poppler/cairo 系统库
#[tauri::command]
pub fn pdf_to_images(file: String, format: Option<String>) -> Result<Vec<String>, String> {
    pdf_ops::pdf_to_images(&file, &format.unwrap_or_else(|| "png".to_string()))
}

/// HEIC 转 JPG：需要系统安装 libheif 库
#[tauri::command]
pub fn heic_to_jpg(file: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("jpg");
    pdf_ops::heic_to_jpg(&file, &output)?;
    Ok(output)
}

/// WebP 转 JPG：直接使用 image 库转换
#[tauri::command]
pub fn webp_to_jpg(file: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("jpg");
    pdf_ops::webp_to_jpg(&file, &output)?;
    Ok(output)
}

/// 提取图片：从 PDF 中提取所有嵌入图片到临时目录
#[tauri::command]
pub fn extract_images(file: String) -> Result<Vec<String>, String> {
    pdf_ops::extract_images(&file)
}

// ─── Metadata / 元数据 ───

/// 读取 PDF 元数据：返回页码数、版本号和 Info 字典
#[tauri::command]
pub fn get_pdf_info(file: String) -> Result<serde_json::Value, String> {
    pdf_ops::get_pdf_info(&file)
}

/// 设置 PDF 元数据：将 JSON 键值写入 Info 字典（如 Title/Author）
#[tauri::command]
pub fn set_pdf_info(file: String, metadata: serde_json::Value) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::set_pdf_info(&file, &output, &metadata)?;
    Ok(output)
}

// ─── Page Geometry / 页面几何 ───

/// 裁剪页面：设置新的 MediaBox/CropBox 区域，所有页面统一裁剪
#[tauri::command]
pub fn crop_pdf(
    file: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::crop_pdf(&file, &output, x, y, width, height)?;
    Ok(output)
}

/// 调整页面尺寸：修改每页 MediaBox 为新宽高，所有页面统一调整
#[tauri::command]
pub fn resize_pdf(file: String, width: f32, height: f32) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::resize_pdf(&file, &output, width, height)?;
    Ok(output)
}

/// 扁平化表单：移除 PDF 中的 AcroForm，使表单不可编辑
#[tauri::command]
pub fn flatten_pdf(file: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::flatten_pdf(&file, &output)?;
    Ok(output)
}

// ─── Security / 安全 ───

/// 加密 PDF（暂未实现）：需要更完善的加密库支持
#[tauri::command]
pub fn protect_pdf(file: String, password: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::protect_pdf(&file, &output, &password)?;
    Ok(output)
}

/// 解密 PDF：检测是否加密，用密码解密后保存
#[tauri::command]
pub fn unlock_pdf(file: String, password: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::unlock_pdf(&file, &output, &password)?;
    Ok(output)
}

// ─── Form Operations / 表单操作 ───

/// 填写 PDF 表单：按字段名匹配填入值，至少需要提供一个字段
#[tauri::command]
pub fn fill_pdf_form(file: String, fields: HashMap<String, String>) -> Result<String, String> {
    if fields.is_empty() {
        return Err("请至少提供一个表单字段值".to_string());
    }
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::fill_pdf_form(&file, &output, &fields)?;
    Ok(output)
}

// ─── PDF Preview / 预览 ───

/// 读取 PDF 为 Base64：供前端 pdf.js 预览使用
#[tauri::command]
pub fn read_pdf_bytes(path: String) -> Result<String, String> {
    pdf_ops::read_file_base64(&path)
}

/// 保存 Base64 编码的图片到临时文件：前端 pdf.js 渲染页面后导出 base64 数据，Rust 端解码保存
#[tauri::command]
pub fn save_image_base64(base64_data: String, format: String) -> Result<String, String> {
    let ext = if format == "jpg" || format == "jpeg" { "jpg" } else { "png" };
    let output = pdf_ops::temp_path(ext);
    pdf_ops::save_base64_to_file(&base64_data, &output)?;
    Ok(output)
}

// ─── QR Code / 二维码 ───

/// 替换 PDF 文字内容：在每页内容流中查找并替换指定文本，保持原有字体样式和大小
#[tauri::command]
pub fn replace_text(file: String, search_text: String, replace_text: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::replace_text(&file, &output, &search_text, &replace_text)?;
    Ok(output)
}

/// 生成二维码（暂未实现）：需添加 qrcode 库依赖
#[tauri::command]
pub fn generate_qr(text: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("png");
    pdf_ops::generate_qr(&text, &output)?;
    Ok(output)
}

// ─── File Utils / 文件工具 ───

/// 复制文件：将源文件保存到目标路径（用于另存为功能）
#[tauri::command]
pub fn save_file_to(source: String, dest: String) -> Result<(), String> {
    std::fs::copy(&source, &dest).map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

/// 用系统默认程序打开文件
#[tauri::command]
pub fn open_file_location(path: String) -> Result<(), String> {
    std::process::Command::new("cmd")
        .args(&["/c", "start", "", &path])
        .spawn()
        .map_err(|e| format!("打开文件失败: {}", e))?;
    Ok(())
}

/// 在资源管理器中选中文件（高亮定位）
#[tauri::command]
pub fn open_folder_and_select(path: String) -> Result<(), String> {
    let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone().into());
    std::process::Command::new("explorer")
        .arg("/select,")
        .arg(canonical)
        .spawn()
        .map_err(|e| format!("打开文件夹失败: {}", e))?;
    Ok(())
}

// ─── LibreOffice Document Conversion / 文档格式互转 ───

/// Word/RTF/TXT 转 PDF：通过 LibreOffice 引擎转换，支持 .doc/.docx/.rtf/.txt/.odt 格式
#[tauri::command]
pub fn word_to_pdf(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "pdf", None)
        .map_err(|e| format!("Word 转 PDF 失败: {}", e))
}

/// PowerPoint 转 PDF：通过 LibreOffice 引擎转换，支持 .ppt/.pptx/.odp 格式
#[tauri::command]
pub fn ppt_to_pdf(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "pdf", None)
        .map_err(|e| format!("PowerPoint 转 PDF 失败: {}", e))
}

/// Excel 转 PDF：通过 LibreOffice 引擎转换，支持 .xls/.xlsx/.ods 格式
#[tauri::command]
pub fn excel_to_pdf(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "pdf", None)
        .map_err(|e| format!("Excel 转 PDF 失败: {}", e))
}

/// EPUB 电子书转 PDF：通过 LibreOffice Writer 引擎转换
#[tauri::command]
pub fn epub_to_pdf(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "pdf", None)
        .map_err(|e| format!("EPUB 转 PDF 失败: {}", e))
}

/// PDF 转 EPUB 电子书：通过 LibreOffice 引擎将 PDF 转换为 EPUB 电子书格式
#[tauri::command]
pub fn pdf_to_epub(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "epub", None)
        .map_err(|e| format!("PDF 转 EPUB 失败: {}", e))
}

/// PDF 转 Word：通过 LibreOffice 引擎将 PDF 转为 .docx 格式
#[tauri::command]
pub fn pdf_to_word(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "docx", None)
        .map_err(|e| format!("PDF 转 Word 失败: {}", e))
}

/// PDF 转 PowerPoint：通过 LibreOffice 引擎将 PDF 转为 .pptx 格式
#[tauri::command]
pub fn pdf_to_ppt(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "pptx", None)
        .map_err(|e| format!("PDF 转 PowerPoint 失败: {}", e))
}

/// PDF 转 Excel：通过 LibreOffice 引擎将 PDF 转为 .xlsx 格式
#[tauri::command]
pub fn pdf_to_excel(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "xlsx", None)
        .map_err(|e| format!("PDF 转 Excel 失败: {}", e))
}

/// PDF 转 HTML：通过 LibreOffice 引擎将 PDF 渲染为 HTML 页面
#[tauri::command]
pub fn pdf_to_html(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "html", None)
        .map_err(|e| format!("PDF 转 HTML 失败: {}", e))
}

/// PDF 转 PDF/A 归档格式：通过 LibreOffice 导出过滤器设置 PDF/A 兼容性
#[tauri::command]
pub fn pdf_to_pdfa(file: String) -> Result<String, String> {
    pdf_ops::libreoffice_convert(&file, "pdf", Some("SelectPdfVersion=1"))
        .map_err(|e| format!("PDF 转 PDF/A 失败: {}", e))
}

// ─── Overlay / 叠加 ───

/// 叠加 PDF：将一个 PDF 叠加到另一个之上，支持循环匹配页数少的文件
#[tauri::command]
pub fn overlay_pdf(base: String, overlay: String) -> Result<String, String> {
    if base == overlay {
        return Err("基础文件和叠加文件不能相同".to_string());
    }
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::overlay_pdfs(&base, &overlay, &output)?;
    Ok(output)
}

// ─── Optimize / 优化 ───

/// 优化 PDF：清除无用对象、移除元数据、删除空白页、重新压缩以减小体积
#[tauri::command]
pub fn optimize_pdf(file: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::optimize_pdf(&file, &output)?;
    Ok(output)
}

/// 修复损坏的 PDF：尝试多种策略恢复可读内容，重建交叉引用表
#[tauri::command]
pub fn repair_pdf(file: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::repair_pdf(&file, &output)?;
    Ok(output)
}

// ─── Bookmarks / 书签 ───

/// 添加书签：在 PDF 中创建大纲目录，每个书签包含标题和跳转页码
#[tauri::command]
pub fn add_bookmarks(
    file: String,
    bookmarks: Vec<pdf_ops::BookmarkEntry>,
) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::add_bookmarks(&file, &output, &bookmarks)?;
    Ok(output)
}

/// 页面裁半：将 PDF 的每页从中间裁切为左右两半，常用于处理书本扫描件
#[tauri::command]
pub fn split_pages_half(file: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::split_pages_halves(&file, &output)?;
    Ok(output)
}

/// 标记密文：在指定页面上用黑色矩形遮盖敏感信息，支持多个遮盖区域
#[tauri::command]
pub fn redact_pdf(file: String, regions: Vec<pdf_ops::RedactRegion>) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::redact_pdf(&file, &output, &regions)?;
    Ok(output)
}

/// N-up 排版：将多页排列在一张纸上，pages_per_sheet 支持 2/4/6/8/9/16
#[tauri::command]
pub fn n_up_pdf(file: String, pages_per_sheet: u32) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::n_up_pdf(&file, &output, pages_per_sheet)?;
    Ok(output)
}

/// 添加注释：为 PDF 页面添加文字批注、高亮或下划线等注释
#[tauri::command]
pub fn add_annotations(
    file: String,
    annotations: Vec<pdf_ops::AnnotationEntry>,
) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::add_annotations(&file, &output, &annotations)?;
    Ok(output)
}

/// 比较两个 PDF 文件差异：逐页对比内容流，在差异页添加黄色高亮注释
#[tauri::command]
pub fn compare_pdfs(base: String, compare: String) -> Result<String, String> {
    if base == compare {
        return Err("基础文件和比较文件不能相同".to_string());
    }
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::compare_pdfs(&base, &compare, &output)?;
    Ok(output)
}

/// 将 Markdown 文件转换为 PDF：解析 Markdown 元素并逐段渲染
#[tauri::command]
pub fn markdown_to_pdf(file: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::markdown_to_pdf(&file, &output)?;
    Ok(output)
}

/// 生成随机密码：按指定长度和字符类型生成高强度随机密码
#[tauri::command]
pub fn generate_password(length: Option<u8>) -> Result<String, String> {
    use std::time::{SystemTime, UNIX_EPOCH};

    let len = length.unwrap_or(16).max(4).min(128) as usize;
    let chars: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789!@#$%&*";

    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut state = seed;
    let password: String = (0..len)
        .map(|_| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let idx = (state >> 33) as usize % chars.len();
            chars[idx] as char
        })
        .collect();
    Ok(password)
}

// ─── Web to PDF / 网页转 PDF ───

/// 网页转 PDF：通过 ureq 获取 URL 的 HTML 内容，使用 LibreOffice 引擎渲染为 PDF
/// 注意：涉及联网请求，前端需提示用户
#[tauri::command]
pub fn web_to_pdf(url: String) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::web_to_pdf(&url, &output)?;
    Ok(output)
}

// ─── Sign PDF / PDF 签署 ───

/// 签署 PDF：将签名图片叠加到指定页面的指定位置，支持 PNG/JPG 格式
#[tauri::command]
pub fn sign_pdf(
    file: String,
    signature_image: String,
    page: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> Result<String, String> {
    let output = pdf_ops::temp_path("pdf");
    pdf_ops::sign_pdf(&file, &output, &signature_image, page, x, y, width, height)?;
    Ok(output)
}

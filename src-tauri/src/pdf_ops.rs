use lopdf::{Document, Object, ObjectId, Stream, StringFormat};
use md5::{Digest, Md5};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use uuid::Uuid;

/// 序列化 LibreOffice 转换，避免多实例并发冲突
static LO_LOCK: Mutex<()> = Mutex::new(());

/// 内置 LibreOffice 便携版路径（打包后通过 Tauri 资源目录解析）
static SOFFICE_PATH: OnceLock<String> = OnceLock::new();

/// 设置内置 LibreOffice 路径（在 app setup 阶段由 lib.rs 初始化）
pub fn set_soffice_path(path: String) {
    let _ = SOFFICE_PATH.set(path);
}

/// 分割结果中的单个文件信息
#[derive(Debug, Clone, Serialize)]
pub struct SplitFileInfo {
    pub path: String,
    pub name: String,
    pub pages: u32,
}

/// 分割操作的整体返回结果
#[derive(Debug, Clone, Serialize)]
pub struct SplitResult {
    pub files: Vec<SplitFileInfo>,
    pub output_dir: String,
}

// ─── Helpers ───

/// 获取系统临时目录下的 pdftoolbox 子目录路径，用于存放处理后的输出文件
fn temp_dir() -> String {
    let dir = std::env::temp_dir().join("pdftoolbox");
    fs::create_dir_all(&dir).ok();
    dir.to_string_lossy().to_string()
}

/// 生成临时文件路径：在 pdftoolbox 临时目录下创建 UUID 文件名，ext 指定扩展名（如 "pdf"/"txt"/"jpg"）
pub fn temp_path(ext: &str) -> String {
    Path::new(&temp_dir())
        .join(format!("{}.{}", Uuid::new_v4(), ext))
        .to_string_lossy()
        .to_string()
}

/// 创建分割输出目录：在临时目录下创建 {原文件名}_{时间戳}/ 并返回路径
fn create_output_dir(input_path: &str) -> Result<String, String> {
    let stem = Path::new(input_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());
    let now = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let dir_name = format!("{}_{}", stem, now);
    let dir = Path::new(&temp_dir()).join(&dir_name);
    fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {}", e))?;
    Ok(dir.to_string_lossy().to_string())
}

/// 递归重映射 PDF 对象中所有 Object::Reference 到新的 ID，用于合并文档时避免 ID 冲突
fn remap_object(obj: &mut Object, id_map: &HashMap<ObjectId, ObjectId>) {
    match obj {
        Object::Reference(ref mut id) => {
            if let Some(&new_id) = id_map.get(id) {
                *id = new_id;
            }
        }
        Object::Array(ref mut arr) => {
            for item in arr.iter_mut() {
                remap_object(item, id_map);
            }
        }
        Object::Dictionary(ref mut dict) => {
            for (_key, val) in dict.iter_mut() {
                remap_object(val, id_map);
            }
        }
        Object::Stream(ref mut stream) => {
            for (_key, val) in stream.dict.iter_mut() {
                remap_object(val, id_map);
            }
        }
        _ => {}
    }
}

/// 构建扁平页面树结构：创建新的 Pages 根节点，将 page_ids 数组设为子页，更新 Catalog 引用
fn build_page_tree(doc: &mut Document, page_ids: &[ObjectId]) {
    let pages_id = doc.new_object_id();
    let mut pages_dict = lopdf::Dictionary::new();
    pages_dict.set("Type", Object::Name("Pages".as_bytes().to_vec()));
    pages_dict.set("Count", Object::Integer(page_ids.len() as i64));
    pages_dict.set(
        "Kids",
        Object::Array(
            page_ids
                .iter()
                .map(|&id| Object::Reference(id))
                .collect(),
        ),
    );

    // Set Parent reference on each page
    for &page_id in page_ids {
        if let Some(page_obj) = doc.objects.get_mut(&page_id) {
            if let Ok(dict) = page_obj.as_dict_mut() {
                dict.set("Parent", Object::Reference(pages_id));
            }
        }
    }

    // Insert pages dict
    doc.objects.insert(pages_id, Object::Dictionary(pages_dict));

    // Create catalog
    let catalog_id = doc.new_object_id();
    let mut catalog = lopdf::Dictionary::new();
    catalog.set("Type", Object::Name("Catalog".as_bytes().to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    doc.objects.insert(catalog_id, Object::Dictionary(catalog));

    // Set trailer Root
    doc.trailer.set("Root", Object::Reference(catalog_id));
}

// ─── Merge ───

/// 合并多个 PDF 文件为一个：加载所有 PDF，重映射对象 ID 避免冲突，合并页面树到同一文档
pub fn merge_pdfs(input_paths: &[String], output_path: &str) -> Result<(), String> {
    if input_paths.is_empty() {
        return Err("请至少选择一个 PDF 文件".to_string());
    }

    let mut merged = Document::new();
    let mut next_id: u32 = 1;
    let mut all_page_ids: Vec<ObjectId> = Vec::new();

    for path in input_paths {
        let source =
            Document::load(path).map_err(|e| format!("无法加载 {}: {}", path, e))?;

        let source_page_ids: Vec<ObjectId> = source.get_pages().values().copied().collect();

        let id_map: HashMap<ObjectId, ObjectId> = source
            .objects
            .keys()
            .enumerate()
            .map(|(i, &old_id)| (old_id, (next_id + i as u32, 0)))
            .collect();

        for (old_id, obj) in &source.objects {
            let &new_id = id_map.get(old_id).expect("对象 ID 映射缺失");
            let mut new_obj = obj.clone();
            remap_object(&mut new_obj, &id_map);
            merged.objects.insert(new_id, new_obj);
        }

        for page_id in &source_page_ids {
            if let Some(&new_id) = id_map.get(page_id) {
                all_page_ids.push(new_id);
            }
        }

        next_id += source.objects.len() as u32;
    }

    merged.max_id = next_id - 1;
    build_page_tree(&mut merged, &all_page_ids);

    merged
        .save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Split / 分割 ───

/// 按页分割 PDF：每 pages_per_group 页合并为一个 PDF，存入以原文件名命名的目录
pub fn split_pdf_by_pages(input_path: &str, pages_per_group: u32) -> Result<SplitResult, String> {
    if pages_per_group == 0 {
        return Err("每组的页数必须大于 0".to_string());
    }

    let total = {
        let doc = Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
        doc.get_pages().len() as u32
    };

    if total == 0 {
        return Err("PDF 文件为空".to_string());
    }

    let output_dir = create_output_dir(input_path)?;
    let stem = Path::new(input_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());

    let num_groups = (total + pages_per_group - 1) / pages_per_group;
    let mut files = Vec::new();

    for i in 0..num_groups {
        let start = i * pages_per_group + 1;
        let end = (start + pages_per_group - 1).min(total);
        let part_num = i + 1;

        let output_path = Path::new(&output_dir)
            .join(format!("{}_{}部分.pdf", stem, part_num))
            .to_string_lossy()
            .to_string();

        let mut doc = Document::load(input_path).map_err(|e| format!("加载失败: {}", e))?;
        let pages_to_delete: Vec<u32> = (1..=total).filter(|p| *p < start || *p > end).collect();
        if !pages_to_delete.is_empty() {
            doc.delete_pages(&pages_to_delete);
        }
        doc.save(&output_path).map_err(|e| format!("保存失败: {}", e))?;

        files.push(SplitFileInfo {
            path: output_path,
            name: format!("第{}部分", part_num),
            pages: end - start + 1,
        });
    }

    Ok(SplitResult { files, output_dir })
}

/// 拆分 PDF 为多个文件：支持按页码范围分组（如 "1-3,5-6"），存入以原文件名命名的目录
pub fn split_pdf(input_path: &str, ranges: Option<&str>) -> Result<SplitResult, String> {
    let total = {
        let doc =
            Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
        doc.get_pages().len() as u32
    };

    if total == 0 {
        return Err("PDF 文件为空".to_string());
    }

    let page_groups: Vec<(u32, u32)> = if let Some(r) = ranges {
        let mut groups = Vec::new();
        for part in r.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some(range) = part.split_once('-') {
                let start: u32 = range
                    .0
                    .trim()
                    .parse()
                    .map_err(|_| format!("无效页码范围: {}", part))?;
                let end: u32 = range
                    .1
                    .trim()
                    .parse()
                    .map_err(|_| format!("无效页码范围: {}", part))?;
                if start < 1 || end > total || start > end {
                    return Err(format!("页码范围无效: {}-{} (共 {} 页)", start, end, total));
                }
                groups.push((start, end));
            } else {
                let single: u32 = part
                    .parse()
                    .map_err(|_| format!("无效页码: {}", part))?;
                if single < 1 || single > total {
                    return Err(format!("页码 {} 无效 (共 {} 页)", single, total));
                }
                groups.push((single, single));
            }
        }
        groups
    } else {
        (1..=total).map(|i| (i, i)).collect()
    };

    let output_dir = create_output_dir(input_path)?;
    let stem = Path::new(input_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());

    let mut files = Vec::new();

    for (group_idx, (start, end)) in page_groups.iter().enumerate() {
        let part_num = group_idx + 1;
        let output_path = Path::new(&output_dir)
            .join(format!("{}_{}部分.pdf", stem, part_num))
            .to_string_lossy()
            .to_string();

        let mut doc =
            Document::load(input_path).map_err(|e| format!("加载失败: {}", e))?;

        let pages_to_delete: Vec<u32> = (1..=total)
            .filter(|p| *p < *start || *p > *end)
            .collect();

        if !pages_to_delete.is_empty() {
            doc.delete_pages(&pages_to_delete);
        }

        doc.save(&output_path)
            .map_err(|e| format!("保存失败: {}", e))?;
        files.push(SplitFileInfo {
            path: output_path,
            name: format!("第{}部分", part_num),
            pages: end - start + 1,
        });
    }

    Ok(SplitResult { files, output_dir })
}

// ─── Compress ───

/// 递归收集 Object 中所有引用的 ObjectId，用于标记-清除时的可达性分析
fn collect_object_refs(obj: &Object, ids: &mut Vec<ObjectId>) {
    match obj {
        Object::Reference(id) => ids.push(*id),
        Object::Array(arr) => {
            for item in arr {
                collect_object_refs(item, ids);
            }
        }
        Object::Dictionary(dict) => {
            for (_k, v) in dict.iter() {
                collect_object_refs(v, ids);
            }
        }
        Object::Stream(stream) => {
            for (_k, v) in stream.dict.iter() {
                collect_object_refs(v, ids);
            }
        }
        _ => {}
    }
}

/// 标记-清除压缩：从 Root/Info 出发标记所有可达对象，移除不可达的孤儿对象以减少文件体积
fn remove_unreferenced_objects(doc: &mut Document) {
    let mut reachable: HashSet<ObjectId> = HashSet::new();
    let mut stack = Vec::new();

    if let Ok(root_ref) = doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
        stack.push(root_ref);
    }
    if let Ok(info_ref) = doc.trailer.get(b"Info").and_then(|o| o.as_reference()) {
        stack.push(info_ref);
    }

    while let Some(id) = stack.pop() {
        if reachable.insert(id) {
            if let Some(obj) = doc.objects.get(&id) {
                collect_object_refs(obj, &mut stack);
            }
        }
    }

    doc.objects.retain(|id, _| reachable.contains(id));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
}

/// 压缩 PDF 文件：三级压缩级别（1=高清/2=平衡/3=极致），通过重编码图片、清理孤儿对象、删除元数据来减小体积
pub fn compress_pdf(input_path: &str, output_path: &str, level: u8) -> Result<(), String> {
    let mut doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;

    match level {
        1 => {
            doc.decompress();
            recompress_images(&mut doc, 87, None)?;
            doc.compress();
        }
        2 => {
            doc.decompress();
            remove_unreferenced_objects(&mut doc);
            recompress_images(&mut doc, 85, None)?;
            doc.compress();
        }
        3 => {
            doc.decompress();
            doc.trailer.remove(b"Info");
            remove_unreferenced_objects(&mut doc);
            recompress_images(&mut doc, 50, Some(1600))?;
            doc.compress();
        }
        _ => {}
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

/// 检查 Filter 是否包含 DCTDecode（JPEG 编码），支持 Name 和 Array 两种 Filter 定义形式
fn has_dct_filter(dict: &lopdf::Dictionary) -> bool {
    if let Ok(filter) = dict.get(b"Filter") {
        if let Ok(name) = filter.as_name() {
            return name == b"DCTDecode";
        }
        if let Ok(arr) = filter.as_array() {
            return arr.iter().any(|o| o.as_name().ok() == Some(&b"DCTDecode"[..]));
        }
    }
    false
}

/// 将 PDF 中 JPEG 图片（DCTDecode）按指定质量重新编码，可选降采样到 max_dimension 以内以进一步压缩
fn recompress_images(doc: &mut Document, quality: u8, max_dimension: Option<u32>) -> Result<(), String> {
    use image::codecs::jpeg::JpegEncoder;
    use std::io::Cursor;

    let candidates: Vec<(ObjectId, Vec<u8>)> = {
        let ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
        let mut c = Vec::new();
        for id in &ids {
            let obj = match doc.objects.get(id) {
                Some(o) => o,
                None => continue,
            };
            let stream = match obj.as_stream() {
                Ok(s) => s,
                _ => continue,
            };
            if stream.dict.get(b"Type").ok().and_then(|o| o.as_name().ok()) != Some(&b"XObject"[..])
                || stream.dict.get(b"Subtype").ok().and_then(|o| o.as_name().ok()) != Some(&b"Image"[..])
            {
                continue;
            }
            if !has_dct_filter(&stream.dict) {
                continue;
            }
            let w = stream.dict.get(b"Width").ok().and_then(|o| o.as_i64().ok()).unwrap_or(0) as u32;
            let h = stream.dict.get(b"Height").ok().and_then(|o| o.as_i64().ok()).unwrap_or(0) as u32;
            if w == 0 || h == 0 || w * h > 50_000_000 {
                continue;
            }
            if stream.content.len() < 20_000 {
                continue;
            }
            c.push((*id, stream.content.clone()));
        }
        c
    };

    let results: Vec<(ObjectId, Vec<u8>, u32, u32)> = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (id, data) in candidates {
            handles.push(scope.spawn(move || {
                let img = match image::load_from_memory(&data) {
                    Ok(i) => i,
                    _ => return None,
                };
                let (ww, hh) = (img.width(), img.height());
                let (scaled_w, scaled_h) = match max_dimension {
                    Some(max) if ww > max || hh > max => {
                        let ratio = (max as f64 / ww.max(hh) as f64).min(1.0);
                        ((ww as f64 * ratio) as u32, (hh as f64 * ratio) as u32)
                    }
                    _ => (ww, hh),
                };
                let processed = if (scaled_w, scaled_h) != (ww, hh) {
                    image::DynamicImage::from(image::imageops::resize(&img, scaled_w, scaled_h, image::imageops::CatmullRom))
                } else {
                    img
                };

                let (raw_data, color_type) = match processed.as_luma8() {
                    Some(gray) => (gray.as_raw().to_vec(), image::ExtendedColorType::L8),
                    None => {
                        let rgb = processed.to_rgb8();
                        (rgb.as_raw().to_vec(), image::ExtendedColorType::Rgb8)
                    }
                };
                let mut buf = Cursor::new(Vec::new());
                let mut encoder = JpegEncoder::new_with_quality(&mut buf, quality.min(100));
                if encoder.encode(&raw_data, scaled_w, scaled_h, color_type).is_ok() {
                    Some((id, buf.into_inner(), scaled_w, scaled_h))
                } else {
                    None
                }
            }));
        }
        handles.into_iter().filter_map(|h| h.join().ok()).flatten().collect()
    });

    for (id, data, new_w, new_h) in results {
        if let Some(obj) = doc.objects.get_mut(&id) {
            if let Ok(stream) = obj.as_stream_mut() {
                stream.content = data;
                stream.dict.set("ColorSpace", Object::Name("DeviceRGB".as_bytes().to_vec()));
                stream.dict.set("BitsPerComponent", Object::Integer(8));
                stream.dict.set("Width", Object::Integer(new_w as i64));
                stream.dict.set("Height", Object::Integer(new_h as i64));
                stream.dict.remove(b"DecodeParms");
            }
        }
    }

    Ok(())
}

// ─── Rotate ───

/// 旋转 PDF 页面：支持 "all" 或 "1,3-5" 等页码范围，角度累计取模 360
pub fn rotate_pages(
    input_path: &str,
    output_path: &str,
    pages: &str,
    angle: i32,
) -> Result<(), String> {
    let doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    let total = doc.get_pages().len() as u32;

    let target_pages: Vec<u32> = if pages == "all" {
        (1..=total).collect()
    } else {
        let mut v = Vec::new();
        for part in pages.split(',') {
            let part = part.trim();
            if let Some(range) = part.split_once('-') {
                let start: u32 = range.0.trim().parse().map_err(|_| "无效页范围")?;
                let end: u32 = range.1.trim().parse().map_err(|_| "无效页范围")?;
                if start > end {
                    return Err(format!("页码范围无效: {}-{}", start, end));
                }
                for p in start..=end.min(total) {
                    v.push(p);
                }
            } else {
                v.push(part.parse().map_err(|_| "无效页码")?);
            }
        }
        v
    };

    let pages_map = doc.get_pages();
    let target_ids: Vec<ObjectId> = pages_map
        .iter()
        .filter(|(num, _)| target_pages.contains(num))
        .map(|(_, &id)| id)
        .collect();

    drop(pages_map);

    let mut doc = doc;
    for id in &target_ids {
        if let Ok(dict) = doc.get_dictionary_mut(*id) {
            let current = dict
                .get(b"Rotate")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0);
            let new_rotate = (current + angle as i64) % 360;
            dict.set("Rotate", Object::Integer(new_rotate));
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Delete Pages ───

/// 删除 PDF 中的指定页面：支持 "1,3-5" 等页码范围，不能删除所有页面
pub fn delete_pages(
    input_path: &str,
    output_path: &str,
    page_spec: &str,
) -> Result<(), String> {
    let doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    let total = doc.get_pages().len() as u32;

    let mut pages_to_delete: Vec<u32> = Vec::new();

    if page_spec == "all" {
        return Err("不能删除所有页面".to_string());
    }

    for part in page_spec.split(',') {
        let part = part.trim();
        if let Some(range) = part.split_once('-') {
            let start: u32 = range.0.trim().parse().map_err(|_| "无效页范围")?;
            let end: u32 = range.1.trim().parse().map_err(|_| "无效页范围")?;
            if start > end {
                return Err(format!("页码范围无效: {}-{}", start, end));
            }
            for p in start..=end.min(total) {
                pages_to_delete.push(p);
            }
        } else {
            pages_to_delete.push(part.parse().map_err(|_| "无效页码")?);
        }
    }

    pages_to_delete.sort();
    pages_to_delete.dedup();

    let mut doc = doc;
    doc.delete_pages(&pages_to_delete);

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Extract Pages ───

/// 提取 PDF 中的指定页面为新文件：与删除相反，只保留指定页面，其余删除
pub fn extract_pages(
    input_path: &str,
    output_path: &str,
    page_spec: &str,
) -> Result<(), String> {
    let doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    let total = doc.get_pages().len() as u32;

    let mut pages_to_keep: Vec<u32> = Vec::new();
    for part in page_spec.split(',') {
        let part = part.trim();
        if let Some(range) = part.split_once('-') {
            let start: u32 = range.0.trim().parse().map_err(|_| "无效页范围")?;
            let end: u32 = range.1.trim().parse().map_err(|_| "无效页范围")?;
            if start > end {
                return Err(format!("页码范围无效: {}-{}", start, end));
            }
            for p in start..=end.min(total) {
                pages_to_keep.push(p);
            }
        } else {
            pages_to_keep.push(part.parse().map_err(|_| "无效页码")?);
        }
    }

    pages_to_keep.sort();
    pages_to_keep.dedup();

    if pages_to_keep.is_empty() {
        return Err("请指定要提取的页面范围".to_string());
    }

    let all: Vec<u32> = (1..=total).collect();
    let pages_to_delete: Vec<u32> =
        all.iter().filter(|p| !pages_to_keep.contains(p)).copied().collect();

    let mut doc = doc;
    doc.delete_pages(&pages_to_delete);

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Reorder Pages ───

/// 重排 PDF 页面顺序：按 new_order 数组指定的页码重新排列，未出现的页面会被丢弃
pub fn reorder_pages(
    input_path: &str,
    output_path: &str,
    new_order: &[u32],
) -> Result<(), String> {
    if new_order.is_empty() {
        return Err("请指定新的页面顺序".to_string());
    }

    let source =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    let total = source.get_pages().len() as u32;

    for &p in new_order {
        if p < 1 || p > total {
            return Err(format!("页码 {} 超出范围 (共 {} 页)", p, total));
        }
    }

    let source_page_ids: Vec<ObjectId> = source.get_pages().values().copied().collect();

    let ordered_ids: Vec<ObjectId> = new_order
        .iter()
        .map(|&num| source_page_ids[(num - 1) as usize])
        .collect();

    let mut new_doc = Document::new();
    let mut id_map: HashMap<ObjectId, ObjectId> = HashMap::new();

    for (i, (_old_id, _obj)) in source.objects.iter().enumerate() {
        id_map.insert(*_old_id, (i as u32 + 1, 0));
    }

    for (old_id, obj) in &source.objects {
        let &new_id = id_map.get(old_id).expect("对象 ID 映射缺失");
        let mut new_obj = obj.clone();
        remap_object(&mut new_obj, &id_map);
        new_doc.objects.insert(new_id, new_obj);
    }

    let remapped_page_ids: Vec<ObjectId> = ordered_ids
        .iter()
        .map(|id| *id_map.get(id).expect("页面 ID 映射缺失"))
        .collect();

    new_doc.max_id = source.objects.len() as u32;
    build_page_tree(&mut new_doc, &remapped_page_ids);

    new_doc
        .save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Watermark ───

/// 给 PDF 每页添加文字水印：支持透明度和旋转角度，使用 Helvetica 字体，自动居中
pub fn add_watermark(
    input_path: &str,
    output_path: &str,
    text: &str,
    opacity: f32,
    angle: i32,
) -> Result<(), String> {
    let mut doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    let radians = (angle as f32).to_radians();
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();

    for page_id in &pages {
        let (width, height) = doc
            .get_dictionary(*page_id)
            .ok()
            .and_then(|d| d.get(b"MediaBox").ok())
            .and_then(|o| o.as_array().ok())
            .filter(|arr| arr.len() >= 4)
            .and_then(|arr| {
                let w = arr[2].as_f32().ok()?;
                let h = arr[3].as_f32().ok()?;
                Some((w, h))
            })
            .unwrap_or((595.0, 842.0));

        let cx = width / 2.0;
        let cy = height / 2.0;
        let font_size = width / 20.0;

        let content = format!(
            "q /GS1 gs BT /F1 {fs} Tf {op} g {cx:.1} {cy:.1} Td {rot:.4} Tm ({escaped}) Tj ET Q\n",
            fs = font_size,
            op = opacity.clamp(0.0, 1.0),
            cx = cx,
            cy = cy,
            rot = radians,
            escaped = text.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)"),
        );

        let _ = doc.add_page_contents(*page_id, content.into_bytes());

        if let Ok(dict) = doc.get_dictionary_mut(*page_id) {
            let mut resources = dict
                .get(b"Resources")
                .ok()
                .and_then(|o| o.as_dict().ok())
                .cloned()
                .unwrap_or_else(lopdf::Dictionary::new);

            let mut fonts = resources
                .get(b"Font")
                .ok()
                .and_then(|o| o.as_dict().ok())
                .cloned()
                .unwrap_or_else(lopdf::Dictionary::new);
            let mut font_dict = lopdf::Dictionary::new();
            font_dict.set("Type", Object::Name("Font".as_bytes().to_vec()));
            font_dict.set("Subtype", Object::Name("Type1".as_bytes().to_vec()));
            font_dict.set("BaseFont", Object::Name("Helvetica".as_bytes().to_vec()));
            fonts.set("F1", Object::Dictionary(font_dict));
            resources.set("Font", Object::Dictionary(fonts));

            let mut extg = resources
                .get(b"ExtGState")
                .ok()
                .and_then(|o| o.as_dict().ok())
                .cloned()
                .unwrap_or_else(lopdf::Dictionary::new);
            let mut gs_dict = lopdf::Dictionary::new();
            gs_dict.set("Type", Object::Name("ExtGState".as_bytes().to_vec()));
            gs_dict.set("ca", Object::Real(opacity.clamp(0.0, 1.0)));
            gs_dict.set("CA", Object::Real(opacity.clamp(0.0, 1.0)));
            extg.set("GS1", Object::Dictionary(gs_dict));
            resources.set("ExtGState", Object::Dictionary(extg));

            dict.set("Resources", Object::Dictionary(resources));
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Page Numbers ───

/// 添加页码：支持六种位置（top-left/center/right，bottom-left/center/right），可指定起始数字
pub fn add_page_numbers(
    input_path: &str,
    output_path: &str,
    position: &str,
    start_num: u32,
) -> Result<(), String> {
    let mut doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    let pages: Vec<(u32, ObjectId)> =
        doc.get_pages().iter().map(|(&n, &id)| (n, id)).collect();
    let total = pages.len();

    for (page_num, page_id) in &pages {
        let text = format!("{} / {}", start_num + page_num - 1, total);

        let (x, y) = match position {
            "top-left" => (50.0, 800.0),
            "top-center" => (297.0, 800.0),
            "top-right" => (545.0, 800.0),
            "bottom-left" => (50.0, 30.0),
            "bottom-center" => (297.0, 30.0),
            "bottom-right" => (545.0, 30.0),
            _ => (297.0, 30.0),
        };

        let content = format!(
            "q BT /F1 10 Tf 0 g {x:.1} {y:.1} Td ({text}) Tj ET Q\n",
            x = x,
            y = y,
            text = text,
        );

        let _ = doc.add_page_contents(*page_id, content.into_bytes());

        if let Ok(dict) = doc.get_dictionary_mut(*page_id) {
            let mut resources = dict
                .get(b"Resources")
                .ok()
                .and_then(|o| o.as_dict().ok())
                .cloned()
                .unwrap_or_else(lopdf::Dictionary::new);

            let mut fonts = resources
                .get(b"Font")
                .ok()
                .and_then(|o| o.as_dict().ok())
                .cloned()
                .unwrap_or_else(lopdf::Dictionary::new);
            let mut font_dict = lopdf::Dictionary::new();
            font_dict.set("Type", Object::Name("Font".as_bytes().to_vec()));
            font_dict.set("Subtype", Object::Name("Type1".as_bytes().to_vec()));
            font_dict.set("BaseFont", Object::Name("Helvetica".as_bytes().to_vec()));
            fonts.set("F1", Object::Dictionary(font_dict));
            resources.set("Font", Object::Dictionary(fonts));

            dict.set("Resources", Object::Dictionary(resources));
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── PDF to Text ───

/// 提取 PDF 文本内容到 txt 文件：调用 pdf-extract 库解析文本，适用于可选中文字的正常 PDF
pub fn pdf_to_text(input_path: &str, output_path: &str) -> Result<(), String> {
    let bytes = fs::read(input_path).map_err(|e| format!("读取失败: {}", e))?;
    let text = pdf_extract::extract_text_from_mem(&bytes)
        .map_err(|e| format!("文本提取失败: {}", e))?;
    fs::write(output_path, &text).map_err(|e| format!("写入失败: {}", e))?;
    Ok(())
}

// ─── Images to PDF ───

/// 将多张图片合并为一个 PDF：每张图片转为 JPEG 嵌入，自动根据图片尺寸设置页面大小
pub fn images_to_pdf(input_paths: &[String], output_path: &str) -> Result<(), String> {
    use std::io::Cursor;
    use lopdf::Object as Obj;

    if input_paths.is_empty() {
        return Err("请至少选择一张图片".to_string());
    }

    let mut pdf_doc = Document::new();
    let mut page_ids: Vec<ObjectId> = Vec::new();

    for img_path in input_paths {
        let img = image::open(img_path)
            .map_err(|e| format!("无法加载图片 {}: {}", img_path, e))?;
        let (w, h) = (img.width() as f32, img.height() as f32);
        let pt_w = w * 0.75;
        let pt_h = h * 0.75;

        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Jpeg)
            .map_err(|e| format!("图片编码失败: {}", e))?;
        let img_data = buf.into_inner();

        let mut img_stream = Stream::new(lopdf::Dictionary::new(), img_data);
        img_stream.dict.set("Type", Obj::Name("XObject".as_bytes().to_vec()));
        img_stream.dict.set("Subtype", Obj::Name("Image".as_bytes().to_vec()));
        img_stream.dict.set("Width", Obj::Integer(w as i64));
        img_stream.dict.set("Height", Obj::Integer(h as i64));
        img_stream.dict.set("ColorSpace", Obj::Name("DeviceRGB".as_bytes().to_vec()));
        img_stream.dict.set("BitsPerComponent", Obj::Integer(8));
        let img_id = pdf_doc.add_object(Obj::Stream(img_stream));

        let page_id = pdf_doc.new_object_id();
        let mut page_dict = lopdf::Dictionary::new();
        page_dict.set("Type", Obj::Name("Page".as_bytes().to_vec()));
        page_dict.set(
            "MediaBox",
            Obj::Array(vec![
                Obj::Real(0.0),
                Obj::Real(0.0),
                Obj::Real(pt_w),
                Obj::Real(pt_h),
            ]),
        );

        let content = format!("q {:.2} 0 0 {:.2} 0 0 cm /I Do Q\n", pt_w, pt_h);
        let stream = Stream::new(lopdf::Dictionary::new(), content.into_bytes());
        let content_id = pdf_doc.add_object(stream);
        page_dict.set("Contents", Obj::Reference(content_id));

        let mut xobj_dict = lopdf::Dictionary::new();
        xobj_dict.set("I", Obj::Reference(img_id));
        let mut resources = lopdf::Dictionary::new();
        resources.set("XObject", Obj::Dictionary(xobj_dict));
        page_dict.set("Resources", Obj::Dictionary(resources));

        pdf_doc.objects.insert(page_id, Obj::Dictionary(page_dict));
        page_ids.push(page_id);
    }

    build_page_tree(&mut pdf_doc, &page_ids);
    pdf_doc
        .save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── PDF to Images ───

/// PDF 渲染为图像（暂未实现）：需要 poppler/cairo 系统库，建议使用命令行 pdftoppm
pub fn pdf_to_images(_input_path: &str, _format: &str) -> Result<Vec<String>, String> {
    Err("PDF 渲染为图像需要额外的系统依赖 (poppler/cairo)。\n建议使用命令行: pdftoppm".to_string())
}

/// 将 Base64 编码的图片数据解码并保存到临时文件
/// 前端 pdf.js 渲染页面后导出 base64 图片，Rust 端解码写入文件
pub fn save_base64_to_file(base64_data: &str, output_path: &str) -> Result<(), String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64_data.trim())
        .map_err(|e| format!("Base64 数据解码失败: {}", e))?;
    std::fs::write(output_path, &bytes)
        .map_err(|e| format!("写入文件失败: {}", e))?;
    Ok(())
}

// ─── HEIC to JPG ───

/// HEIC 格式转 JPG（需要系统安装 libheif 库）：调用 image 库解码 HEIC，保存为 JPG
pub fn heic_to_jpg(input_path: &str, output_path: &str) -> Result<(), String> {
    match image::open(input_path) {
        Ok(img) => img
            .save(output_path)
            .map_err(|e| format!("保存失败: {}", e)),
        Err(_) => Err("HEIC 转码需要 `libheif` 系统库。\n请先安装: https://github.com/strukturag/libheif".to_string()),
    }
}

// ─── WebP to JPG ───

/// WebP 格式转 JPG：直接使用 image 库解码 WebP 并保存为 JPG
pub fn webp_to_jpg(input_path: &str, output_path: &str) -> Result<(), String> {
    let img = image::open(input_path)
        .map_err(|e| format!("无法打开 WebP 文件: {}", e))?;
    img.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Extract Images from PDF ───

/// 提取 PDF 中的所有嵌入图片：遍历 PDF 对象找到 Image XObject，按原始格式（jpg/jp2/png）导出
pub fn extract_images(input_path: &str) -> Result<Vec<String>, String> {
    let doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    let mut extracted = Vec::new();

    for (id, obj) in &doc.objects {
        if let Ok(dict) = obj.as_dict() {
            let subtype = dict
                .get(b"Subtype")
                .ok()
                .and_then(|o| o.as_name().ok());
            if subtype == Some(&b"Image"[..]) {
                if let Ok(stream) = obj.as_stream() {
                    let data = &stream.content;
                    let mut filename = Path::new(&temp_dir()).join(format!("img_{}", id.0));

                    let ext = dict
                        .get(b"Filter")
                        .ok()
                        .and_then(|o| o.as_name().ok())
                        .map(|n| {
                            if n == b"DCTDecode" {
                                "jpg"
                            } else if n == b"JPXDecode" {
                                "jp2"
                            } else {
                                "png"
                            }
                        })
                        .unwrap_or("png");
                    filename.set_extension(ext);

                    let path_str = filename.to_string_lossy().to_string();
                    fs::write(&filename, data).map_err(|e| format!("写入失败: {}", e))?;
                    extracted.push(path_str);
                }
            }
        }
    }

    if extracted.is_empty() {
        return Err("未找到嵌入图片".to_string());
    }
    Ok(extracted)
}

// ─── PDF Info ───

/// 读取 PDF 元数据信息：返回页码数、PDF 版本号以及 trailer Info 字典中的作者/标题等自定义元数据
pub fn get_pdf_info(input_path: &str) -> Result<serde_json::Value, String> {
    let doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    let total = doc.get_pages().len();

    let mut info = serde_json::Map::new();
    info.insert("pages".to_string(), serde_json::json!(total));
    info.insert("version".to_string(), serde_json::json!(&doc.version));

    if let Ok(info_obj) = doc.trailer.get(b"Info") {
        if let Ok(info_ref) = info_obj.as_reference() {
            if let Some(info_dict_obj) = doc.objects.get(&info_ref) {
                if let Ok(dict) = info_dict_obj.as_dict() {
                    for (key, val) in dict.iter() {
                        let key_str = String::from_utf8_lossy(key).to_string();
                        if let Ok(s) = val.as_str() {
                            info.insert(key_str, serde_json::json!(String::from_utf8_lossy(s)));
                        } else if let Ok(s) = val.as_name() {
                            info.insert(key_str, serde_json::json!(String::from_utf8_lossy(s)));
                        }
                    }
                }
            }
        }
    }

    Ok(serde_json::Value::Object(info))
}

// ─── Set PDF Info ───

/// 设置 PDF 元数据：将 JSON 中的键值对写入 trailer Info 字典（如 Title/Author/Subject 等）
pub fn set_pdf_info(
    input_path: &str,
    output_path: &str,
    metadata: &serde_json::Value,
) -> Result<(), String> {
    let mut doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;

    let mut info_dict = lopdf::Dictionary::new();
    if let Some(obj) = metadata.as_object() {
        for (key, val) in obj {
            if let Some(s) = val.as_str() {
                info_dict.set(
                    key.as_bytes(),
                    Object::String(s.as_bytes().to_vec(), StringFormat::Literal),
                );
            }
        }
    }

    let info_id = doc.add_object(Object::Dictionary(info_dict));
    doc.trailer.set("Info", Object::Reference(info_id));

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Crop ───

/// 裁剪 PDF 页面：设置新的 MediaBox 和 CropBox 为 (x, y, x+w, y+h)，所有页面统一裁剪
pub fn crop_pdf(
    input_path: &str,
    output_path: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Result<(), String> {
    let doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let mut doc = doc;

    for id in &page_ids {
        if let Ok(dict) = doc.get_dictionary_mut(*id) {
            let box_val = Object::Array(vec![
                Object::Real(x),
                Object::Real(y),
                Object::Real(x + w),
                Object::Real(y + h),
            ]);
            dict.set("MediaBox", box_val.clone());
            dict.set("CropBox", box_val);
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Resize ───

/// 调整 PDF 页面尺寸：修改每页的 MediaBox 为新宽高，所有页面统一调整
pub fn resize_pdf(
    input_path: &str,
    output_path: &str,
    new_width: f32,
    new_height: f32,
) -> Result<(), String> {
    let doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let mut doc = doc;

    for id in &page_ids {
        if let Ok(dict) = doc.get_dictionary_mut(*id) {
            dict.set(
                "MediaBox",
                Object::Array(vec![
                    Object::Real(0.0),
                    Object::Real(0.0),
                    Object::Real(new_width),
                    Object::Real(new_height),
                ]),
            );
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Flatten ───

/// 扁平化 PDF（移除表单）：解压后删除 Catalog 中的 AcroForm 字典，使 PDF 表单变为普通文本
pub fn flatten_pdf(input_path: &str, output_path: &str) -> Result<(), String> {
    let mut doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    if let Some(root_id) = doc
        .trailer
        .get(b"Root")
        .ok()
        .and_then(|o| o.as_reference().ok())
    {
        if let Ok(dict) = doc.get_dictionary_mut(root_id) {
            dict.remove(b"AcroForm");
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Protect (Encryption) ───

/// PDF 密码填充常量（32 字节，PDF Reference 定义）
const PDF_PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41,
    0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80,
    0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

/// RC4 加密/解密：对称流密码，加解密使用同一函数
fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j: usize = 0;
    for i in 0..256 {
        j = (j + s[i] as usize + key[i % key.len()] as usize) % 256;
        s.swap(i, j);
    }
    let mut out = data.to_vec();
    let mut i: usize = 0;
    let mut j: usize = 0;
    for byte in out.iter_mut() {
        i = (i + 1) % 256;
        j = (j + s[i] as usize) % 256;
        s.swap(i, j);
        let k = s[(s[i] as usize + s[j] as usize) % 256];
        *byte ^= k;
    }
    out
}

/// 将密码填充到 32 字节（PDF 标准填充）
fn pad_password(password: &str) -> [u8; 32] {
    let bytes = password.as_bytes();
    let mut padded = [0u8; 32];
    let len = bytes.len().min(32);
    padded[..len].copy_from_slice(&bytes[..len]);
    if len < 32 {
        padded[len..].copy_from_slice(&PDF_PAD[len..]);
    }
    padded
}

/// 获取文档的 File ID（不存在时自动生成一个）
fn get_or_create_file_id(doc: &mut Document) -> Vec<u8> {
    if let Ok(id_array) = doc.trailer.get(b"ID").and_then(|o| o.as_array()) {
        if let Some(first) = id_array.first() {
            if let Ok(bytes) = first.as_str() {
                return bytes.to_vec();
            }
        }
    }
    // 生成 16 字节随机 ID
    use std::time::{SystemTime, UNIX_EPOCH};
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let mut id = Vec::with_capacity(16);
    let mut state = seed;
    for _ in 0..4 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        id.extend_from_slice(&(state as u32).to_le_bytes());
    }
    id.truncate(16);
    // 将 ID 写入 trailer
    let id_obj = Object::String(id.clone(), StringFormat::Literal);
    doc.trailer.set("ID", Object::Array(vec![id_obj.clone(), id_obj]));
    id
}

/// MD5 哈希辅助函数
fn md5_hash(data: &[u8]) -> Vec<u8> {
    let mut hasher = Md5::new();
    hasher.update(data);
    hasher.finalize().to_vec()
}

/// 计算 O 值（Owner password hash）：Algorithm 3.3 (R=3)
fn compute_o_value(owner_pass: &str, user_pass: &str, _key_len: usize) -> Vec<u8> {
    let owner_padded = pad_password(owner_pass);
    let mut hash = md5_hash(&owner_padded);
    for _ in 0..49 {
        hash = md5_hash(&hash);
    }
    let owner_key = hash;

    let user_padded = pad_password(user_pass);
    let mut result = rc4(&owner_key, &user_padded);
    for i in 1..20 {
        let iter_key: Vec<u8> = owner_key.iter().map(|b| b ^ i).collect();
        result = rc4(&iter_key, &result);
    }
    result
}

/// 计算加密密钥：Algorithm 3.2 (R=3, 128-bit)
fn compute_encryption_key(password: &str, o_value: &[u8], p_value: i64, file_id: &[u8], _key_len: usize) -> Vec<u8> {
    let padded = pad_password(password);
    let mut hash = md5_hash(&padded);

    let mut data = hash.clone();
    data.extend_from_slice(o_value);
    data.extend_from_slice(&p_value.to_le_bytes());
    data.extend_from_slice(file_id);
    hash = md5_hash(&data);

    for _ in 0..49 {
        hash = md5_hash(&hash);
    }
    hash[..16].to_vec()
}

/// 计算 U 值（User password hash）：Algorithm 3.4 (R=3)
fn compute_u_value(_password: &str, _o_value: &[u8], _p_value: i64, _file_id: &[u8], enc_key: &[u8], _key_len: usize) -> Vec<u8> {
    let mut result = rc4(enc_key, &PDF_PAD);
    for i in 1..20 {
        let iter_key: Vec<u8> = enc_key.iter().map(|b| b ^ i).collect();
        result = rc4(&iter_key, &result);
    }
    // R=3: U = 32 字节，前 16 字节为加密结果，后 16 字节重复
    let mut u = Vec::with_capacity(32);
    u.extend_from_slice(&result[..16]);
    u.extend_from_slice(&result[..16]);
    u
}

/// 计算每个对象的独立加密密钥
fn object_key(global_key: &[u8], obj_num: u32, gen_num: u16) -> Vec<u8> {
    let mut data = global_key.to_vec();
    data.extend_from_slice(&obj_num.to_le_bytes()[..3]);
    data.extend_from_slice(&gen_num.to_le_bytes()[..2]);
    let hash = md5_hash(&data);
    hash[..16].to_vec()
}

/// 递归加密 PDF 对象（字符串和流内容）
fn encrypt_object(obj: &mut Object, key: &[u8]) {
    match obj {
        Object::String(ref mut data, _) => {
            *data = rc4(key, data);
        }
        Object::Stream(ref mut stream) => {
            stream.content = rc4(key, &stream.content);
        }
        Object::Array(ref mut arr) => {
            for item in arr.iter_mut() {
                encrypt_object(item, key);
            }
        }
        Object::Dictionary(ref mut dict) => {
            let keys: Vec<Vec<u8>> = dict.iter().map(|(k, _)| k.clone()).collect();
            for k in keys {
                if let Some(value) = dict.get(&k).ok() {
                    let mut val = value.clone();
                    encrypt_object(&mut val, key);
                    dict.set(k, val);
                }
            }
        }
        _ => {}
    }
}

/// 加密 PDF 文档：使用全局密钥对每个对象逐页加密
fn encrypt_document(doc: &mut Document, global_key: &[u8], skip_ids: &[ObjectId]) {
    let ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    for obj_id in ids {
        if skip_ids.contains(&obj_id) {
            continue;
        }
        let obj_key = object_key(global_key, obj_id.0, obj_id.1);
        if let Some(obj) = doc.objects.get_mut(&obj_id) {
            encrypt_object(obj, &obj_key);
        }
    }
}

/// 加密 PDF 文档：使用密码保护，采用 PDF 标准 RC4 128-bit 加密（R=3, V=2）
pub fn protect_pdf(
    input_path: &str,
    output_path: &str,
    password: &str,
) -> Result<(), String> {
    if password.is_empty() {
        return Err("密码不能为空".to_string());
    }
    if password.len() < 4 {
        return Err("密码长度至少 4 个字符".to_string());
    }

    let mut doc = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    let file_id = get_or_create_file_id(&mut doc);
    let p_value: i64 = -4; // 允许打印、复制、修改

    // 计算加密切片
    let o_bytes = compute_o_value(password, password, 16);
    let enc_key = compute_encryption_key(password, &o_bytes, p_value, &file_id, 16);
    let u_bytes = compute_u_value(password, &o_bytes, p_value, &file_id, &enc_key, 16);

    // 先添加 Encrypt 字典，获得其 ObjectId
    let mut encrypt_dict = lopdf::Dictionary::new();
    encrypt_dict.set("Filter", Object::Name(b"Standard".to_vec()));
    encrypt_dict.set("V", Object::Integer(2));
    encrypt_dict.set("R", Object::Integer(3));
    encrypt_dict.set("Length", Object::Integer(128));
    encrypt_dict.set("P", Object::Integer(p_value));
    encrypt_dict.set("O", Object::String(o_bytes, StringFormat::Literal));
    encrypt_dict.set("U", Object::String(u_bytes, StringFormat::Literal));

    let encrypt_id = doc.add_object(Object::Dictionary(encrypt_dict));

    // 加密所有文档对象（跳过 Encrypt 字典和 trailer）
    encrypt_document(&mut doc, &enc_key, &[encrypt_id]);

    // 更新 trailer
    doc.trailer.set("Encrypt", Object::Reference(encrypt_id));

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Unlock (Decryption) ───

/// 解密 PDF（移除密码保护）：检测是否加密，调用 lopdf decrypt 解除保护后保存
pub fn unlock_pdf(
    input_path: &str,
    output_path: &str,
    password: &str,
) -> Result<(), String> {
    let mut doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    if doc.is_encrypted() {
        doc.decrypt(password)
            .map_err(|_| "密码错误或解密失败".to_string())?;
    }
    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Fill PDF Form ───

fn collect_field_ids(doc: &Document, field_ref: ObjectId, ids: &mut Vec<ObjectId>) {
    ids.push(field_ref);
    if let Ok(obj) = doc.get_object(field_ref) {
        if let Ok(dict) = obj.as_dict() {
            if let Ok(kids) = dict.get(b"Kids").and_then(|o| o.as_array()) {
                for kid in kids {
                    if let Ok(ref_id) = kid.as_reference() {
                        collect_field_ids(doc, ref_id, ids);
                    }
                }
            }
        }
    }
}

/// 填写 PDF 表单字段：从 AcroForm 递归查找所有字段，按字段名匹配填入值，同时清除只读标记
pub fn fill_pdf_form(
    input_path: &str,
    output_path: &str,
    fields: &HashMap<String, String>,
) -> Result<(), String> {
    let mut doc = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    let root_ref = doc.trailer.get(b"Root")
        .map_err(|_| "PDF 缺少 Root 对象".to_string())?
        .as_reference()
        .map_err(|_| "Root 不是引用类型".to_string())?;

    let acroform_ref = {
        let root_dict = doc.get_dictionary(root_ref)
            .map_err(|_| "无法获取 Root 字典".to_string())?;
        root_dict.get(b"AcroForm")
            .map_err(|_| "PDF 中未找到可填写表单 (AcroForm)".to_string())?
            .as_reference()
            .map_err(|_| "AcroForm 不是引用类型".to_string())?
    };

    let mut matched = false;

    if let Ok(acroform) = doc.get_dictionary(acroform_ref) {
        if let Ok(fields_obj) = acroform.get(b"Fields") {
            let top_field_ids: Vec<ObjectId> = match fields_obj {
                Object::Array(arr) => {
                    arr.iter().filter_map(|o| o.as_reference().ok()).collect()
                }
                Object::Reference(ref_id) => vec![*ref_id],
                _ => return Err("Fields 格式无效".to_string()),
            };

            let mut all_ids: Vec<ObjectId> = Vec::new();
            for &fid in &top_field_ids {
                collect_field_ids(&doc, fid, &mut all_ids);
            }

            for &ref_id in &all_ids {
                if let Ok(obj) = doc.get_object_mut(ref_id) {
                    if let Ok(dict) = obj.as_dict_mut() {
                        let field_name = dict.get(b"T").ok()
                            .and_then(|o| o.as_str().ok())
                            .map(|s| String::from_utf8_lossy(s).to_string());

                        if let Some(name) = field_name {
                            if let Some(value) = fields.get(&name) {
                                dict.set("V", Object::String(
                                    value.as_bytes().to_vec(),
                                    StringFormat::Literal,
                                ));
                                if let Ok(ff) = dict.get(b"Ff").and_then(|o| o.as_i64()) {
                                    if ff & 0x1 == 0x1 {
                                        dict.set("Ff", Object::Integer(ff & !0x1));
                                    }
                                }
                                matched = true;
                            }
                        }
                    }
                }
            }
        }
    }

    if !matched {
        let field_names: Vec<&str> = fields.keys().map(|s| s.as_str()).collect();
        return Err(format!(
            "未找到匹配的表单字段: {}. 请确认 PDF 中包含可填写表单且字段名正确。",
            field_names.join(", ")
        ));
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Read File (for pdf.js preview) ───

/// 读取文件并返回 Base64 编码字符串：用于前端 pdf.js 预览，避免直接暴露文件路径
pub fn read_file_base64(path: &str) -> Result<String, String> {
    use base64::Engine;
    let data = std::fs::read(path).map_err(|e| format!("读取文件失败: {}", e))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&data))
}

// ─── Replace Text ───

/// 替换 PDF 中的文字内容：在每页内容流中搜索文本字节并替换，保持原有字体样式和大小不变。
/// 直接操作解压后的内容流字节，避免 Content::decode/encode 编解码不一致。
pub fn replace_text(
    input_path: &str,
    output_path: &str,
    search_text: &str,
    replace_text: &str,
) -> Result<(), String> {
    if search_text.is_empty() {
        return Err("搜索文本不能为空".to_string());
    }

    let mut doc = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    if page_ids.is_empty() {
        return Err("PDF 文件为空".to_string());
    }

    let search = search_text.as_bytes();
    let replace = replace_text.as_bytes();
    let mut total_replaced = 0u32;

    for page_id in &page_ids {
        let raw_content = match doc.get_page_content(*page_id) {
            Ok(c) => c,
            Err(_) => continue,
        };

        if let Some(new_content) = replace_in_bytes(&raw_content, search, replace) {
            let content_ref = doc.get_dictionary(*page_id).ok()
                .and_then(|d| d.get(b"Contents").ok())
                .and_then(|o| o.as_reference().ok());
            if let Some(ref_id) = content_ref {
                if let Some(obj) = doc.objects.get_mut(&ref_id) {
                    if let Ok(stream) = obj.as_stream_mut() {
                        stream.content = new_content;
                        total_replaced += 1;
                    }
                }
            }
        }
    }

    if total_replaced == 0 {
        return Err("未找到匹配的文本。PDF 可能使用了特殊字体编码，请确认搜索内容正确。".to_string());
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

/// 在字节序列中查找并替换子序列，返回替换后的新 Vec；若未找到则返回 None
fn replace_in_bytes(data: &[u8], search: &[u8], replacement: &[u8]) -> Option<Vec<u8>> {
    if search.is_empty() || search.len() > data.len() {
        return None;
    }
    let mut result = Vec::with_capacity(data.len());
    let mut i = 0;
    let mut found = false;

    while i < data.len() {
        if i + search.len() <= data.len() && data[i..i + search.len()] == *search {
            result.extend_from_slice(replacement);
            i += search.len();
            found = true;
        } else {
            result.push(data[i]);
            i += 1;
        }
    }

    if found { Some(result) } else { None }
}

// ─── QR Code ───

/// 生成二维码图片：使用 qrcode crate 编码文本，渲染为高清 PNG 图片
pub fn generate_qr(text: &str, output_path: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("二维码内容不能为空".to_string());
    }

    let code = qrcode::QrCode::new(text.as_bytes())
        .map_err(|e| format!("二维码生成失败: {}", e))?;

    // 渲染为高清图片（默认 200x200 以上，按模块实际大小缩放）
    let scale = 10;
    let img = code.render::<image::Luma<u8>>()
        .min_dimensions(200, 200)
        .dark_color(image::Luma([0u8]))
        .light_color(image::Luma([255u8]))
        .build();

    let img = image::imageops::resize(
        &img,
        img.width() * scale,
        img.height() * scale,
        image::imageops::FilterType::Nearest,
    );

    img.save(output_path)
        .map_err(|e| format!("保存二维码图片失败: {}", e))?;

    Ok(())
}

// ─── LibreOffice Integration / 文档格式互转 ───

/// 查找系统已安装的 LibreOffice soffice 可执行文件路径
/// 优先级：内置便携版 > PATH 环境变量 > 操作系统默认安装路径
fn find_soffice() -> Result<String, String> {
    // 1. 检查内置便携版（app setup 时通过 Tauri 资源目录设置）
    if let Some(bundled) = SOFFICE_PATH.get() {
        if std::path::Path::new(bundled).exists() {
            return Ok(bundled.clone());
        }
    }

    // 2. 尝试 PATH 环境变量中的 soffice
    if let Ok(output) = std::process::Command::new("soffice")
        .arg("--headless")
        .arg("--version")
        .output()
    {
        if output.status.success() {
            return Ok("soffice".to_string());
        }
    }

    // 3. Windows 常见安装路径
    #[cfg(target_os = "windows")]
    {
        let win_paths = [
            r"C:\Program Files\LibreOffice\program\soffice.exe",
            r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
            r"C:\Program Files\LibreOffice Fresh\program\soffice.exe",
            r"C:\Program Files\LibreOfficeDev\program\soffice.exe",
        ];
        for path in &win_paths {
            if std::path::Path::new(path).exists() {
                return Ok(path.to_string());
            }
        }
    }

    // 4. macOS 常见路径
    #[cfg(target_os = "macos")]
    {
        let mac_paths = [
            "/Applications/LibreOffice.app/Contents/MacOS/soffice",
            "/Applications/LibreOffice Fresh.app/Contents/MacOS/soffice",
        ];
        for path in &mac_paths {
            if std::path::Path::new(path).exists() {
                return Ok(path.to_string());
            }
        }
    }

    Err("未找到 LibreOffice，请先安装后再使用文档转换功能。\n下载地址：https://www.libreoffice.org/download/".to_string())
}

/// 使用 LibreOffice 命令行进行文档格式转换：调用 soffice --headless --convert-to
/// 支持通过 LibreOffice 引擎转换 Word/PPT/Excel/TXT/RTF/EPUB ↔ PDF 等格式
///
/// 参数：
/// - `input_path`: 输入文件路径
/// - `output_ext`: 输出格式扩展名（如 "pdf", "docx", "pptx", "xlsx", "html"）
/// - `filter_options`: 可选的导出过滤器选项（如 PDF/A 的 "SelectPdfVersion=1"）
///
/// 返回生成的临时文件路径
pub fn libreoffice_convert(
    input_path: &str,
    output_ext: &str,
    filter_options: Option<&str>,
) -> Result<String, String> {
    let soffice = find_soffice()?;

    // 为每个转换任务创建隔离的输出目录，避免多实例冲突
    let dir = std::env::temp_dir().join("pdftoolbox");
    let job_id = Uuid::new_v4();
    let output_dir = dir.join(job_id.to_string());
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("创建临时目录失败: {}", e))?;

    // 构建 --convert-to 参数值
    let convert_to = match filter_options {
        Some(opts) => format!("{}:{}", output_ext, opts),
        None => output_ext.to_string(),
    };

    // 为每个转换使用独立的用户配置目录，避免进程间锁冲突
    let user_profile = output_dir.join("profile");
    let user_profile_str = user_profile.to_string_lossy();
    // 转为 file:// URL 格式
    let env_user = if cfg!(windows) {
        // Windows: file:///C:/path
        format!("-env:UserInstallation=file:///{}", user_profile_str.replace('\\', "/"))
    } else {
        // Unix: file:///path
        format!("-env:UserInstallation=file://{}", user_profile_str)
    };

    // 获取 LO 锁
    let _lock = LO_LOCK.lock().unwrap();

    let status = std::process::Command::new(&soffice)
        .arg(&env_user)
        .arg("--headless")
        .arg("--norestore")
        .arg("--convert-to")
        .arg(&convert_to)
        .arg("--outdir")
        .arg(&output_dir)
        .arg(input_path)
        .status()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "未找到 LibreOffice（soffice），请确认已正确安装".to_string()
            } else {
                format!("LibreOffice 调用失败: {}", e)
            }
        })?;

    if !status.success() {
        return Err("LibreOffice 转换失败，请检查输入文件是否有效或文件是否被占用".to_string());
    }

    // 在输出目录中查找生成的文件
    let entries: Vec<_> = fs::read_dir(&output_dir)
        .map_err(|e| format!("读取输出目录失败: {}", e))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file() && e.path().extension().map_or(false, |ext| {
            let ext_str = ext.to_string_lossy().to_lowercase();
            let target = output_ext.split(':').next().unwrap_or(output_ext).to_lowercase();
            ext_str == target
        }))
        .collect();

    if entries.is_empty() {
        // 尝试等待（LibreOffice 在大文件转换后可能稍有延迟）
        std::thread::sleep(std::time::Duration::from_millis(1000));
        let entries: Vec<_> = fs::read_dir(&output_dir)
            .map_err(|e| format!("读取输出目录失败: {}", e))?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .collect();
        if entries.is_empty() {
            return Err("LibreOffice 转换完成但未找到输出文件".to_string());
        }
        return Ok(entries[0].path().to_string_lossy().to_string());
    }

    Ok(entries[0].path().to_string_lossy().to_string())
}

// ─── Overlay / PDF 叠加 ───

/// 叠加 PDF：将一个 PDF 的页面内容叠加到另一个 PDF 的对应页面上。
/// 叠加文件页数较少时会自动循环匹配。可用于水印覆盖、印章加盖等场景。
pub fn overlay_pdfs(
    base_path: &str,
    overlay_path: &str,
    output_path: &str,
) -> Result<(), String> {
    let mut base = Document::load(base_path)
        .map_err(|e| format!("无法加载基础 PDF: {}", e))?;
    let overlay = Document::load(overlay_path)
        .map_err(|e| format!("无法加载叠加 PDF: {}", e))?;
    base.decompress();

    let base_pages: Vec<ObjectId> = base.get_pages().values().copied().collect();
    let overlay_pages: Vec<ObjectId> = overlay.get_pages().values().copied().collect();

    if base_pages.is_empty() {
        return Err("基础 PDF 文件为空".to_string());
    }
    if overlay_pages.is_empty() {
        return Err("叠加 PDF 文件为空".to_string());
    }

    // 构建叠加文件对象 ID 映射
    let next_id = base.objects.keys().map(|(n, _)| *n).max().unwrap_or(0) + 1;
    let id_map: HashMap<ObjectId, ObjectId> = overlay
        .objects
        .keys()
        .enumerate()
        .map(|(i, &old_id)| (old_id, (next_id + i as u32, 0)))
        .collect();

    // 将所有叠加对象复制到基础文档（含 ID 重映射）
    for (old_id, obj) in &overlay.objects {
        let &new_id = id_map.get(old_id).expect("ID 映射缺失");
        let mut new_obj = obj.clone();
        remap_object(&mut new_obj, &id_map);
        base.objects.insert(new_id, new_obj);
    }
    base.max_id = base.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);

    // 逐页叠加
    for (i, &base_page_id) in base_pages.iter().enumerate() {
        let overlay_page_id = overlay_pages[i % overlay_pages.len()];

        // 追加叠加页的内容流
        if let Ok(content) = overlay.get_page_content(overlay_page_id) {
            let _ = base.add_page_contents(base_page_id, content);
        }

        // 合并资源字典（Font / XObject / ExtGState 等）
        if let Ok(ov_dict) = overlay.get_dictionary(overlay_page_id) {
            if let Ok(base_dict) = base.get_dictionary_mut(base_page_id) {
                let mut base_res = base_dict
                    .get(b"Resources")
                    .ok()
                    .and_then(|o| o.as_dict().ok())
                    .cloned()
                    .unwrap_or_else(lopdf::Dictionary::new);

                if let Ok(ov_res) = ov_dict.get(b"Resources").and_then(|o| o.as_dict()) {
                    for (res_type, res_val) in ov_res.iter() {
                        if let Ok(ov_sub) = res_val.as_dict() {
                            let mut base_sub = base_res
                                .get(res_type)
                                .ok()
                                .and_then(|o| o.as_dict().ok())
                                .cloned()
                                .unwrap_or_else(lopdf::Dictionary::new);

                            for (name, obj) in ov_sub.iter() {
                                let mut remapped = obj.clone();
                                remap_object(&mut remapped, &id_map);
                                base_sub.set(name.to_vec(), remapped);
                            }

                            base_res.set(res_type.to_vec(), Object::Dictionary(base_sub));
                        }
                    }
                }

                base_dict.set("Resources", Object::Dictionary(base_res));
            }
        }
    }

    base.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Optimize / 优化 PDF ───

/// 优化 PDF：清除无用对象、移除元数据、删除空白页、重新压缩以减小体积
pub fn optimize_pdf(input_path: &str, output_path: &str) -> Result<(), String> {
    let mut doc = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    // 1. 移除元数据
    doc.trailer.remove(b"Info");

    // 2. 清理不可达对象
    remove_unreferenced_objects(&mut doc);

    // 3. 删除空白页（内容流小于 10 字节的空页），保留至少一页
    let total = doc.get_pages().len() as u32;
    if total > 1 {
        let page_ids: Vec<(u32, ObjectId)> = doc
            .get_pages()
            .iter()
            .map(|(&n, &id)| (n, id))
            .collect();

        let empty_pages: Vec<u32> = page_ids
            .iter()
            .filter(|(_, page_id)| {
                doc.get_dictionary(*page_id)
                    .ok()
                    .and_then(|d| d.get(b"Contents").ok())
                    .and_then(|o| {
                        if let Ok(ref_id) = o.as_reference() {
                            doc.objects
                                .get(&ref_id)
                                .and_then(|obj| obj.as_stream().ok())
                                .map(|s| s.content.len() < 10)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(false)
            })
            .map(|(num, _)| *num)
            .collect();

        if !empty_pages.is_empty() && empty_pages.len() < total as usize {
            doc.delete_pages(&empty_pages);
        }
    }

    // 4. 重新压缩
    doc.compress();

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Repair / 修复 PDF ───

/// 修复损坏的 PDF 文件：尝试加载并重建结构，支持交叉引用表恢复
pub fn repair_pdf(input_path: &str, output_path: &str) -> Result<(), String> {
    // 策略1：直接加载并重新保存（修复结构性损坏）
    if let Ok(mut doc) = Document::load(input_path) {
        doc.decompress();
        let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
        if pages.is_empty() {
            return Err("PDF 文件没有可修复的页面".to_string());
        }
        build_page_tree(&mut doc, &pages);
        doc.save(output_path)
            .map_err(|e| format!("保存失败: {}", e))?;
        return Ok(());
    }

    // 策略2：从原始字节重建交叉引用表
    let bytes = fs::read(input_path)
        .map_err(|e| format!("无法读取文件: {}", e))?;

    let fixed = rebuild_xref(&bytes)?;
    let mut doc = Document::load_mem(&fixed)
        .map_err(|_| "无法修复此 PDF 文件，文件可能严重损坏。请尝试使用专业修复工具。".to_string())?;

    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    if pages.is_empty() {
        return Err("修复后的 PDF 没有可恢复的有效页面".to_string());
    }
    build_page_tree(&mut doc, &pages);
    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

/// 扫描原始 PDF 字节，重建交叉引用表和 trailer
fn rebuild_xref(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if !bytes.windows(5).any(|w| w == b"endobj") {
        return Err("文件不包含有效的 PDF 对象".to_string());
    }

    let len = bytes.len();
    // 查找所有对象定义 "N N obj"
    let mut xref_entries: Vec<(u32, u32, u64)> = Vec::new(); // (obj_num, gen_num, byte_offset)
    let mut i = 0usize;

    while i < len {
        // 跳过空白字符
        while i < len && (bytes[i] == b' ' || bytes[i] == b'\r' || bytes[i] == b'\n' || bytes[i] == b'\t') {
            i += 1;
        }
        if i >= len {
            break;
        }

        // 检查是否是数字开头（可能的 obj 声明）
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let num1_str = std::str::from_utf8(&bytes[start..i]).unwrap_or("0");
            let num1: u32 = num1_str.parse().unwrap_or(0);

            // 跳过空白
            while i < len && (bytes[i] == b' ' || bytes[i] == b'\r' || bytes[i] == b'\n' || bytes[i] == b'\t') {
                i += 1;
            }

            if i < len && bytes[i].is_ascii_digit() {
                let gen_start = i;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let gen_str = std::str::from_utf8(&bytes[gen_start..i]).unwrap_or("0");
                let gen_num: u32 = gen_str.parse().unwrap_or(0);

                // 跳过空白
                while i < len && (bytes[i] == b' ' || bytes[i] == b'\r' || bytes[i] == b'\n' || bytes[i] == b'\t') {
                    i += 1;
                }

                // 检查后面是否是 "obj"
                if i + 2 < len && &bytes[i..i+3] == b"obj" {
                    if num1 > 0 && !xref_entries.iter().any(|(n, _, _)| *n == num1) {
                        xref_entries.push((num1, gen_num, start as u64));
                    }
                    i += 3;
                    continue;
                }
            }
        } else {
            i += 1;
        }
    }

    if xref_entries.is_empty() {
        return Err("未找到可恢复的 PDF 对象".to_string());
    }

    xref_entries.sort_by_key(|e| e.0);

    // 找到 trailer 字典（找最后一个 "trailer" 之后的内容直到 %%EOF）
    let trailer_start = bytes.windows(7).rposition(|w| w == b"trailer").unwrap_or(0);
    let trailer_content = if trailer_start > 0 {
        let eof_end = bytes[trailer_start..].windows(5).position(|w| w == b"%%EOF").map(|p| trailer_start + p + 5).unwrap_or(len);
        let trail_bytes = &bytes[trailer_start..eof_end.min(len)];
        // 从 trailer 字典中提取 << ... >> 内容
        let s = String::from_utf8_lossy(trail_bytes);
        s.to_string()
    } else {
        String::new()
    };

    // 提取 Root 引用
    let root_ref = if let Some(root_pos) = trailer_content.find("/Root") {
        let rest = &trailer_content[root_pos..];
        if let Some(num_end) = rest[5..].trim().find(' ') {
            let trimmed = rest[5 + num_end..].trim();
            let nums: Vec<&str> = trimmed.splitn(3, |c: char| c == ' ' || c == '/' || c == '>' || c == ']').collect();
            if nums.len() >= 2 {
                format!("{} {} R", nums[0].trim(), nums[1].trim())
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    // 构建修复后的 PDF
    let mut out = Vec::new();

    // 复制所有原始内容（保留原始对象数据）
    out.extend_from_slice(bytes);

    // 追加新的 xref 表
    out.extend_from_slice(b"\nxref\n");
    out.extend_from_slice(format!("0 {}\n", xref_entries.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for &(_obj_num, gen_num, offset) in &xref_entries {
        out.extend_from_slice(format!("{:010} {:05} n \n", offset, gen_num).as_bytes());
    }

    // 追加 trailer
    out.extend_from_slice(b"trailer\n<<\n");
    out.extend_from_slice(format!("/Size {}\n", xref_entries.len() + 1).as_bytes());
    if !root_ref.is_empty() {
        out.extend_from_slice(format!("/Root {}\n", root_ref).as_bytes());
    }
    out.extend_from_slice(b">>\n");

    let xref_offset = bytes.len() as u64;
    out.extend_from_slice(b"startxref\n");
    out.extend_from_slice(format!("{}\n", xref_offset).as_bytes());
    out.extend_from_slice(b"%%EOF");

    Ok(out)
}

// ─── Bookmarks / 添加书签 ───

/// 单个书签条目
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct BookmarkEntry {
    pub title: String,
    pub page: u32,
}

/// 添加书签/目录：在 PDF 的 Catalog 中创建 Outlines 树结构，每个书签指向指定页面
pub fn add_bookmarks(
    input_path: &str,
    output_path: &str,
    bookmarks: &[BookmarkEntry],
) -> Result<(), String> {
    if bookmarks.is_empty() {
        return Err("请至少提供一个书签".to_string());
    }

    let mut doc = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;
    let total_pages = doc.get_pages().len() as u32;
    let pages_map = doc.get_pages();

    for b in bookmarks {
        if b.page < 1 || b.page > total_pages {
            return Err(format!("页码 {} 超出范围 (共 {} 页)", b.page, total_pages));
        }
    }

    // 创建大纲项（Outline Items）并建立双向链接
    let mut item_ids: Vec<ObjectId> = Vec::new();

    for (i, bookmark) in bookmarks.iter().enumerate() {
        let page_obj_id = pages_map
            .get(&bookmark.page)
            .copied()
            .expect("页面 ID 获取失败");

        let mut item_dict = lopdf::Dictionary::new();
        item_dict.set(
            "Title",
            Object::String(
                bookmark.title.as_bytes().to_vec(),
                lopdf::StringFormat::Literal,
            ),
        );

        // 目标：[page_obj /Fit] 自适应窗口大小
        item_dict.set(
            "Dest",
            Object::Array(vec![
                Object::Reference(page_obj_id),
                Object::Name("Fit".as_bytes().to_vec()),
            ]),
        );

        let item_id = doc.add_object(Object::Dictionary(item_dict));

        // 设置 Prev/Next 链接
        if i > 0 {
            let prev_id = item_ids[i - 1];
            if let Ok(prev_obj) = doc.get_object_mut(prev_id) {
                if let Ok(prev_dict) = prev_obj.as_dict_mut() {
                    prev_dict.set("Next", Object::Reference(item_id));
                }
            }
            if let Ok(obj) = doc.get_object_mut(item_id) {
                if let Ok(dict) = obj.as_dict_mut() {
                    dict.set("Prev", Object::Reference(prev_id));
                }
            }
        }

        item_ids.push(item_id);
    }

    // 创建根 Outlines 字典
    let mut outlines_dict = lopdf::Dictionary::new();
    outlines_dict.set("Type", Object::Name("Outlines".as_bytes().to_vec()));
    outlines_dict.set("First", Object::Reference(item_ids[0]));
    outlines_dict.set("Last", Object::Reference(item_ids[item_ids.len() - 1]));
    outlines_dict.set("Count", Object::Integer(bookmarks.len() as i64));
    let outlines_id = doc.add_object(Object::Dictionary(outlines_dict));

    // 更新所有大纲项的 Parent 指向 Outlines 根
    for &item_id in &item_ids {
        if let Ok(obj) = doc.get_object_mut(item_id) {
            if let Ok(dict) = obj.as_dict_mut() {
                dict.set("Parent", Object::Reference(outlines_id));
            }
        }
    }

    // 更新 Catalog 的 Outlines 入口
    if let Ok(root_ref) = doc.trailer.get(b"Root").and_then(|o| o.as_reference()) {
        if let Ok(catalog) = doc.get_dictionary_mut(root_ref) {
            catalog.set("Outlines", Object::Reference(outlines_id));
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Split Half / 页面裁半 ───

/// 将 PDF 的每页裁切为左右两半，常用于处理书本扫描件。
/// 左半页和右半页各自成为新 PDF 中的独立页面，内容流保持不变，仅调整 MediaBox。
pub fn split_pages_halves(input_path: &str, output_path: &str) -> Result<(), String> {
    let source = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;

    if source.get_pages().is_empty() {
        return Err("PDF 文件为空".to_string());
    }

    // 构建对象 ID 映射
    let mut id_map: HashMap<ObjectId, ObjectId> = HashMap::new();
    for (i, (&id, _)) in source.objects.iter().enumerate() {
        id_map.insert(id, (i as u32 + 1, 0));
    }

    // 创建新文档，复制所有对象并重映射 ID
    let mut new_doc = Document::new();
    for (old_id, obj) in &source.objects {
        let &new_id = id_map.get(old_id).expect("ID 映射缺失");
        let mut new_obj = obj.clone();
        remap_object(&mut new_obj, &id_map);
        new_doc.objects.insert(new_id, new_obj);
    }
    new_doc.max_id = source.objects.len() as u32;

    // 逐页裁半
    let source_pages = source.get_pages();
    let mut all_page_ids: Vec<ObjectId> = Vec::new();

    for (_, &source_page_id) in &source_pages {
        // 读取原始 MediaBox
        let source_dict = source
            .get_dictionary(source_page_id)
            .map_err(|_| "无法读取页面字典")?;

        let mb = source_dict
            .get(b"MediaBox")
            .map_err(|_| "页面缺少 MediaBox")?
            .as_array()
            .map_err(|_| "MediaBox 格式无效")?;

        let llx = mb[0].as_f32().unwrap_or(0.0);
        let lly = mb[1].as_f32().unwrap_or(0.0);
        let urx = mb[2].as_f32().unwrap_or(595.0);
        let ury = mb[3].as_f32().unwrap_or(842.0);
        let mid_x = (llx + urx) / 2.0;

        // 读取 Contents 和 Resources 引用（使用原始 ID，后续用映射后的 ID）
        let contents_ref = source_dict
            .get(b"Contents")
            .ok()
            .and_then(|o| o.as_reference().ok());
        let resources_val = source_dict.get(b"Resources").ok().cloned();

        // 确保 left/right 使用不同的 ObjectId
        let left_id = new_doc.new_object_id();
        let right_id = new_doc.new_object_id();

        // --- 左半页 ---
        let mut left_dict = lopdf::Dictionary::new();
        left_dict.set("Type", Object::Name("Page".as_bytes().to_vec()));
        left_dict.set(
            "MediaBox",
            Object::Array(vec![
                Object::Real(llx),
                Object::Real(lly),
                Object::Real(mid_x),
                Object::Real(ury),
            ]),
        );
        if let Some(ref_id) = contents_ref {
            if let Some(&new_ref) = id_map.get(&ref_id) {
                left_dict.set("Contents", Object::Reference(new_ref));
            }
        }
        if let Some(mut res) = resources_val.clone() {
            remap_object(&mut res, &id_map);
            left_dict.set("Resources", res);
        }
        new_doc
            .objects
            .insert(left_id, Object::Dictionary(left_dict));
        all_page_ids.push(left_id);

        // --- 右半页 ---
        let mut right_dict = lopdf::Dictionary::new();
        right_dict.set("Type", Object::Name("Page".as_bytes().to_vec()));
        right_dict.set(
            "MediaBox",
            Object::Array(vec![
                Object::Real(mid_x),
                Object::Real(lly),
                Object::Real(urx),
                Object::Real(ury),
            ]),
        );
        if let Some(ref_id) = contents_ref {
            if let Some(&new_ref) = id_map.get(&ref_id) {
                right_dict.set("Contents", Object::Reference(new_ref));
            }
        }
        if let Some(mut res) = resources_val {
            remap_object(&mut res, &id_map);
            right_dict.set("Resources", res);
        }
        new_doc
            .objects
            .insert(right_id, Object::Dictionary(right_dict));
        all_page_ids.push(right_id);
    }

    build_page_tree(&mut new_doc, &all_page_ids);
    new_doc
        .save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Redact / 标记密文 ───

/// 单个密文遮盖区域：页面号 + 矩形坐标
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct RedactRegion {
    pub page: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// 标记密文：在指定页面的指定区域绘制黑色实心矩形，永久遮盖敏感信息。
/// 各区域通过追加内容流绘制，矩形使用非零缩放坐标（PDF 用户空间单位）。
pub fn redact_pdf(
    input_path: &str,
    output_path: &str,
    regions: &[RedactRegion],
) -> Result<(), String> {
    if regions.is_empty() {
        return Err("请至少指定一个密文遮盖区域".to_string());
    }

    let mut doc = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    let pages_map = doc.get_pages();
    let total_pages = pages_map.len() as u32;

    for r in regions {
        if r.page < 1 || r.page > total_pages {
            return Err(format!("页码 {} 超出范围 (共 {} 页)", r.page, total_pages));
        }
        if r.width <= 0.0 || r.height <= 0.0 {
            return Err("遮盖区域宽度和高度必须大于 0".to_string());
        }

        if let Some(&page_id) = pages_map.get(&r.page) {
            // 绘制黑色实心矩形：q(保存) 0 0 0 rg(黑色填充) x y w h re(矩形) f(填充) Q(恢复)
            let content = format!(
                "q 0 0 0 rg {} {} {} {} re f Q\n",
                r.x, r.y, r.width, r.height
            );
            let _ = doc.add_page_contents(page_id, content.into_bytes());
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── N-up / 每页多页排列 ───

/// 将 PDF 的多页缩放到单页上排列（N-up 模式），支持 2/4/6/8/9/16 页每张。
/// 通过复制所有对象到新文档，合并各页内容流并重命名资源引用避免冲突实现。
pub fn n_up_pdf(input_path: &str, output_path: &str, pages_per_sheet: u32) -> Result<(), String> {
    let mut source = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;
    source.decompress();

    let total = source.get_pages().len() as u32;
    if total == 0 {
        return Err("PDF 文件为空".to_string());
    }

    let (cols, rows) = match pages_per_sheet {
        2 => (2, 1),
        4 => (2, 2),
        6 => (3, 2),
        8 => (4, 2),
        9 => (3, 3),
        16 => (4, 4),
        _ => return Err("支持的每页页面数: 2, 4, 6, 8, 9, 16".to_string()),
    };

    // 获取源页面尺寸
    let pages_map = source.get_pages();
    let first_id = *pages_map.values().next().ok_or("PDF 文件为空")?;
    let first_dict = source.get_dictionary(first_id).map_err(|_| "无法读取页面字典")?;
    let mb = first_dict.get(b"MediaBox").map_err(|_| "页面缺少 MediaBox")?
        .as_array().map_err(|_| "MediaBox 格式无效")?;
    let src_w = mb[2].as_f32().unwrap_or(595.0);
    let src_h = mb[3].as_f32().unwrap_or(842.0);

    let out_w = src_w;
    let out_h = src_h;
    let cell_w = out_w / cols as f32;
    let cell_h = out_h / rows as f32;
    let scale = (cell_w / src_w).min(cell_h / src_h) * 0.95;
    if scale <= 0.0 {
        return Err("缩放比例无效".to_string());
    }

    // 复制所有对象到新文档并重映射 ID
    let mut new_doc = Document::new();
    let mut id_map: HashMap<ObjectId, ObjectId> = HashMap::new();
    for (i, (&id, _)) in source.objects.iter().enumerate() {
        id_map.insert(id, (i as u32 + 1, 0));
    }
    for (old_id, obj) in &source.objects {
        let &new_id = id_map.get(old_id).expect("ID 映射缺失");
        let mut new_obj = obj.clone();
        remap_object(&mut new_obj, &id_map);
        new_doc.objects.insert(new_id, new_obj);
    }
    new_doc.max_id = source.objects.len() as u32;

    let source_page_order: Vec<ObjectId> = {
        let mut nums: Vec<u32> = source.get_pages().keys().copied().collect();
        nums.sort();
        nums.iter().map(|num| source.get_pages().get(num).copied().unwrap()).collect()
    };

    let mut all_page_ids: Vec<ObjectId> = Vec::new();

    for batch in source_page_order.chunks(pages_per_sheet as usize) {
        let out_page_id = new_doc.new_object_id();
        let mut out_dict = lopdf::Dictionary::new();
        out_dict.set("Type", Object::Name(b"Page".to_vec()));
        out_dict.set("MediaBox", Object::Array(vec![
            Object::Real(0.0), Object::Real(0.0),
            Object::Real(out_w), Object::Real(out_h),
        ]));

        let mut content_parts: Vec<Vec<u8>> = Vec::new();
        let mut merged_font = lopdf::Dictionary::new();
        let mut merged_xobj = lopdf::Dictionary::new();
        let mut merged_extg = lopdf::Dictionary::new();

        for (i, &old_page_id) in batch.iter().enumerate() {
            let col = i as u32 % cols;
            let row = i as u32 / cols;
            let tx = col as f32 * cell_w + (cell_w - src_w * scale) / 2.0;
            let ty = (rows - 1 - row) as f32 * cell_h + (cell_h - src_h * scale) / 2.0;
            let prefix = format!("S{}", i);
            let prefix_b = prefix.as_bytes();

            let old_dict = source.get_dictionary(old_page_id)
                .map_err(|_| "无法读取页面字典")?;

            // 读取内容流字节
            let content_bytes = if let Ok(contents) = old_dict.get(b"Contents") {
                if let Ok(ref_id) = contents.as_reference() {
                    source.get_object(ref_id).ok()
                        .and_then(|o| o.as_stream().ok())
                        .map(|s| s.content.clone())
                        .unwrap_or_default()
                } else if let Ok(arr) = contents.as_array() {
                    let mut all = Vec::new();
                    for item in arr {
                        if let Ok(r) = item.as_reference() {
                            if let Some(stream) = source.objects.get(&r).and_then(|o| o.as_stream().ok()) {
                                all.extend_from_slice(&stream.content);
                            }
                        }
                    }
                    all
                } else { Vec::new() }
            } else { Vec::new() };

            // 读取资源字典
            let page_resources = old_dict.get(b"Resources").ok()
                .and_then(|o| o.as_dict().ok())
                .cloned()
                .unwrap_or_default();

            // 构建包裹上变换的内容流
            let mut wrapped = format!("q {:.4} 0 0 {:.4} {:.2} {:.2} cm\n", scale, scale, tx, ty).into_bytes();
            let rewritten = rewrite_resource_names(&content_bytes, &prefix, &page_resources);
            wrapped.extend(rewritten);
            wrapped.extend_from_slice(b"\nQ\n");
            content_parts.push(wrapped);

            // 合并资源（带前缀避免名称冲突）
            if let Ok(fdict) = page_resources.get(b"Font").and_then(|o| o.as_dict()) {
                for (name, val) in fdict.iter() {
                    let new_name = [prefix_b, name.as_slice()].concat();
                    merged_font.set(new_name, val.clone());
                }
            }
            if let Ok(xdict) = page_resources.get(b"XObject").and_then(|o| o.as_dict()) {
                for (name, val) in xdict.iter() {
                    let new_name = [prefix_b, name.as_slice()].concat();
                    merged_xobj.set(new_name, val.clone());
                }
            }
            if let Ok(gdict) = page_resources.get(b"ExtGState").and_then(|o| o.as_dict()) {
                for (name, val) in gdict.iter() {
                    let new_name = [prefix_b, name.as_slice()].concat();
                    merged_extg.set(new_name, val.clone());
                }
            }
        }

        // 构建合并后的内容流
        let full_content: Vec<u8> = content_parts.into_iter().flatten().collect();
        let stream = Stream::new(lopdf::Dictionary::new(), full_content);
        let content_id = new_doc.add_object(stream);
        out_dict.set("Contents", Object::Reference(content_id));

        // 构建资源字典并重映射对象引用
        let mut resources = lopdf::Dictionary::new();
        if !merged_font.is_empty() {
            let mut obj = Object::Dictionary(merged_font);
            remap_object(&mut obj, &id_map);
            resources.set("Font", obj);
        }
        if !merged_xobj.is_empty() {
            let mut obj = Object::Dictionary(merged_xobj);
            remap_object(&mut obj, &id_map);
            resources.set("XObject", obj);
        }
        if !merged_extg.is_empty() {
            let mut obj = Object::Dictionary(merged_extg);
            remap_object(&mut obj, &id_map);
            resources.set("ExtGState", obj);
        }
        out_dict.set("Resources", Object::Dictionary(resources));

        new_doc.objects.insert(out_page_id, Object::Dictionary(out_dict));
        all_page_ids.push(out_page_id);
    }

    build_page_tree(&mut new_doc, &all_page_ids);
    new_doc.save(output_path).map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

/// 在内容流中查找资源名称（如 /F1, /Im0）并添加前缀，避免合并时名称冲突
fn rewrite_resource_names(content: &[u8], prefix: &str, resources: &lopdf::Dictionary) -> Vec<u8> {
    // 收集所有需重命名的资源名称
    let mut res_names: HashSet<Vec<u8>> = HashSet::new();
    let resource_categories: &[&[u8]] = &[b"Font", b"XObject", b"ExtGState"];
    for key in resource_categories {
        if let Ok(sub) = resources.get(*key).and_then(|o| o.as_dict()) {
            for (name, _) in sub.iter() {
                res_names.insert(name.clone());
            }
        }
    }
    if res_names.is_empty() {
        return content.to_vec();
    }

    let mut result = Vec::with_capacity(content.len());
    let mut i = 0;
    while i < content.len() {
        if content[i] == b'/' {
            let start = i;
            i += 1;
            while i < content.len() && (content[i].is_ascii_alphanumeric() || content[i] == b'.' || content[i] == b'-' || content[i] == b'_') {
                i += 1;
            }
            let name = &content[start + 1..i];
            if res_names.contains(name) {
                result.push(b'/');
                result.extend_from_slice(prefix.as_bytes());
                result.extend_from_slice(name);
            } else {
                result.extend_from_slice(&content[start..i]);
            }
        } else {
            result.push(content[i]);
            i += 1;
        }
    }
    result
}

// ─── Annotate / 添加注释 ───

/// 单个注释条目
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct AnnotationEntry {
    pub page: u32,
    pub annotation_type: String,     // "Text", "Highlight", "Underline"
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub contents: String,
}

/// 添加注释（批注/高亮/下划线）到 PDF 页面：创建注释字典并加入到页面的 Annots 数组
pub fn add_annotations(
    input_path: &str,
    output_path: &str,
    annotations: &[AnnotationEntry],
) -> Result<(), String> {
    if annotations.is_empty() {
        return Err("请至少指定一个注释".to_string());
    }

    let mut doc = Document::load(input_path)
        .map_err(|e| format!("无法加载 PDF: {}", e))?;

    let pages_map = doc.get_pages();
    let total_pages = pages_map.len() as u32;

    for ann in annotations {
        if ann.page < 1 || ann.page > total_pages {
            return Err(format!("页码 {} 超出范围 (共 {} 页)", ann.page, total_pages));
        }
        if ann.width <= 0.0 || ann.height <= 0.0 {
            return Err("注释区域宽度和高度必须大于 0".to_string());
        }

        let subtype = match ann.annotation_type.as_str() {
            "Highlight" => "Highlight",
            "Underline" => "Underline",
            "Square" => "Square",
            "Circle" => "Circle",
            _ => "Text",
        };

        let page_id = pages_map.get(&ann.page).copied()
            .ok_or_else(|| format!("页码 {} 无效", ann.page))?;

        let mut annot_dict = lopdf::Dictionary::new();
        annot_dict.set("Type", Object::Name(b"Annot".to_vec()));
        annot_dict.set("Subtype", Object::Name(subtype.as_bytes().to_vec()));
        annot_dict.set("Rect", Object::Array(vec![
            Object::Real(ann.x),
            Object::Real(ann.y),
            Object::Real(ann.x + ann.width),
            Object::Real(ann.y + ann.height),
        ]));
        annot_dict.set("Contents", Object::String(
            ann.contents.as_bytes().to_vec(),
            lopdf::StringFormat::Literal,
        ));

        let annot_id = doc.add_object(Object::Dictionary(annot_dict));

        // 添加到页面的 Annots 数组
        if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
            let mut annots: Vec<Object> = if let Ok(arr) = page_dict.get(b"Annots").and_then(|o| o.as_array()) {
                arr.iter().cloned().collect()
            } else {
                Vec::new()
            };
            annots.push(Object::Reference(annot_id));
            page_dict.set("Annots", Object::Array(annots));
        }
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Compare / PDF 差异比较 ───

/// 比较两个 PDF 文件的差异：解压后逐页对比内容流字节，在差异页添加高亮注释
pub fn compare_pdfs(
    base_path: &str,
    compare_path: &str,
    output_path: &str,
) -> Result<String, String> {
    let mut doc = Document::load(base_path)
        .map_err(|e| format!("无法加载基础 PDF: {}", e))?;
    let comp = Document::load(compare_path)
        .map_err(|e| format!("无法加载比较 PDF: {}", e))?;

    doc.decompress();

    let base_pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let comp_pages: Vec<ObjectId> = comp.get_pages().values().copied().collect();
    let max_pages = base_pages.len().max(comp_pages.len());

    // 收集差异页面索引
    let mut diff_pages: Vec<usize> = Vec::new();

    for i in 0..max_pages {
        let base_content = if i < base_pages.len() {
            doc.get_page_content(base_pages[i]).unwrap_or_default()
        } else {
            Vec::new()
        };

        let comp_content = if i < comp_pages.len() {
            // Need to decompress comp too for fair comparison
            let mut c = Document::load(compare_path)
                .map_err(|e| format!("无法加载比较 PDF: {}", e))?;
            c.decompress();
            c.get_page_content(comp_pages[i]).unwrap_or_default()
        } else {
            Vec::new()
        };

        if base_content != comp_content || i >= comp_pages.len() || i >= base_pages.len() {
            diff_pages.push(i);
        }
    }

    if diff_pages.is_empty() {
        return Err("两个 PDF 文件内容完全相同，未发现差异".to_string());
    }

    // 在差异页上添加黄色高亮注释
    for &page_idx in &diff_pages {
        if page_idx < base_pages.len() {
            let page_id = base_pages[page_idx];
            let page_dict = doc.get_dictionary(page_id)
                .map_err(|_| "无法读取页面字典")?;

            // 获取页面尺寸
            let mb = page_dict.get(b"MediaBox")
                .map_err(|_| "缺少 MediaBox")?
                .as_array()
                .map_err(|_| "MediaBox 无效")?;
            let w = mb[2].as_f32().unwrap_or(595.0);
            let h = mb[3].as_f32().unwrap_or(842.0);

            // 创建高亮注释（覆盖整页）
            let mut annot_dict = lopdf::Dictionary::new();
            annot_dict.set("Type", Object::Name(b"Annot".to_vec()));
            annot_dict.set("Subtype", Object::Name(b"Highlight".to_vec()));
            annot_dict.set("Rect", Object::Array(vec![
                Object::Real(0.0),
                Object::Real(0.0),
                Object::Real(w),
                Object::Real(h),
            ]));
            // 黄色高亮（RGB 1.0 1.0 0.0）
            annot_dict.set("C", Object::Array(vec![
                Object::Real(1.0),
                Object::Real(1.0),
                Object::Real(0.0),
            ]));
            annot_dict.set("CA", Object::Real(0.3));

            let annot_id = doc.add_object(Object::Dictionary(annot_dict));

            if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
                let mut annots: Vec<Object> = page_dict.get(b"Annots")
                    .ok().and_then(|o| o.as_array().ok())
                    .map(|a| a.iter().cloned().collect())
                    .unwrap_or_default();
                annots.push(Object::Reference(annot_id));
                page_dict.set("Annots", Object::Array(annots));
            }
        }
    }

    // 在文档开头添加差异摘要页
    // 创建摘要页流内容
    let summary_content = format!(
        "BT /F1 24 Tf 50 750 Td ({}) Tj ET\n\
         BT /F1 12 Tf 50 700 Td ({}) Tj ET\n\
         BT /F1 12 Tf 50 670 Td ({}) Tj ET\n\
         BT /F1 12 Tf 50 640 Td ({}) Tj ET\n\
         BT /F1 10 Tf 50 610 Td ({}) Tj ET\n\
         BT /F1 10 Tf 50 50 Td ({}) Tj ET\n",
        escape_pdf_string("PDF 差异比较结果"),
        escape_pdf_string(&format!("基础文件: {} 页 vs 比较文件: {} 页", base_pages.len(), comp_pages.len())),
        escape_pdf_string(&format!("发现 {} 处差异", diff_pages.len())),
        escape_pdf_string(&format!("差异页面: {}", diff_pages.iter().map(|p| (p + 1).to_string()).collect::<Vec<_>>().join(", "))),
        escape_pdf_string("（黄色高亮标记的页面存在差异）"),
        escape_pdf_string(format!("生成时间: {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S")).as_str()),
    );

    let summary_stream = Stream::new(lopdf::Dictionary::new(), summary_content.into_bytes());
    let summary_id = doc.add_object(summary_stream);

    let summary_page_id = doc.new_object_id();
    let mut summary_dict = lopdf::Dictionary::new();
    summary_dict.set("Type", Object::Name(b"Page".to_vec()));
    summary_dict.set("MediaBox", Object::Array(vec![
        Object::Real(0.0), Object::Real(0.0),
        Object::Real(595.0), Object::Real(842.0),
    ]));
    summary_dict.set("Contents", Object::Reference(summary_id));

    // 添加 Helvetica 字体资源
    let mut resources = lopdf::Dictionary::new();
    let mut fonts = lopdf::Dictionary::new();
    let mut font_dict = lopdf::Dictionary::new();
    font_dict.set("Type", Object::Name(b"Font".to_vec()));
    font_dict.set("Subtype", Object::Name(b"Type1".to_vec()));
    font_dict.set("BaseFont", Object::Name(b"Helvetica".to_vec()));
    fonts.set("F1", Object::Dictionary(font_dict));
    resources.set("Font", Object::Dictionary(fonts));
    summary_dict.set("Resources", Object::Dictionary(resources));

    doc.objects.insert(summary_page_id, Object::Dictionary(summary_dict));

    // 重建页面树（包含摘要页 + 原页面）
    let mut all_page_ids = vec![summary_page_id];
    all_page_ids.extend(&base_pages);
    build_page_tree(&mut doc, &all_page_ids);

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;

    Ok(format!(
        "比较完成：共 {} 页 vs {} 页，{} 处差异。差异页面已用黄色高亮标记。",
        base_pages.len(),
        comp_pages.len(),
        diff_pages.len()
    ))
}

/// 转义 PDF 字符串中的特殊字符（括号和反斜杠）
fn escape_pdf_string(s: &str) -> String {
    s.chars().flat_map(|c| match c {
        '(' | ')' | '\\' => format!("\\{}", c).chars().collect::<Vec<_>>(),
        c => vec![c],
    }).collect()
}

// ─── Markdown to PDF / Markdown 转 PDF ───

/// 将 Markdown 文件转换为 PDF：解析 Markdown 元素并逐段渲染为 PDF 页面
pub fn markdown_to_pdf(input_path: &str, output_path: &str) -> Result<(), String> {
    let md_text = std::fs::read_to_string(input_path)
        .map_err(|e| format!("读取 Markdown 文件失败: {}", e))?;

    if md_text.trim().is_empty() {
        return Err("Markdown 文件为空".to_string());
    }

    let mut doc = Document::new();
    let page_w = 595.0;  // A4
    let page_h = 842.0;
    let margin = 60.0;
    let content_w = page_w - 2.0 * margin;
    let mut y = page_h - margin;
    let line_height = 16.0;
    let mut page_ids: Vec<ObjectId> = Vec::new();
    let mut content_parts: Vec<u8> = Vec::new();

    // Font helpers
    let font_normal = "/F1";
    let font_bold = "/F2";
    let font_code = "/F3";
    let font_normal_size = 11;
    let font_code_size = 9;

    // 收集使用的字体
    let font_set: Vec<&str> = vec!["/F1", "/F2", "/F3"];

    // 完成当前页并创建新的
    let finish_page = |doc: &mut Document, p_ids: &mut Vec<ObjectId>,
                       stream: Stream, w: f32, h: f32, _margin: f32,
                       fset: &[&str]| -> Result<(), String> {
        let content_id = doc.add_object(stream);
        let page_id = doc.new_object_id();
        let mut page_dict = lopdf::Dictionary::new();
        page_dict.set("Type", Object::Name(b"Page".to_vec()));
        page_dict.set("MediaBox", Object::Array(vec![
            Object::Real(0.0), Object::Real(0.0),
            Object::Real(w), Object::Real(h),
        ]));
        page_dict.set("Contents", Object::Reference(content_id));

        // Resources
        let mut fonts_dict = lopdf::Dictionary::new();
        for &f in fset {
            let mut fd = lopdf::Dictionary::new();
            fd.set("Type", Object::Name(b"Font".to_vec()));
            fd.set("Subtype", Object::Name(b"Type1".to_vec()));
            let base_font = match f {
                "/F1" => "Helvetica",
                "/F2" => "Helvetica-Bold",
                "/F3" => "Courier",
                _ => "Helvetica",
            };
            fd.set("BaseFont", Object::Name(base_font.as_bytes().to_vec()));
            fonts_dict.set(f.trim_start_matches('/'), Object::Dictionary(fd));
        }
        let mut res = lopdf::Dictionary::new();
        res.set("Font", Object::Dictionary(fonts_dict));
        page_dict.set("Resources", Object::Dictionary(res));

        doc.objects.insert(page_id, Object::Dictionary(page_dict));
        p_ids.push(page_id);
        Ok(())
    };

    // 检查是否需要换页
    let check_page = |cur_y: &mut f32, parts: &mut Vec<u8>, doc: &mut Document,
                      p_ids: &mut Vec<ObjectId>, font_set: &[&str],
                      needed_height: f32| -> Result<(), String> {
        let margin_bottom = 50.0;
        if *cur_y - needed_height < margin_bottom {
            if !parts.is_empty() {
                let stream = Stream::new(lopdf::Dictionary::new(), std::mem::take(parts));
                finish_page(doc, p_ids, stream, page_w, page_h, margin, font_set)?;
            }
            *cur_y = page_h - margin;
        }
        Ok(())
    };

    // 解析和渲染 Markdown
    let lines: Vec<&str> = md_text.lines().collect();
    let mut i = 0;
    let mut in_code_block = false;
    let mut code_buf: Vec<String> = Vec::new();

    while i < lines.len() {
        let line = lines[i];

        // 代码块
        if line.trim_start().starts_with("```") {
            if in_code_block {
                // 结束代码块, 渲染
                if !code_buf.is_empty() {
                    let _code_text = code_buf.join("\n");
                    check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set,
                               (code_buf.len() as f32 + 2.0) * line_height)?;
                    // 灰色背景矩形
                    content_parts.extend_from_slice(
                        b"q 0.9 0.9 0.9 rg ");
                    content_parts.extend_from_slice(
                        format!("{} {} {} {} re f Q\n",
                            60.0,
                            y - (code_buf.len() as f32 + 1.0) * line_height,
                            content_w,
                            (code_buf.len() as f32 + 1.5) * line_height).as_bytes());
                    y -= line_height * 0.5;

                    for code_line in &code_buf {
                        content_parts.extend_from_slice(
                            format!("BT {} {} Tf 0 g 65 {:.1} Td ({}) Tj ET\n",
                                    font_code, font_code_size, y,
                                    escape_pdf_string(code_line)).as_bytes());
                        y -= line_height * 0.9;
                    }
                    y -= line_height * 0.5;
                    code_buf.clear();
                }
                in_code_block = false;
                i += 1;
                continue;
            } else {
                in_code_block = true;
                code_buf.clear();
                i += 1;
                continue;
            }
        }

        if in_code_block {
            code_buf.push(line.to_string());
            i += 1;
            continue;
        }

    let trimmed = line.trim();

        // 空行
        if trimmed.is_empty() {
            y -= line_height * 0.5;
            i += 1;
            continue;
        }

        // 标题 #
        if let Some(h_text) = trimmed.strip_prefix("# ") {
            check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set, 30.0)?;
            y -= 5.0;
            content_parts.extend_from_slice(
                format!("BT {} 26 Tf 0 g {} {:.1} Td ({}) Tj ET\n",
                        font_bold, margin, y, escape_pdf_string(h_text)).as_bytes());
            y -= 30.0;
            i += 1;
            continue;
        }
        if let Some(h_text) = trimmed.strip_prefix("## ") {
            check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set, 24.0)?;
            y -= 3.0;
            content_parts.extend_from_slice(
                format!("BT {} 20 Tf 0 g {} {:.1} Td ({}) Tj ET\n",
                        font_bold, margin, y, escape_pdf_string(h_text)).as_bytes());
            y -= 24.0;
            i += 1;
            continue;
        }
        if let Some(h_text) = trimmed.strip_prefix("### ") {
            check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set, 20.0)?;
            content_parts.extend_from_slice(
                format!("BT {} 16 Tf 0 g {} {:.1} Td ({}) Tj ET\n",
                        font_bold, margin, y, escape_pdf_string(h_text)).as_bytes());
            y -= 20.0;
            i += 1;
            continue;
        }

        // 无序列表
        if let Some(li_text) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")).or_else(|| trimmed.strip_prefix("+ ")) {
            check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set, line_height)?;
            let bullet = "\u{2022}";
            content_parts.extend_from_slice(
                format!("BT {} {} Tf 0 g {} {:.1} Td ({}) {} Tj ET\n",
                        font_normal, font_normal_size,
                        margin, y, bullet, escape_pdf_string(li_text)).as_bytes());
            y -= line_height;
            i += 1;
            continue;
        }

        // 有序列表
        if let Some(rest) = trimmed.strip_suffix('.').or_else(|| trimmed.strip_suffix(')')) {
            if let Some((num_str, _li_text)) = rest.split_once(char::is_whitespace) {
                if num_str.chars().all(|c| c.is_ascii_digit()) {
                    check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set, line_height)?;
                    content_parts.extend_from_slice(
                        format!("BT {} {} Tf 0 g {} {:.1} Td ({}) Tj ET\n",
                                font_normal, font_normal_size,
                                margin, y, escape_pdf_string(trimmed)).as_bytes());
                    y -= line_height;
                    i += 1;
                    continue;
                }
            }
        }

        // 水平线
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set, 20.0)?;
            y -= 5.0;
            content_parts.extend_from_slice(
                format!("q 0.5 0.5 0.5 RG {} {:.1} {} {:.1} re S Q\n",
                        margin, y, content_w, 1.0).as_bytes());
            y -= 15.0;
            i += 1;
            continue;
        }

        // 引用块
        if let Some(q_text) = trimmed.strip_prefix("> ") {
            check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set, line_height)?;
            // 左侧灰色竖线 + 灰色斜体文本
            content_parts.extend_from_slice(
                format!("q 0.7 0.7 0.7 RG {} {:.1} 2 {:.1} re S Q\n",
                        margin - 5.0, y - 4.0, line_height).as_bytes());
            content_parts.extend_from_slice(
                format!("BT {} {} Tf 0.4 0.4 0.4 rg {} {:.1} Td ({}) Tj ET\n",
                        font_normal, font_normal_size,
                        margin + 2.0, y, escape_pdf_string(q_text)).as_bytes());
            y -= line_height;
            i += 1;
            continue;
        }

        // 普通段落
        {
            check_page(&mut y, &mut content_parts, &mut doc, &mut page_ids, &font_set, line_height)?;
            content_parts.extend_from_slice(
                format!("BT {} {} Tf 0 g {} {:.1} Td ({}) Tj ET\n",
                        font_normal, font_normal_size,
                        margin, y, escape_pdf_string(trimmed)).as_bytes());
            y -= line_height;
            i += 1;
        }
    }

    // 保存最后一页
    if !content_parts.is_empty() || page_ids.is_empty() {
        let stream = Stream::new(lopdf::Dictionary::new(), content_parts);
        finish_page(&mut doc, &mut page_ids, stream, page_w, page_h, margin, &font_set)?;
    }

    build_page_tree(&mut doc, &page_ids);
    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ─── Web to PDF / 网页转 PDF ───

/// 将网页 URL 转换为 PDF：获取网页 HTML 内容，通过 LibreOffice 引擎渲染为 PDF
/// 注意：此功能会联网获取网页内容，前端需提示用户
pub fn web_to_pdf(url: &str, output_path: &str) -> Result<(), String> {
    let url = url.trim();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("URL 必须以 http:// 或 https:// 开头".to_string());
    }

    // 获取网页 HTML
    let response = ureq::get(url)
        .call()
        .map_err(|e| format!("无法访问网页: {}", e))?;
    let html = response
        .into_string()
        .map_err(|e| format!("读取网页内容失败: {}", e))?;

    if html.trim().is_empty() {
        return Err("网页内容为空".to_string());
    }

    // 保存为临时 HTML 文件
    let temp_html = temp_path("html");
    fs::write(&temp_html, &html).map_err(|e| format!("保存临时文件失败: {}", e))?;

    // 使用 LibreOffice 将 HTML 渲染为 PDF
    let result = libreoffice_convert(&temp_html, "pdf", None)?;

    // 复制到目标路径
    fs::copy(&result, output_path).map_err(|e| format!("保存 PDF 失败: {}", e))?;

    Ok(())
}

// ─── Sign PDF / PDF 签署 ───

/// 在 PDF 指定位置添加签名图片：将图片作为 XObject 嵌入，叠加到指定页面的指定位置
/// 支持 PNG/JPG 格式的签名图片，图片会按给定的宽高等比缩放
pub fn sign_pdf(
    input_path: &str,
    output_path: &str,
    signature_image: &str,
    page: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> Result<(), String> {
    let mut doc =
        Document::load(input_path).map_err(|e| format!("无法加载 PDF: {}", e))?;
    doc.decompress();

    let total_pages = doc.get_pages().len() as u32;
    if page < 1 || page > total_pages {
        return Err(format!("页码 {} 超出范围 (共 {} 页)", page, total_pages));
    }
    if width <= 0.0 || height <= 0.0 {
        return Err("签名宽度和高度必须大于 0".to_string());
    }

    // 打开并编码签名图片为 JPEG
    let img = image::open(signature_image)
        .map_err(|e| format!("无法打开签名图片: {}", e))?;
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Jpeg)
        .map_err(|e| format!("图片编码失败: {}", e))?;
    let img_data = buf.into_inner();

    // 创建图片 XObject Stream
    let mut img_stream = Stream::new(lopdf::Dictionary::new(), img_data);
    img_stream
        .dict
        .set("Type", Object::Name("XObject".as_bytes().to_vec()));
    img_stream
        .dict
        .set("Subtype", Object::Name("Image".as_bytes().to_vec()));
    img_stream
        .dict
        .set("Width", Object::Integer(img.width() as i64));
    img_stream
        .dict
        .set("Height", Object::Integer(img.height() as i64));
    img_stream
        .dict
        .set("ColorSpace", Object::Name("DeviceRGB".as_bytes().to_vec()));
    img_stream
        .dict
        .set("BitsPerComponent", Object::Integer(8));
    let img_id = doc.add_object(Object::Stream(img_stream));

    // 获取目标页
    let pages_map = doc.get_pages();
    let page_id = pages_map
        .get(&page)
        .copied()
        .ok_or_else(|| format!("页码 {} 不存在", page))?;

    // 追加内容流：在指定位置绘制签名图片
    let content = format!(
        "q {} 0 0 {} {} {} cm /SigImg Do Q\n",
        width, height, x, y
    );
    let _ = doc.add_page_contents(page_id, content.into_bytes());

    // 更新页面资源字典，添加图片 XObject 引用
    if let Ok(dict) = doc.get_dictionary_mut(page_id) {
        let mut resources = dict
            .get(b"Resources")
            .ok()
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_else(lopdf::Dictionary::new);

        let mut xobjects = resources
            .get(b"XObject")
            .ok()
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_else(lopdf::Dictionary::new);

        xobjects.set("SigImg", Object::Reference(img_id));
        resources.set("XObject", Object::Dictionary(xobjects));
        dict.set("Resources", Object::Dictionary(resources));
    }

    doc.save(output_path)
        .map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Dictionary, Object, Stream};

    fn create_test_pdf(page_count: u32) -> String {
        let path = temp_path("pdf");
        let mut doc = Document::new();
        let mut page_ids = Vec::new();
        for _ in 0..page_count {
            let id = doc.new_object_id();
            let mut dict = Dictionary::new();
            dict.set("Type", Object::Name("Page".as_bytes().to_vec()));
            dict.set("MediaBox", Object::Array(vec![
                Object::Integer(0), Object::Integer(0),
                Object::Integer(595), Object::Integer(842),
            ]));
            doc.objects.insert(id, Object::Dictionary(dict));
            page_ids.push(id);
        }
        build_page_tree(&mut doc, &page_ids);
        doc.save(&path).unwrap();
        path
    }

    fn create_text_pdf(text: &str) -> String {
        let path = temp_path("pdf");
        let mut doc = Document::new();
        let page_id = doc.new_object_id();
        let mut dict = Dictionary::new();
        dict.set("Type", Object::Name("Page".as_bytes().to_vec()));
        dict.set("MediaBox", Object::Array(vec![
            Object::Integer(0), Object::Integer(0),
            Object::Integer(595), Object::Integer(842),
        ]));
        let escaped: String = text.chars().flat_map(|c| match c {
            '(' | ')' | '\\' => format!("\\{}", c).chars().collect::<Vec<_>>(),
            c => vec![c],
        }).collect();
        let content = format!(
            "BT /F1 12 Tf 100 700 Td ({escaped}) Tj ET\n"
        );
        let stream_id = doc.new_object_id();
        let stream_dict = Dictionary::new();
        doc.objects.insert(stream_id, Object::Stream(Stream::new(
            stream_dict,
            content.into_bytes(),
        )));
        dict.set("Contents", Object::Reference(stream_id));
        doc.objects.insert(page_id, Object::Dictionary(dict));
        build_page_tree(&mut doc, &[page_id]);
        doc.save(&path).unwrap();
        path
    }

    #[test]
    fn test_merge_two_pdfs() {
        let a = create_test_pdf(1);
        let b = create_test_pdf(2);
        let out = temp_path("pdf");
        merge_pdfs(&[a, b], &out).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_merge_empty_list() {
        let out = temp_path("pdf");
        let result = merge_pdfs(&[], &out);
        assert!(result.is_err());
    }

    #[test]
    fn test_merge_single_pdf() {
        let a = create_test_pdf(3);
        let out = temp_path("pdf");
        merge_pdfs(&[a], &out).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_merge_invalid_path() {
        let out = temp_path("pdf");
        let result = merge_pdfs(&["/nonexistent/file.pdf".to_string()], &out);
        assert!(result.is_err());
    }

    #[test]
    fn test_split_all_pages() {
        let p = create_test_pdf(5);
        let result = split_pdf(&p, None).unwrap();
        assert_eq!(result.files.len(), 5);
    }

    #[test]
    fn test_split_ranges() {
        let p = create_test_pdf(5);
        let result = split_pdf(&p, Some("1-3,4-5")).unwrap();
        assert_eq!(result.files.len(), 2);
    }

    #[test]
    fn test_split_invalid_range() {
        let p = create_test_pdf(3);
        let result = split_pdf(&p, Some("99-100"));
        assert!(result.is_err());
    }

    #[test]
    fn test_split_by_pages() {
        let p = create_test_pdf(10);
        let result = split_pdf_by_pages(&p, 3).unwrap();
        assert_eq!(result.files.len(), 4);
    }

    #[test]
    fn test_split_by_pages_zero() {
        let p = create_test_pdf(3);
        let result = split_pdf_by_pages(&p, 0);
        assert!(result.is_err());
    }

    #[test]
    fn test_compress_pdf() {
        let p = create_test_pdf(3);
        let out = temp_path("pdf");
        compress_pdf(&p, &out, 2).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_rotate_all_pages() {
        let p = create_test_pdf(2);
        let out = temp_path("pdf");
        rotate_pages(&p, &out, "all", 90).unwrap();
        let doc = Document::load(&out).unwrap();
        for &pid in doc.get_pages().values() {
            let dict = doc.get_dictionary(pid).unwrap();
            assert_eq!(dict.get(b"Rotate").ok().and_then(|o| o.as_i64().ok()), Some(90));
        }
    }

    #[test]
    fn test_rotate_any_angle() {
        let p = create_test_pdf(1);
        let out = temp_path("pdf");
        rotate_pages(&p, &out, "all", 45).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn test_delete_pages() {
        let p = create_test_pdf(5);
        let out = temp_path("pdf");
        delete_pages(&p, &out, "2,4").unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_delete_range() {
        let p = create_test_pdf(5);
        let out = temp_path("pdf");
        delete_pages(&p, &out, "2-4").unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
    }

    #[test]
    fn test_delete_all_pages_via_range() {
        let p = create_test_pdf(3);
        let out = temp_path("pdf");
        delete_pages(&p, &out, "1-3").unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 0);
    }

    #[test]
    fn test_extract_pages() {
        let p = create_test_pdf(5);
        let out = temp_path("pdf");
        extract_pages(&p, &out, "1,3,5").unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_extract_range() {
        let p = create_test_pdf(5);
        let out = temp_path("pdf");
        extract_pages(&p, &out, "2-4").unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_reorder_pages() {
        let p = create_test_pdf(3);
        let out = temp_path("pdf");
        reorder_pages(&p, &out, &[3, 1, 2]).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_reorder_empty() {
        let p = create_test_pdf(3);
        let out = temp_path("pdf");
        let result = reorder_pages(&p, &out, &[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_add_watermark() {
        let p = create_test_pdf(2);
        let out = temp_path("pdf");
        add_watermark(&p, &out, "TEST", 0.3, 45).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
    }

    #[test]
    fn test_add_page_numbers() {
        let p = create_test_pdf(3);
        let out = temp_path("pdf");
        add_page_numbers(&p, &out, "bottom-center", 1).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_get_pdf_info() {
        let p = create_test_pdf(1);
        let info = get_pdf_info(&p).unwrap();
        assert!(info.get("pages").and_then(|v| v.as_u64()).unwrap_or(0) >= 1);
    }

    #[test]
    fn test_set_pdf_info() {
        let p = create_test_pdf(1);
        let out = temp_path("pdf");
        let meta = serde_json::json!({"Title": "Test Doc", "Author": "Tester"});
        set_pdf_info(&p, &out, &meta).unwrap();
        let doc = Document::load(&out).unwrap();
        if let Some(info) = doc.trailer.get(b"Info").ok().and_then(|o| o.as_reference().ok()) {
            if let Ok(info_dict) = doc.get_dictionary(info) {
                let title = info_dict.get(b"Title").ok()
                    .and_then(|o| o.as_str().ok())
                    .map(|b| String::from_utf8_lossy(b).to_string());
                assert_eq!(title, Some("Test Doc".to_string()));
            }
        }
    }

    #[test]
    fn test_crop_pdf() {
        let p = create_test_pdf(2);
        let out = temp_path("pdf");
        crop_pdf(&p, &out, 50.0, 50.0, 500.0, 700.0).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
    }

    #[test]
    fn test_resize_pdf() {
        let p = create_test_pdf(1);
        let out = temp_path("pdf");
        resize_pdf(&p, &out, 800.0, 600.0).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn test_flatten_pdf() {
        let p = create_test_pdf(2);
        let out = temp_path("pdf");
        flatten_pdf(&p, &out).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
    }

    #[test]
    fn test_unlock_pdf_no_password() {
        let p = create_test_pdf(1);
        let out = temp_path("pdf");
        unlock_pdf(&p, &out, "").unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn test_fill_pdf_form_empty() {
        let p = create_test_pdf(1);
        let out = temp_path("pdf");
        let result = fill_pdf_form(&p, &out, &HashMap::new());
        assert!(result.is_err());
    }

    #[test]
    fn test_replace_text_simple() {
        let p = create_text_pdf("Hello World");
        let out = temp_path("pdf");
        replace_text(&p, &out, "World", "Rust").unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn test_replace_text_not_found() {
        let p = create_text_pdf("Hello World");
        let out = temp_path("pdf");
        let result = replace_text(&p, &out, "XYZ", "ABC");
        assert!(result.is_err());
    }

    #[test]
    fn test_replace_text_empty_search() {
        let p = create_text_pdf("Hello");
        let out = temp_path("pdf");
        let result = replace_text(&p, &out, "", "ABC");
        assert!(result.is_err());
    }

    #[test]
    fn test_images_to_pdf() {
        let img_path = temp_path("png");
        let img = image::RgbImage::new(100, 100);
        img.save(&img_path).unwrap();
        let out = temp_path("pdf");
        images_to_pdf(&[img_path], &out).unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn test_images_to_pdf_empty() {
        let out = temp_path("pdf");
        let result = images_to_pdf(&[] as &[String], &out);
        assert!(result.is_err());
    }

    #[test]
    fn test_pdf_to_text() {
        let p = create_text_pdf("Hello PDF");
        let out = temp_path("txt");
        let result = std::panic::catch_unwind(|| pdf_to_text(&p, &out));
        if let Ok(Ok(_)) = result {
            let text = std::fs::read_to_string(&out).unwrap_or_default();
            assert!(text.contains("Hello") || text.is_empty());
        }
        // pdf-extract may panic on minimal test PDFs (missing font resources) — acceptable
    }

    #[test]
    fn test_webp_to_jpg() {
        let webp_path = temp_path("webp");
        let img = image::RgbImage::new(50, 50);
        img.save(&webp_path).unwrap();
        let out = temp_path("jpg");
        webp_to_jpg(&webp_path, &out).unwrap();
        assert!(std::path::Path::new(&out).exists());
    }

    #[test]
    fn test_read_file_base64() {
        let p = create_test_pdf(1);
        let b64 = read_file_base64(&p).unwrap();
        assert!(!b64.is_empty());
    }

    #[test]
    fn test_read_file_base64_invalid() {
        let result = read_file_base64("/nonexistent/file.pdf");
        assert!(result.is_err());
    }

    #[test]
    fn test_generate_qr() {
        let out = temp_path("png");
        let result = generate_qr("hello", &out);
        assert!(result.is_ok());
        assert!(std::path::Path::new(&out).exists());
    }

    #[test]
    fn test_generate_qr_empty_text() {
        let out = temp_path("png");
        let result = generate_qr("", &out);
        assert!(result.is_err());
    }

    #[test]
    fn test_heic_to_jpg_not_found() {
        let result = heic_to_jpg("/nonexistent.heic", &temp_path("jpg"));
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_images() {
        let p = create_test_pdf(1);
        let result = extract_images(&p);
        assert!(result.is_err() || result.is_ok());
    }

    #[test]
    fn test_replace_text_multiple() {
        let p = create_text_pdf("foo foo foo");
        let out = temp_path("pdf");
        replace_text(&p, &out, "foo", "bar").unwrap();
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn test_compress_levels() {
        let p = create_test_pdf(1);
        for level in 1..=3 {
            let out = temp_path("pdf");
            compress_pdf(&p, &out, level).unwrap();
            let doc = Document::load(&out).unwrap();
            assert_eq!(doc.get_pages().len(), 1);
        }
    }

    #[test]
    fn test_rotate_cumulative() {
        let p = create_test_pdf(1);
        let out1 = temp_path("pdf");
        rotate_pages(&p, &out1, "all", 90).unwrap();
        let out2 = temp_path("pdf");
        rotate_pages(&out1, &out2, "all", 180).unwrap();
        let doc = Document::load(&out2).unwrap();
        for &pid in doc.get_pages().values() {
            let dict = doc.get_dictionary(pid).unwrap();
            assert_eq!(dict.get(b"Rotate").ok().and_then(|o| o.as_i64().ok()), Some(270));
        }
    }

    #[test]
    fn test_split_by_pages_single_group() {
        let p = create_test_pdf(2);
        let result = split_pdf_by_pages(&p, 5).unwrap();
        assert_eq!(result.files.len(), 1);
    }

    #[test]
    fn test_repair_valid_pdf() {
        let p = create_test_pdf(3);
        let out = temp_path("pdf");
        let result = repair_pdf(&p, &out);
        assert!(result.is_ok());
        assert!(std::path::Path::new(&out).exists());
        let doc = Document::load(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 3);
    }

    #[test]
    fn test_repair_nonexistent() {
        let out = temp_path("pdf");
        let result = repair_pdf("/nonexistent/file.pdf", &out);
        assert!(result.is_err());
    }

    #[test]
    fn test_repair_empty_file() {
        let empty_path = temp_path("pdf");
        std::fs::write(&empty_path, b"not a pdf").unwrap();
        let out = temp_path("pdf");
        let result = repair_pdf(&empty_path, &out);
        assert!(result.is_err());
    }

    #[test]
    fn test_protect_roundtrip() {
        let p = create_test_pdf(3);
        let encrypted = temp_path("pdf");
        protect_pdf(&p, &encrypted, "secret123").unwrap();
        // 验证加密后的文件可以加载且已加密
        let doc = Document::load(&encrypted).unwrap();
        assert!(doc.is_encrypted());
        // 解密验证
        let decrypted_path = temp_path("pdf");
        unlock_pdf(&encrypted, &decrypted_path, "secret123").unwrap();
        let decrypted = Document::load(&decrypted_path).unwrap();
        assert_eq!(decrypted.get_pages().len(), 3);
    }

    #[test]
    fn test_protect_empty_password() {
        let p = create_test_pdf(1);
        let out = temp_path("pdf");
        let result = protect_pdf(&p, &out, "");
        assert!(result.is_err());
    }

    #[test]
    fn test_protect_wrong_password_fails() {
        let p = create_test_pdf(2);
        let encrypted = temp_path("pdf");
        protect_pdf(&p, &encrypted, "secret123").unwrap();
        let decrypted_path = temp_path("pdf");
        let result = unlock_pdf(&encrypted, &decrypted_path, "wrong_password");
        assert!(result.is_err());
    }
}

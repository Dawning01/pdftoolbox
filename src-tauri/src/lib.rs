mod commands;
mod pdf_ops;

#[allow(unused_imports)]
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            #[cfg(debug_assertions)]
            {
                if let Some(window) = app.get_webview_window("main") {
                    window.open_devtools();
                }
            }

            // 初始化内置 LibreOffice 便携版路径
            if let Ok(resource_dir) = app.path().resource_dir() {
                let soffice_path = resource_dir.join("libreoffice/program/soffice.exe");
                if soffice_path.exists() {
                    pdf_ops::set_soffice_path(soffice_path.to_string_lossy().to_string());
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::merge_pdfs,
            commands::split_pdf_pages,
            commands::split_pdf_ranges,
            commands::compress_pdf,
            commands::rotate_pages,
            commands::delete_pages,
            commands::extract_pages,
            commands::reorder_pages,
            commands::add_watermark,
            commands::add_page_numbers,
            commands::pdf_to_text,
            commands::images_to_pdf,
            commands::pdf_to_images,
            commands::get_pdf_info,
            commands::set_pdf_info,
            commands::crop_pdf,
            commands::resize_pdf,
            commands::flatten_pdf,
            commands::protect_pdf,
            commands::unlock_pdf,
            commands::heic_to_jpg,
            commands::webp_to_jpg,
            commands::extract_images,
            commands::fill_pdf_form,
            commands::replace_text,
            commands::generate_qr,
            commands::read_pdf_bytes,
            commands::save_image_base64,
            commands::save_file_to,
            commands::open_file_location,
            commands::open_folder_and_select,
            commands::word_to_pdf,
            commands::ppt_to_pdf,
            commands::excel_to_pdf,
            commands::epub_to_pdf,
            commands::pdf_to_epub,
            commands::pdf_to_word,
            commands::pdf_to_ppt,
            commands::pdf_to_excel,
            commands::pdf_to_html,
            commands::pdf_to_pdfa,
            commands::overlay_pdf,
            commands::optimize_pdf,
            commands::repair_pdf,
            commands::add_bookmarks,
            commands::split_pages_half,
            commands::redact_pdf,
            commands::n_up_pdf,
            commands::add_annotations,
            commands::compare_pdfs,
            commands::markdown_to_pdf,
            commands::generate_password,
            commands::web_to_pdf,
            commands::sign_pdf,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

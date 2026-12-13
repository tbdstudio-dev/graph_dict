use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    File, FileSystemDirectoryHandle, FileSystemFileHandle, FileSystemGetFileOptions,
    FileSystemWritableFileStream,
};

async fn get_root_dir() -> Result<FileSystemDirectoryHandle, String> {
    let window = web_sys::window().ok_or("無法取得 window")?;
    let storage = window.navigator().storage();
    let dir_val = JsFuture::from(storage.get_directory())
        .await
        .map_err(|e| format!("開啟 OPFS 根目錄失敗: {:?}", e))?;
    dir_val
        .dyn_into::<FileSystemDirectoryHandle>()
        .map_err(|_| "轉換 FileSystemDirectoryHandle 失敗".to_string())
}

/// 將二進位資料整包非同步寫入瀏覽器 OPFS 私有檔案
pub async fn save_bytes(filename: &str, bytes: &[u8]) -> Result<(), String> {
    let root = get_root_dir().await?;
    let opts = FileSystemGetFileOptions::new();
    opts.set_create(true);

    let file_handle_val = JsFuture::from(root.get_file_handle_with_options(filename, &opts))
        .await
        .map_err(|e| format!("取得 OPFS 檔案控制代碼失敗: {:?}", e))?;
    let file_handle: FileSystemFileHandle = file_handle_val
        .dyn_into()
        .map_err(|_| "轉換 FileSystemFileHandle 失敗".to_string())?;

    let writable_val = JsFuture::from(file_handle.create_writable())
        .await
        .map_err(|e| format!("建立 OPFS 寫入串流失敗: {:?}", e))?;
    let writable: FileSystemWritableFileStream = writable_val
        .dyn_into()
        .map_err(|_| "轉換 FileSystemWritableFileStream 失敗".to_string())?;

    let array = Uint8Array::from(bytes);
    let write_promise = writable
        .write_with_buffer_source(&array)
        .map_err(|e| format!("寫入 OPFS 緩衝區失敗: {:?}", e))?;
    JsFuture::from(write_promise)
        .await
        .map_err(|e| format!("等待 OPFS 寫入完成失敗: {:?}", e))?;

    JsFuture::from(writable.close())
        .await
        .map_err(|e| format!("關閉 OPFS 串流失敗: {:?}", e))?;

    Ok(())
}

/// 從瀏覽器 OPFS 讀取檔案位元組（若檔案尚不存在則回傳 Ok(None)）
pub async fn load_bytes(filename: &str) -> Result<Option<Vec<u8>>, String> {
    let root = get_root_dir().await?;
    let Ok(file_handle_val) = JsFuture::from(root.get_file_handle(filename)).await else {
        return Ok(None); // 第一次開啟網頁，尚無存檔
    };
    let file_handle: FileSystemFileHandle = file_handle_val
        .dyn_into()
        .map_err(|_| "轉換 FileSystemFileHandle 失敗".to_string())?;

    let file_val = JsFuture::from(file_handle.get_file())
        .await
        .map_err(|e| format!("讀取 OPFS File 物件失敗: {:?}", e))?;
    let file: File = file_val
        .dyn_into()
        .map_err(|_| "轉換 File 失敗".to_string())?;

    let buf_val = JsFuture::from(file.array_buffer())
        .await
        .map_err(|e| format!("讀取 ArrayBuffer 失敗: {:?}", e))?;
    let array = Uint8Array::new(&buf_val);
    Ok(Some(array.to_vec()))
}

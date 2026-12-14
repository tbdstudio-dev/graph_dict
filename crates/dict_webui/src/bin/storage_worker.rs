use js_sys::{Array, ArrayBuffer, Uint8Array};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    File, FileSystemCreateWritableOptions, FileSystemDirectoryHandle, FileSystemFileHandle,
    FileSystemGetFileOptions, FileSystemWritableFileStream, MessageEvent, MessagePort,
    SharedWorkerGlobalScope,
};

const WAL_FILE: &str = "lexical_events.wal";

async fn open_wal_file(scope: &SharedWorkerGlobalScope) -> Result<FileSystemFileHandle, JsValue> {
    let storage = scope.navigator().storage();
    let root: FileSystemDirectoryHandle =
        JsFuture::from(storage.get_directory()).await?.dyn_into()?;

    let opts = FileSystemGetFileOptions::new();
    opts.set_create(true);
    let file_handle: FileSystemFileHandle =
        JsFuture::from(root.get_file_handle_with_options(WAL_FILE, &opts))
            .await?
            .dyn_into()?;
    Ok(file_handle)
}

async fn read_all_wal(file_handle: &FileSystemFileHandle) -> Uint8Array {
    let Ok(file_js) = JsFuture::from(file_handle.get_file()).await else {
        return Uint8Array::new_with_length(0);
    };
    let Ok(file) = file_js.dyn_into::<File>() else {
        return Uint8Array::new_with_length(0);
    };
    let Ok(buf_js) = JsFuture::from(file.array_buffer()).await else {
        return Uint8Array::new_with_length(0);
    };
    let Ok(ab) = buf_js.dyn_into::<ArrayBuffer>() else {
        return Uint8Array::new_with_length(0);
    };
    Uint8Array::new(&ab)
}

/// 將佇列中累積的單筆事件一次性 seek 到檔案尾端增量追加（零覆寫、高吞吐）
async fn flush_queue(
    file_handle: &FileSystemFileHandle,
    queue: &Rc<RefCell<VecDeque<Vec<u8>>>>,
) -> Result<(), JsValue> {
    let mut batch = Vec::new();
    while let Some(payload) = queue.borrow_mut().pop_front() {
        if payload.is_empty() {
            continue;
        }
        batch.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        batch.extend_from_slice(&payload);
    }
    if batch.is_empty() {
        return Ok(());
    }

    let file: File = JsFuture::from(file_handle.get_file()).await?.dyn_into()?;
    let end_offset = file.size();

    let w_opts = FileSystemCreateWritableOptions::new();
    w_opts.set_keep_existing_data(true);
    let stream: FileSystemWritableFileStream =
        JsFuture::from(file_handle.create_writable_with_options(&w_opts))
            .await?
            .dyn_into()?;

    JsFuture::from(stream.seek_with_f64(end_offset)?).await?;
    let js_arr = Uint8Array::from(&batch[..]);
    JsFuture::from(stream.write_with_buffer_source(&js_arr)?).await?;
    JsFuture::from(stream.close()).await?;
    Ok(())
}

fn schedule_flush(
    file_cell: Rc<RefCell<Option<FileSystemFileHandle>>>,
    queue: Rc<RefCell<VecDeque<Vec<u8>>>>,
    is_writing: Rc<RefCell<bool>>,
) {
    if *is_writing.borrow() || queue.borrow().is_empty() {
        return;
    }
    let Some(fh) = file_cell.borrow().clone() else {
        return;
    };

    *is_writing.borrow_mut() = true;
    spawn_local(async move {
        while !queue.borrow().is_empty() {
            if let Err(err) = flush_queue(&fh, &queue).await {
                web_sys::console::error_1(&format!("SharedWorker WAL 寫入失敗: {:?}", err).into());
                break;
            }
        }
        *is_writing.borrow_mut() = false;
    });
}

fn main() {
    console_error_panic_hook::set_once();
    let scope: SharedWorkerGlobalScope = js_sys::global().unchecked_into();

    let file_cell: Rc<RefCell<Option<FileSystemFileHandle>>> = Rc::new(RefCell::new(None));
    let queue: Rc<RefCell<VecDeque<Vec<u8>>>> = Rc::new(RefCell::new(VecDeque::new()));
    let is_writing: Rc<RefCell<bool>> = Rc::new(RefCell::new(false));
    let ports: Rc<RefCell<Vec<MessagePort>>> = Rc::new(RefCell::new(Vec::new()));

    // 1. 同步階段註冊 onconnect 接收多分頁連線
    let file_conn = file_cell.clone();
    let queue_conn = queue.clone();
    let writing_conn = is_writing.clone();
    let ports_conn = ports.clone();

    let onconnect = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
        let port: MessagePort = Array::from(&ev.ports()).get(0).unchecked_into();
        port.start();
        ports_conn.borrow_mut().push(port.clone());

        if let Some(fh) = file_conn.borrow().clone() {
            let p_clone = port.clone();
            spawn_local(async move {
                let wal = read_all_wal(&fh).await;
                let _ = p_clone.post_message(&wal);
            });
        }

        let file_msg = file_conn.clone();
        let queue_msg = queue_conn.clone();
        let writing_msg = writing_conn.clone();
        let ports_msg = ports_conn.clone();
        let sender_port = port.clone();

        let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |msg_ev: MessageEvent| {
            if let Ok(arr) = msg_ev.data().dyn_into::<Uint8Array>() {
                let payload = arr.to_vec();
                if payload.is_empty() {
                    return;
                }

                queue_msg.borrow_mut().push_back(payload);
                schedule_flush(file_msg.clone(), queue_msg.clone(), writing_msg.clone());

                // 廣播給其他分頁實現即時同步
                for p in ports_msg.borrow().iter() {
                    if p != &sender_port {
                        let _ = p.post_message(&arr);
                    }
                }
            }
        });

        port.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
        onmessage.forget();
    });

    scope.set_onconnect(Some(onconnect.as_ref().unchecked_ref()));
    onconnect.forget();

    // 2. 初始化開啟 OPFS FileSystemFileHandle
    let scope_async = scope.clone();
    spawn_local(async move {
        let fh = match open_wal_file(&scope_async).await {
            Ok(fh) => fh,
            Err(err) => {
                web_sys::console::error_1(
                    &format!("SharedWorker 開啟 OPFS 失敗: {:?}", err).into(),
                );
                return;
            }
        };

        *file_cell.borrow_mut() = Some(fh.clone());
        schedule_flush(file_cell.clone(), queue.clone(), is_writing.clone());

        let init_wal = read_all_wal(&fh).await;
        for p in ports.borrow().iter() {
            let _ = p.post_message(&init_wal);
        }

        web_sys::console::log_1(&"✅ Shared Storage Worker 已就緒（多分頁增量 WAL 模式）".into());
    });
}

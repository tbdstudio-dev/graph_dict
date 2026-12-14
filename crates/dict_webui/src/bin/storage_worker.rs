#[path = "../memory_db.rs"]
mod memory_db;
#[path = "../models.rs"]
mod models;

use memory_db::{WorkerCommand, WorkerResponse};
use minigraf::browser::BrowserDb;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{DedicatedWorkerGlobalScope, FileSystemDirectoryHandle, MessageEvent};

type DbCell = Rc<RefCell<Option<Rc<BrowserDb>>>>;
type PendingQueue = Rc<RefCell<VecDeque<WorkerCommand>>>;

fn send_response(scope: &DedicatedWorkerGlobalScope, resp: &WorkerResponse) {
    if let Ok(json) = serde_json::to_string(resp) {
        let _ = scope.post_message(&JsValue::from_str(&json));
    }
}

async fn delete_opfs_graph_files(scope: &DedicatedWorkerGlobalScope) -> Result<(), String> {
    let storage = scope.navigator().storage();
    let root_js = JsFuture::from(storage.get_directory())
        .await
        .map_err(|e| format!("取得 OPFS 根目錄失敗: {:?}", e))?;
    let root: FileSystemDirectoryHandle = root_js
        .dyn_into()
        .map_err(|_| "轉換 FileSystemDirectoryHandle 失敗".to_string())?;

    let _ = JsFuture::from(root.remove_entry("lexical_memory.graph")).await;
    let _ = JsFuture::from(root.remove_entry("lexical_memory.graph.wal")).await;
    Ok(())
}

fn main() {
    console_error_panic_hook::set_once();
    let scope: DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();

    let pending_cmds: PendingQueue = Rc::new(RefCell::new(VecDeque::new()));
    let db_cell: DbCell = Rc::new(RefCell::new(None));

    let scope_msg = scope.clone();
    let pending_msg = pending_cmds.clone();
    let db_msg = db_cell.clone();

    let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
        let Some(raw_str) = ev.data().as_string() else {
            return;
        };
        let Ok(cmd) = serde_json::from_str::<WorkerCommand>(&raw_str) else {
            return;
        };

        // 只有 Reset 允許在 db_cell 為 None 或 Some 時直接進入 execute_command 執行重置
        if matches!(cmd, WorkerCommand::Reset) || db_msg.borrow().is_some() {
            execute_command(&scope_msg, db_msg.clone(), pending_msg.clone(), cmd);
        } else {
            pending_msg.borrow_mut().push_back(cmd);
        }
    });
    scope.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    onmessage.forget();

    let scope_init = scope.clone();
    let pending_init = pending_cmds.clone();
    let db_init = db_cell.clone();

    spawn_local(async move {
        match BrowserDb::open_opfs("lexical_memory".into()).await {
            Ok(db) => {
                let db = Rc::new(db);
                web_sys::console::log_1(
                    &"✅ Minigraf 原生 OPFS 資料庫已就緒（lexical_memory.graph）".into(),
                );
                send_response(&scope_init, &WorkerResponse::Ready);

                while let Some(cmd) = pending_init.borrow_mut().pop_front() {
                    execute_command(&scope_init, db_init.clone(), pending_init.clone(), cmd);
                }
                *db_init.borrow_mut() = Some(db);
            }
            Err(err) => {
                let msg = format!("{:?}", err);
                web_sys::console::error_1(&format!("❌ Minigraf open_opfs 失敗: {}", msg).into());
                send_response(&scope_init, &WorkerResponse::OpenError { message: msg });
            }
        }
    });
}

fn execute_command(
    scope: &DedicatedWorkerGlobalScope,
    db_cell: DbCell,
    pending_cmds: PendingQueue,
    cmd: WorkerCommand,
) {
    let scope = scope.clone();
    spawn_local(async move {
        match cmd {
            WorkerCommand::Transact { datalog } => {
                let Some(db) = db_cell.borrow().as_ref().cloned() else {
                    pending_cmds
                        .borrow_mut()
                        .push_back(WorkerCommand::Transact { datalog });
                    return;
                };
                match db.execute(datalog.clone()).await {
                    Ok(_) => {
                        web_sys::console::log_1(
                            &format!("💾 Minigraf OPFS 寫入成功: {}", datalog).into(),
                        );
                    }
                    Err(err) => {
                        let msg = format!("{}\n{:?}", datalog, err);
                        web_sys::console::error_1(&format!("❌ Minigraf 寫入錯誤: {}", msg).into());
                        send_response(&scope, &WorkerResponse::ExecError { message: msg });
                    }
                }
            }
            WorkerCommand::Query {
                request_id,
                datalog,
            } => {
                let Some(db) = db_cell.borrow().as_ref().cloned() else {
                    pending_cmds.borrow_mut().push_back(WorkerCommand::Query {
                        request_id,
                        datalog,
                    });
                    return;
                };
                match db.execute(datalog).await {
                    Ok(json) => {
                        web_sys::console::log_1(
                            &format!("🔍 Minigraf 查詢回傳 (id={}): {}", request_id, json).into(),
                        );
                        send_response(&scope, &WorkerResponse::QueryResult { request_id, json });
                    }
                    Err(err) => {
                        let msg = format!("{:?}", err);
                        web_sys::console::error_1(&format!("❌ Minigraf 查詢錯誤: {}", msg).into());
                        send_response(&scope, &WorkerResponse::ExecError { message: msg });
                    }
                }
            }
            WorkerCommand::Reset => {
                // 1. 取出並釋放現有的 BrowserDb，解除 OPFS 檔案鎖定
                let old_db = db_cell.borrow_mut().take();
                drop(old_db);

                // 2. 刪除 OPFS 根目錄下的 lexical_memory.graph 檔案
                if let Err(message) = delete_opfs_graph_files(&scope).await {
                    web_sys::console::error_1(
                        &format!("❌ 刪除 OPFS 圖譜失敗: {}", message).into(),
                    );
                    send_response(&scope, &WorkerResponse::ExecError { message });
                    return;
                }

                // 3. 重新建立全新的空白資料庫，並消化重置期間排隊的指令
                match BrowserDb::open_opfs("lexical_memory".into()).await {
                    Ok(new_db) => {
                        let new_db = Rc::new(new_db);
                        web_sys::console::log_1(
                            &"🗑️ Minigraf OPFS 圖譜已重置（lexical_memory.graph）".into(),
                        );
                        send_response(&scope, &WorkerResponse::ResetDone);

                        *db_cell.borrow_mut() = Some(new_db);
                        while let Some(queued_cmd) = pending_cmds.borrow_mut().pop_front() {
                            execute_command(
                                &scope,
                                db_cell.clone(),
                                pending_cmds.clone(),
                                queued_cmd,
                            );
                        }
                    }
                    Err(err) => {
                        let message = format!("重置後開啟 OPFS 失敗: {:?}", err);
                        web_sys::console::error_1(&format!("❌ {}", message).into());
                        send_response(&scope, &WorkerResponse::OpenError { message });
                    }
                }
            }
        }
    });
}

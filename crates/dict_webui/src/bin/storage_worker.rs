#[path = "../local_db/protocol.rs"]
mod protocol;

use minigraf::browser::BrowserDb;
use protocol::{WorkerCommand, WorkerResponse};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    BroadcastChannel, DedicatedWorkerGlobalScope, FileSystemDirectoryHandle, MessageEvent,
};

const SYNC_CHANNEL_NAME: &str = "lexical-graph-sync";

type DbCell = Rc<RefCell<Option<Rc<BrowserDb>>>>;
type PendingQueue = Rc<RefCell<VecDeque<(Option<String>, WorkerCommand)>>>;
type SyncChannel = Option<Rc<BroadcastChannel>>;
type FollowerFlag = Rc<Cell<bool>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
enum SyncEnvelope {
    FollowerHello { from: String },
    LeaderReady,
    ResetDone { origin: Option<String> },
    DataChanged { origin: Option<String> },
    Request { from: String, cmd: WorkerCommand },
    Response { to: String, resp: WorkerResponse },
}

fn is_opfs_lock_error(msg: &str) -> bool {
    let lower = msg.to_lowercase();
    lower.contains("nomodificationallowed")
        || lower.contains("access handle")
        || lower.contains("another open")
        || lower.contains("locked")
        || lower.contains("in use")
        || lower.contains("already open")
        || lower.contains("busy")
}

fn make_worker_id() -> String {
    let bits = (js_sys::Math::random() * (u64::MAX as f64)) as u64;
    format!("w-{bits:016x}")
}

fn send_response(scope: &DedicatedWorkerGlobalScope, resp: &WorkerResponse) {
    if let Ok(json) = serde_json::to_string(resp) {
        let _ = scope.post_message(&JsValue::from_str(&json));
    }
}

fn send_envelope(channel: &SyncChannel, env: &SyncEnvelope) {
    let Some(ch) = channel else { return };
    let Ok(json) = serde_json::to_string(env) else {
        return;
    };
    if let Err(err) = ch.post_message(&JsValue::from_str(&json)) {
        web_sys::console::error_1(&format!("❌ 送出跨分頁廣播失敗: {:?}", err).into());
    } else {
        web_sys::console::log_1(&format!("📣 已送出廣播: {}", json).into());
    }
}

fn init_sync_channel(
    scope: DedicatedWorkerGlobalScope,
    worker_id: String,
    db_cell: DbCell,
    pending_cmds: PendingQueue,
    is_follower: FollowerFlag,
) -> SyncChannel {
    let channel = match BroadcastChannel::new(SYNC_CHANNEL_NAME) {
        Ok(ch) => Rc::new(ch),
        Err(err) => {
            web_sys::console::error_1(&format!("❌ 建立 BroadcastChannel 失敗: {:?}", err).into());
            return None;
        }
    };

    let ch_in = channel.clone();
    let on_broadcast = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
        let Some(raw) = ev.data().as_string() else {
            return;
        };
        let Ok(env) = serde_json::from_str::<SyncEnvelope>(&raw) else {
            return;
        };
        web_sys::console::log_1(&format!("📡 收到廣播: {}", raw).into());

        match env {
            SyncEnvelope::FollowerHello { .. } => {
                if db_cell.borrow().is_some() {
                    send_envelope(&Some(ch_in.clone()), &SyncEnvelope::LeaderReady);
                }
            }
            SyncEnvelope::LeaderReady => {
                if is_follower.get() {
                    send_response(&scope, &WorkerResponse::Ready);
                }
            }
            SyncEnvelope::Request { from, cmd } => {
                if !is_follower.get() {
                    execute_command(
                        &scope,
                        db_cell.clone(),
                        pending_cmds.clone(),
                        Some(ch_in.clone()),
                        Some(from),
                        cmd,
                    );
                }
            }
            SyncEnvelope::Response { to, resp } => {
                if to == worker_id {
                    send_response(&scope, &resp);
                }
            }
            SyncEnvelope::ResetDone { origin } => {
                if origin.as_deref() != Some(worker_id.as_str()) {
                    send_response(&scope, &WorkerResponse::ResetDone);
                }
            }
            SyncEnvelope::DataChanged { origin } => {
                // 通知其他分頁主執行緒重新向 Leader 查詢最新切片
                if origin.as_deref() != Some(worker_id.as_str()) {
                    send_response(&scope, &WorkerResponse::DataChanged);
                }
            }
        }
    });
    channel.set_onmessage(Some(on_broadcast.as_ref().unchecked_ref()));
    on_broadcast.forget();

    Some(channel)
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

    Ok(())
}

fn dispatch_or_forward(
    scope: &DedicatedWorkerGlobalScope,
    worker_id: &str,
    db_cell: &DbCell,
    pending_cmds: &PendingQueue,
    sync_channel: &SyncChannel,
    is_follower: &FollowerFlag,
    cmd: WorkerCommand,
) {
    if is_follower.get() {
        send_envelope(
            sync_channel,
            &SyncEnvelope::Request {
                from: worker_id.to_string(),
                cmd,
            },
        );
    } else if matches!(cmd, WorkerCommand::Reset) || db_cell.borrow().is_some() {
        execute_command(
            scope,
            db_cell.clone(),
            pending_cmds.clone(),
            sync_channel.clone(),
            None,
            cmd,
        );
    } else {
        pending_cmds.borrow_mut().push_back((None, cmd));
    }
}

fn main() {
    console_error_panic_hook::set_once();
    let scope: DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();
    let worker_id = make_worker_id();

    let pending_cmds: PendingQueue = Rc::new(RefCell::new(VecDeque::new()));
    let db_cell: DbCell = Rc::new(RefCell::new(None));
    let is_follower: FollowerFlag = Rc::new(Cell::new(false));
    let sync_channel: SyncChannel = init_sync_channel(
        scope.clone(),
        worker_id.clone(),
        db_cell.clone(),
        pending_cmds.clone(),
        is_follower.clone(),
    );

    let scope_msg = scope.clone();
    let pending_msg = pending_cmds.clone();
    let db_msg = db_cell.clone();
    let ch_msg = sync_channel.clone();
    let follower_msg = is_follower.clone();
    let id_msg = worker_id.clone();

    let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
        let Some(raw_str) = ev.data().as_string() else {
            return;
        };
        let Ok(cmd) = serde_json::from_str::<WorkerCommand>(&raw_str) else {
            return;
        };
        dispatch_or_forward(
            &scope_msg,
            &id_msg,
            &db_msg,
            &pending_msg,
            &ch_msg,
            &follower_msg,
            cmd,
        );
    });
    scope.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    onmessage.forget();

    let scope_init = scope.clone();
    let pending_init = pending_cmds.clone();
    let db_init = db_cell.clone();
    let ch_init = sync_channel.clone();
    let follower_init = is_follower.clone();
    let id_init = worker_id;

    spawn_local(async move {
        match BrowserDb::open_opfs("lexical_memory".into()).await {
            Ok(db) => {
                let db = Rc::new(db);
                web_sys::console::log_1(&"✅ Minigraf 原生 OPFS 資料庫已就緒（Leader）".into());
                *db_init.borrow_mut() = Some(db);
                send_response(&scope_init, &WorkerResponse::Ready);
                send_envelope(&ch_init, &SyncEnvelope::LeaderReady);

                while let Some((queued_reply_to, cmd)) = pending_init.borrow_mut().pop_front() {
                    execute_command(
                        &scope_init,
                        db_init.clone(),
                        pending_init.clone(),
                        ch_init.clone(),
                        queued_reply_to,
                        cmd,
                    );
                }
            }
            Err(err) => {
                let msg = format!("{:?}", err);
                if is_opfs_lock_error(&msg) {
                    web_sys::console::warn_1(
                        &format!(
                            "⚠️ 無法獨佔開啟 OPFS，切換為 Follower 透過廣播轉發: {}",
                            msg
                        )
                        .into(),
                    );
                    follower_init.set(true);
                    send_envelope(
                        &ch_init,
                        &SyncEnvelope::FollowerHello {
                            from: id_init.clone(),
                        },
                    );

                    // 把開機期間排隊的指令改由廣播送給 Leader
                    while let Some((_, cmd)) = pending_init.borrow_mut().pop_front() {
                        send_envelope(
                            &ch_init,
                            &SyncEnvelope::Request {
                                from: id_init.clone(),
                                cmd,
                            },
                        );
                    }
                } else {
                    let message = format!("開啟 OPFS 失敗: {}", msg);
                    web_sys::console::error_1(&format!("❌ {}", message).into());
                    send_response(&scope_init, &WorkerResponse::OpenError { message });
                    pending_init.borrow_mut().clear();
                }
            }
        }
    });
}

fn reply(
    scope: &DedicatedWorkerGlobalScope,
    sync_channel: &SyncChannel,
    reply_to: Option<&str>,
    resp: WorkerResponse,
) {
    if let Some(target) = reply_to {
        send_envelope(
            sync_channel,
            &SyncEnvelope::Response {
                to: target.to_string(),
                resp,
            },
        );
    } else {
        send_response(scope, &resp);
    }
}

fn execute_command(
    scope: &DedicatedWorkerGlobalScope,
    db_cell: DbCell,
    pending_cmds: PendingQueue,
    sync_channel: SyncChannel,
    reply_to: Option<String>,
    cmd: WorkerCommand,
) {
    let scope = scope.clone();
    spawn_local(async move {
        let target = reply_to.as_deref();
        match cmd {
            WorkerCommand::Transact { commands } => {
                let Some(db) = db_cell.borrow().as_ref().cloned() else {
                    pending_cmds
                        .borrow_mut()
                        .push_back((reply_to, WorkerCommand::Transact { commands }));
                    return;
                };
                for datalog in commands {
                    match db.execute(datalog.clone()).await {
                        Ok(_) => {
                            web_sys::console::log_1(
                                &format!("💾 Minigraf OPFS 寫入成功: {}", datalog).into(),
                            );
                        }
                        Err(err) => {
                            let msg = format!("{:?}", err);
                            web_sys::console::error_1(
                                &format!("❌ Minigraf 寫入錯誤 ({}): {}", datalog, msg).into(),
                            );
                            reply(
                                &scope,
                                &sync_channel,
                                target,
                                WorkerResponse::ExecError {
                                    request_id: None,
                                    message: msg,
                                },
                            );
                            return;
                        }
                    }
                }
                send_envelope(
                    &sync_channel,
                    &SyncEnvelope::DataChanged {
                        origin: reply_to.clone(),
                    },
                );
                // 若這筆寫入是 Follower 轉發來的，Leader 自己的主執行緒也要重撈
                if target.is_some() {
                    send_response(&scope, &WorkerResponse::DataChanged);
                }
            }
            WorkerCommand::Query {
                request_id,
                datalog,
            } => {
                let Some(db) = db_cell.borrow().as_ref().cloned() else {
                    pending_cmds.borrow_mut().push_back((
                        reply_to,
                        WorkerCommand::Query {
                            request_id,
                            datalog,
                        },
                    ));
                    return;
                };
                match db.execute(datalog).await {
                    Ok(json) => {
                        web_sys::console::log_1(
                            &format!("🔍 Minigraf 查詢回傳 (id={}): {}", request_id, json).into(),
                        );
                        reply(
                            &scope,
                            &sync_channel,
                            target,
                            WorkerResponse::QueryResult { request_id, json },
                        );
                    }
                    Err(err) => {
                        let msg = format!("{:?}", err);
                        web_sys::console::error_1(&format!("❌ Minigraf 查詢錯誤: {}", msg).into());
                        reply(
                            &scope,
                            &sync_channel,
                            target,
                            WorkerResponse::ExecError {
                                request_id: Some(request_id),
                                message: msg,
                            },
                        );
                    }
                }
            }
            WorkerCommand::Reset => {
                let old_db = db_cell.borrow_mut().take();
                drop(old_db);
                if let Err(message) = delete_opfs_graph_files(&scope).await {
                    web_sys::console::error_1(
                        &format!("❌ 刪除 OPFS 圖譜失敗: {}", message).into(),
                    );
                    reply(
                        &scope,
                        &sync_channel,
                        target,
                        WorkerResponse::ExecError {
                            request_id: None,
                            message,
                        },
                    );
                    return;
                }
                match BrowserDb::open_opfs("lexical_memory".into()).await {
                    Ok(new_db) => {
                        let new_db = Rc::new(new_db);
                        web_sys::console::log_1(
                            &"🗑️ Minigraf OPFS 圖譜已重置（lexical_memory.graph）".into(),
                        );
                        *db_cell.borrow_mut() = Some(new_db);
                        reply(&scope, &sync_channel, target, WorkerResponse::ResetDone);
                        if target.is_some() {
                            send_response(&scope, &WorkerResponse::ResetDone);
                        }
                        send_envelope(
                            &sync_channel,
                            &SyncEnvelope::ResetDone {
                                origin: reply_to.clone(),
                            },
                        );
                        while let Some((queued_reply_to, queued_cmd)) =
                            pending_cmds.borrow_mut().pop_front()
                        {
                            execute_command(
                                &scope,
                                db_cell.clone(),
                                pending_cmds.clone(),
                                sync_channel.clone(),
                                queued_reply_to,
                                queued_cmd,
                            );
                        }
                    }
                    Err(err) => {
                        let message = format!("重置後開啟 OPFS 失敗: {:?}", err);
                        web_sys::console::error_1(&format!("❌ {}", message).into());
                        reply(
                            &scope,
                            &sync_channel,
                            target,
                            WorkerResponse::OpenError { message },
                        );
                    }
                }
            }
        }
    });
}

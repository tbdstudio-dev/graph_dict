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
use wasm_bindgen_futures::spawn_local;
use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

fn send_response(scope: &DedicatedWorkerGlobalScope, resp: &WorkerResponse) {
    if let Ok(json) = serde_json::to_string(resp) {
        let _ = scope.post_message(&JsValue::from_str(&json));
    }
}

fn main() {
    console_error_panic_hook::set_once();
    let scope: DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();

    let pending_cmds: Rc<RefCell<VecDeque<WorkerCommand>>> = Rc::new(RefCell::new(VecDeque::new()));
    let db_cell: Rc<RefCell<Option<Rc<BrowserDb>>>> = Rc::new(RefCell::new(None));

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

        if let Some(db) = db_msg.borrow().as_ref().cloned() {
            execute_command(&scope_msg, db, cmd);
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
                    execute_command(&scope_init, db.clone(), cmd);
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

fn execute_command(scope: &DedicatedWorkerGlobalScope, db: Rc<BrowserDb>, cmd: WorkerCommand) {
    let scope = scope.clone();
    spawn_local(async move {
        match cmd {
            WorkerCommand::Transact { datalog } => match db.execute(datalog.clone()).await {
                Ok(_) => {
                    web_sys::console::log_1(
                        &format!("💾 Minigraf OPFS 寫入成功: {}", datalog).into(),
                    );
                }
                Err(err) => {
                    let msg = format!("{:?}", err);
                    web_sys::console::error_1(&format!("❌ Minigraf 寫入錯誤: {}", msg).into());
                    send_response(&scope, &WorkerResponse::ExecError { message: msg });
                }
            },
            WorkerCommand::Query {
                request_id,
                datalog,
            } => match db.execute(datalog).await {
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
            },
        }
    });
}

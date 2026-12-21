use super::protocol::{WorkerCommand, WorkerResponse};
use gpui::{App, Context, Entity, EventEmitter};
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context as TaskContext, Poll, Waker};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{MessageEvent, Worker};

/// 資料庫生命週期事件（可供各子視圖透過 cx.subscribe 監聽）
#[derive(Debug, Clone)]
pub enum DbEvent {
    /// Worker 初次開啟 OPFS 就緒（或 Follower 偵測到 Leader 就緒）
    Ready,
    /// 其他分頁完成寫入，各視圖可按需重新撈取資料
    DataChanged,
    /// 資料庫已完成重置，各視圖應清空本機快取並重新撈取
    ResetDone,
    /// 底層 OPFS 開啟或執行發生錯誤
    Error(String),
}

type PendingCallback = Box<dyn FnOnce(Result<String, String>)>;
type PendingMap = Rc<RefCell<HashMap<u64, PendingCallback>>>;

/// 封裝 Web Worker 通訊與 request_id 派發的非同步客戶端
pub struct LocalDbClient {
    worker: Option<Worker>,
    next_request_id: RefCell<u64>,
    pending: PendingMap,
    is_ready: bool,
    last_error: Option<String>,
}

impl EventEmitter<DbEvent> for LocalDbClient {}

impl LocalDbClient {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let pending: PendingMap = Rc::new(RefCell::new(HashMap::new()));

        let worker = match Worker::new("./worker_boot.js") {
            Ok(w) => {
                let weak_self = cx.weak_entity();
                let pending_msg = pending.clone();
                let mut app_cx = cx.to_async();

                let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
                    let Some(raw) = ev.data().as_string() else {
                        return;
                    };
                    let Ok(resp) = serde_json::from_str::<WorkerResponse>(&raw) else {
                        return;
                    };

                    match resp {
                        WorkerResponse::Ready => {
                            let _ = weak_self.update(&mut app_cx, |this, cx| {
                                this.is_ready = true;
                                this.last_error = None;
                                cx.emit(DbEvent::Ready);
                                cx.notify();
                            });
                        }
                        WorkerResponse::DataChanged => {
                            let _ = weak_self.update(&mut app_cx, |this, cx| {
                                this.is_ready = true;
                                cx.emit(DbEvent::DataChanged);
                                cx.notify();
                            });
                        }
                        WorkerResponse::ResetDone => {
                            let _ = weak_self.update(&mut app_cx, |this, cx| {
                                this.is_ready = true;
                                this.last_error = None;
                                cx.emit(DbEvent::ResetDone);
                                cx.notify();
                            });
                        }
                        WorkerResponse::QueryResult { request_id, json } => {
                            if let Some(cb) = pending_msg.borrow_mut().remove(&request_id) {
                                cb(Ok(json));
                            }
                        }
                        WorkerResponse::ExecError {
                            request_id,
                            message,
                        } => {
                            if let Some(req_id) = request_id {
                                if let Some(cb) = pending_msg.borrow_mut().remove(&req_id) {
                                    cb(Err(message));
                                }
                            } else {
                                let _ = weak_self.update(&mut app_cx, |this, cx| {
                                    this.last_error = Some(message.clone());
                                    cx.emit(DbEvent::Error(message));
                                    cx.notify();
                                });
                            }
                        }
                        WorkerResponse::OpenError { message } => {
                            // 資料庫開啟失敗時，一併喚醒所有等待中的查詢避免永久懸掛
                            let callbacks: Vec<PendingCallback> =
                                pending_msg.borrow_mut().drain().map(|(_, cb)| cb).collect();
                            for cb in callbacks {
                                cb(Err(message.clone()));
                            }
                            let _ = weak_self.update(&mut app_cx, |this, cx| {
                                this.last_error = Some(message.clone());
                                cx.emit(DbEvent::Error(message));
                                cx.notify();
                            });
                        }
                    }
                });

                w.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
                onmessage.forget();
                Some(w)
            }
            Err(err) => {
                let msg = format!("無法建立 storage_worker: {:?}", err);
                web_sys::console::error_1(&msg.clone().into());
                cx.emit(DbEvent::Error(msg));
                None
            }
        };

        Self {
            worker,
            next_request_id: RefCell::new(100),
            pending,
            is_ready: false,
            last_error: None,
        }
    }

    pub fn is_ready(&self) -> bool {
        self.is_ready
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// 發送寫入（Transact）或重置（Reset）指令
    pub fn send(&self, cmd: WorkerCommand) {
        let Some(worker) = &self.worker else { return };
        if let Ok(json) = serde_json::to_string(&cmd) {
            let _ = worker.post_message(&JsValue::from_str(&json));
        }
    }

    /// 發送 Datalog 查詢並回傳可直接 `.await` 的 Future
    pub fn query(&self, datalog: impl Into<String>) -> QueryFuture {
        let state = Rc::new(RefCell::new(QuerySlot {
            result: None,
            waker: None,
        }));

        let Some(worker) = &self.worker else {
            state.borrow_mut().result = Some(Err("storage_worker 尚未初始化".to_string()));
            return QueryFuture { state };
        };

        let req_id = {
            let mut id = self.next_request_id.borrow_mut();
            let curr = *id;
            *id += 1;
            curr
        };

        let slot_cb = state.clone();
        self.pending.borrow_mut().insert(
            req_id,
            Box::new(move |res| {
                let mut slot = slot_cb.borrow_mut();
                slot.result = Some(res);
                if let Some(waker) = slot.waker.take() {
                    waker.wake();
                }
            }),
        );

        let cmd = WorkerCommand::Query {
            request_id: req_id,
            datalog: datalog.into(),
        };
        if let Ok(json) = serde_json::to_string(&cmd) {
            if let Err(err) = worker.post_message(&JsValue::from_str(&json)) {
                self.pending.borrow_mut().remove(&req_id);
                state.borrow_mut().result = Some(Err(format!("post_message 失敗: {:?}", err)));
            }
        } else {
            self.pending.borrow_mut().remove(&req_id);
            state.borrow_mut().result = Some(Err("序列化 Query 指令失敗".to_string()));
        }

        QueryFuture { state }
    }
}

struct QuerySlot {
    result: Option<Result<String, String>>,
    waker: Option<Waker>,
}

pub struct QueryFuture {
    state: Rc<RefCell<QuerySlot>>,
}

impl Future for QueryFuture {
    type Output = Result<String, String>;

    fn poll(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<Self::Output> {
        let mut slot = self.state.borrow_mut();
        if let Some(res) = slot.result.take() {
            Poll::Ready(res)
        } else {
            slot.waker = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}

/// 方便從 App Context 取得共用的 LocalDbClient
pub fn query_client(
    client: &Entity<LocalDbClient>,
    datalog: impl Into<String>,
    cx: &App,
) -> QueryFuture {
    client.read(cx).query(datalog)
}

const base = new URL(".", self.location.href).href;
importScripts(base + "storage_worker.js");

const earlyMessages = [];
self.onmessage = (ev) => {
    earlyMessages.push(ev);
};

wasm_bindgen({ module_or_path: base + "storage_worker_bg.wasm" }).then(() => {
    while (earlyMessages.length > 0) {
        const ev = earlyMessages.shift();
        if (typeof self.onmessage === "function") {
            self.onmessage(ev);
        }
    }
});

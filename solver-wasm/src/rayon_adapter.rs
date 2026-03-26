// wasm-bindgen-rayon 1.3.0 calls build_global() which sets rayon's global
// thread pool to the WASM worker pool. All rayon par_iter / par_for calls
// inside solver-core automatically use it after initThreadPool resolves.
pub use wasm_bindgen_rayon::init_thread_pool as initThreadPool;

pub fn install<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    f()
}

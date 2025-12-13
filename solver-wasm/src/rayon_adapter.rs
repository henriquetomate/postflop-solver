use rayon::{ThreadPool, ThreadPoolBuilder};
use std::sync::OnceLock;

static THREAD_POOL: OnceLock<ThreadPool> = OnceLock::new();

pub fn init(num_threads: usize) {
    // get_or_init é thread-safe e evita o uso de `static mut` e `Once`
    let _ = THREAD_POOL.get_or_init(|| {
        ThreadPoolBuilder::new()
            .num_threads(num_threads)
            .build()
            .expect("Failed to create thread pool")
    });
}

pub fn install<R>(op: impl FnOnce() -> R + Send) -> R
where
    R: Send,
{
    if let Some(pool) = THREAD_POOL.get() {
        pool.install(op)
    } else {
        // fallback — ainda executa sem precisar de acesso inseguro ao estático
        op()
    }
}
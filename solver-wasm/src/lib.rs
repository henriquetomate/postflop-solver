#![allow(clippy::too_many_arguments)]

extern crate wasm_bindgen;

use solver_core::*;
use wasm_bindgen::prelude::*;

//
 // ---------- Thread pool abstraction ----------
 //

#[cfg(feature = "rayon")]
mod rayon_adapter;

#[wasm_bindgen]
pub fn init_thread_pool(num_threads: usize) {
    #[cfg(feature = "rayon")]
    {
        // chama a função segura do `rayon_adapter` que usa `OnceLock`
        rayon_adapter::init(num_threads);
    }

    #[cfg(not(feature = "rayon"))]
    {
        // sem rayon: não há pool para inicializar
        let _ = num_threads;
    }
}

#[inline]
#[cfg(feature = "rayon")]
fn with_pool<R>(op: impl FnOnce() -> R + Send) -> R
where
    R: Send,
{
    rayon_adapter::install(op)
}

#[inline]
#[cfg(not(feature = "rayon"))]
fn with_pool<R>(op: impl FnOnce() -> R) -> R {
    // sem rayon, executa diretamente
    op()
}

//
// ---------- WASM-exposed API ----------
//

#[wasm_bindgen]
pub struct GameManager {
    game: PostFlopGame,
}

#[wasm_bindgen]
impl GameManager {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            game: PostFlopGame::new(),
        }
    }

    pub fn allocate_memory(&mut self, enable_compression: bool) {
        self.game.allocate_memory(enable_compression);
    }

    pub fn solve_step(&self, iteration: u32) {
        with_pool(|| {
            solve_step(&self.game, iteration);
        });
    }

    pub fn exploitability(&self) -> f32 {
        with_pool(|| compute_exploitability(&self.game))
    }

    pub fn finalize(&mut self) {
        with_pool(|| {
            finalize(&mut self.game);
        });
    }
}

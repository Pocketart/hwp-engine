//! The memory allocator of the programs `rhwp`, `rhwp-q` and `rhwp-agent`.
//!
//! The library has none, because the program that uses it chooses one. In a browser, another allocator was not faster.

#[cfg(all(feature = "fast-allocator", not(target_arch = "wasm32")))]
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

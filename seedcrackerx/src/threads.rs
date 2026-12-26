//! What the mod's own threads have in common: how many the search may use, and that they step aside for the game.

/// The search never uses more threads than this, whatever the processor has.
pub const SEARCH_THREADS: i32 = 2;

/// Puts the calling thread below the game's, so a search takes only time the game leaves over. Windows only; elsewhere the
/// thread keeps its priority.
pub fn lower_priority() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> *mut core::ffi::c_void;
            fn SetThreadPriority(thread: *mut core::ffi::c_void, priority: i32) -> i32;
        }
        const THREAD_PRIORITY_LOWEST: i32 = -2;
        // SAFETY: GetCurrentThread returns a pseudo handle that is always valid for the calling thread, and
        // SetThreadPriority only reads its two arguments.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
        }
    }
}

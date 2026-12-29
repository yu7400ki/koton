package me.yu7400ki.koton

import me.yu7400ki.koton.ffi.uniffiEnsureInitialized

object Koton {
    /** Whether text can be laid out in this process. The first read loads the native library. */
    val isAvailable: Boolean by lazy {
        try {
            uniffiEnsureInitialized()
            true
        } catch (_: LinkageError) {
            false
        }
    }
}

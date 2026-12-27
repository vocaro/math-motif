package com.vocaro.mathmotif

import java.lang.ref.PhantomReference
import java.lang.ref.ReferenceQueue

/**
 * What the core made for an object of the package's. It is freed once: by [free], or soon after the
 * garbage collector finds that nothing refers to the object any more, on a thread that does only this.
 */
internal class Owned private constructor(owner: Any, private val release: () -> Unit) : PhantomReference<Any>(owner, queue) {
    /** Frees it now, unless it is freed. */
    fun free() {
        if (synchronized(owed) { owed.remove(this) }) release()
    }

    companion object {
        private val queue = ReferenceQueue<Any>()

        /** What is not freed yet. A reference that is itself collected is never queued. */
        private val owed = HashSet<Owned>()

        init {
            val thread = Thread({
                while (true) {
                    try {
                        (queue.remove() as Owned).free()
                    } catch (_: InterruptedException) {
                        // Nothing here ends the thread.
                    }
                }
            }, "MathMotif release")
            // The process does not wait for it to end.
            thread.isDaemon = true
            thread.priority = Thread.NORM_PRIORITY
            thread.start()
        }

        /** Has `release` run once `owner` is gone, or at [free]. `release` must not refer to `owner`. */
        fun by(owner: Any, release: () -> Unit): Owned {
            val made = Owned(owner, release)
            synchronized(owed) { owed.add(made) }
            return made
        }
    }
}

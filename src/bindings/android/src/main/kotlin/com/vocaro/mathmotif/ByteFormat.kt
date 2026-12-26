package com.vocaro.mathmotif

import java.nio.ByteBuffer

/** What the readers of the two arrays of bytes that cross from the core share: `src/capi/src/bytes.rs` writes both. */
internal object ByteFormat {
    private val sameSources = "Package the library that scripts/build-android.sh builds from the same sources."

    /** Reads the array's first byte, the version of its format, and throws for any but `known`. */
    fun expect(what: String, known: Int, input: ByteBuffer) {
        val version = if (input.hasRemaining()) input.get().toInt() and 0xFF else -1
        if (version != known) {
            throw IllegalStateException(
                "libmath_motif.so writes version $version of the $what's bytes, and this package reads version $known. $sameSources",
            )
        }
    }

    /** The exception for an array of the known version that is not what that version has. */
    fun malformed(what: String, cause: RuntimeException): IllegalStateException =
        IllegalStateException("libmath_motif.so wrote a $what that this package cannot read: ${cause.message ?: cause}. $sameSources", cause)

    /** A count of bytes, and that many of UTF-8. */
    fun string(input: ByteBuffer): String {
        val length = input.int
        check(length >= 0 && length <= input.remaining()) { "a text of $length bytes with ${input.remaining()} left" }
        val text = String(input.array(), input.arrayOffset() + input.position(), length, Charsets.UTF_8)
        input.position(input.position() + length)
        return text
    }
}

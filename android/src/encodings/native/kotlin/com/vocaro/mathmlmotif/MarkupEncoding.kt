package com.vocaro.mathmlmotif

import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset
import java.nio.charset.CodingErrorAction
import java.util.Locale

/** Transcodes legacy XML encodings with the Android SDK before passing the markup to the core. */
internal fun markupInUnicode(data: ByteArray): ByteArray {
    val opening = "<?xml".toByteArray(Charsets.US_ASCII)
    if (data.size > 4 shl 20 || data.size < opening.size || !opening.indices.all { data[it] == opening[it] }) return data
    val end = (0 until data.size - 1).firstOrNull { data[it] == '?'.code.toByte() && data[it + 1] == '>'.code.toByte() } ?: return data
    val declaration = String(data, 0, end, Charsets.ISO_8859_1)
    val name = Regex("""encoding\s*=\s*["']([^"']*)["']""").find(declaration)?.groupValues?.get(1) ?: return data
    if (name.lowercase(Locale.ROOT).startsWith("utf")) return data
    val text = try {
        val decoder = Charset.forName(name).newDecoder()
        decoder.onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT)
        decoder.decode(ByteBuffer.wrap(data)).toString()
    } catch (_: IllegalArgumentException) {
        throw MathLayoutException.InvalidMarkup("encoding")
    } catch (_: CharacterCodingException) {
        throw MathLayoutException.InvalidMarkup("encoding")
    }
    // The declaration was read as ASCII, so in this encoding it must say the same.
    if (!text.startsWith("<?xml")) throw MathLayoutException.InvalidMarkup("encoding")
    // A byte order mark goes before what the declaration says.
    return byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte()) + text.toByteArray(Charsets.UTF_8)
}

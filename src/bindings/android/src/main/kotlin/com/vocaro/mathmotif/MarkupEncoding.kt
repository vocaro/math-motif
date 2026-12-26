package com.vocaro.mathmotif

import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset
import java.nio.charset.CodingErrorAction

/**
 * A document's text in UTF-8, decoded by the Android SDK from the character set with this name. The core
 * reads the name from the document's XML declaration, and asks only when it is built without tables of
 * its own. Null for a name that the SDK does not know, and for bytes that are not text in that character set.
 */
internal fun markupInUtf8(name: String, data: ByteArray): ByteArray? = try {
    val decoder = Charset.forName(name).newDecoder()
    decoder.onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT)
    decoder.decode(ByteBuffer.wrap(data)).toString().toByteArray(Charsets.UTF_8)
} catch (_: IllegalArgumentException) {
    null
} catch (_: CharacterCodingException) {
    null
}

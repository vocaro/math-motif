package com.vocaro.mathmotif

import android.util.Xml
import java.io.IOException
import java.io.StringReader
import org.xmlpull.v1.XmlPullParser
import org.xmlpull.v1.XmlPullParserException

/** The tree of a document, from the parser that the native library was built for. */
internal fun parseMarkup(data: ByteArray): MathMLNode =
    if (Native.hasPlatformParser) parseWithPlatform(data) else Tree.decode(Native.parse(data))

/** The Android SDK's pull parser, with the same token tree and resource bounds as the Rust core. */
private fun parseWithPlatform(data: ByteArray): MathMLNode {
    val text = Native.decodeMarkup(data)
    checkXmlCharacters(text)
    checkNumericReferences(text)
    try {
        val parser = Xml.newPullParser()
        parser.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, true)
        // nextToken reports a DOCDECL even with its processing disabled. Never resolve entities or DTDs.
        parser.setFeature(XmlPullParser.FEATURE_PROCESS_DOCDECL, false)
        parser.setInput(StringReader(text))
        return buildTree(parser)
    } catch (exception: XmlPullParserException) {
        throw MathLayoutException.InvalidMarkup(exception.message ?: "XML")
    } catch (exception: IOException) {
        throw MathLayoutException.InvalidMarkup(exception.message ?: "XML")
    }
}

// XML 1.0 permits these scalar values. The SDK pull parser can accept characters that the
// standalone parser rejects, so validate raw text and numeric references before it runs.
private fun isXmlCharacter(code: Int): Boolean = code == 9 || code == 10 || code == 13 ||
    code in 0x20..0xD7FF || code in 0xE000..0xFFFD || code in 0x10000..0x10FFFF

private fun checkXmlCharacters(text: String) {
    var offset = 0
    while (offset < text.length) {
        val code = Character.codePointAt(text, offset)
        if (!isXmlCharacter(code)) throw MathLayoutException.InvalidMarkup("XML character")
        offset += Character.charCount(code)
    }
}

private fun checkNumericReferences(text: String) {
    var offset = 0
    while (offset < text.length) {
        if (text.startsWith("<!DOCTYPE", offset)) throw MathLayoutException.InvalidMarkup("DOCTYPE")
        val terminator = if (text[offset] == '<') when {
            text.startsWith("<!--", offset) -> "-->"
            text.startsWith("<![CDATA[", offset) -> "]]>"
            text.startsWith("<?", offset) -> "?>"
            else -> null
        } else null
        if (terminator != null) {
            val openingLength = when (terminator) { "-->" -> 4; "]]>" -> 9; else -> 2 }
            val end = text.indexOf(terminator, offset + openingLength)
            if (end < 0) throw MathLayoutException.InvalidMarkup("XML")
            offset = end + terminator.length
        } else if (text.startsWith("&#", offset)) {
            val hex = text.startsWith("&#x", offset)
            val start = offset + if (hex) 3 else 2
            val end = text.indexOf(';', start)
            if (end < 0) throw MathLayoutException.InvalidMarkup("character reference")
            val digits = text.substring(start, end)
            if (digits.isEmpty() || !digits.all { it in '0'..'9' || hex && (it in 'a'..'f' || it in 'A'..'F') }) {
                throw MathLayoutException.InvalidMarkup("character reference")
            }
            val code = digits.toIntOrNull(if (hex) 16 else 10)
            if (code == null || !isXmlCharacter(code)) throw MathLayoutException.InvalidMarkup("character reference")
            offset = end + 1
        } else {
            offset++
        }
    }
}

/**
 * The namespaces whose attributes are read, those without one first. MathML 3 (2.1.6) allows attributes
 * of any other namespace on every element, and says that they are ignored. MathML 2 had `xlink:href` for links.
 */
private val attributeNamespaces = setOf(
    "", "http://www.w3.org/1998/Math/MathML", "http://www.w3.org/XML/1998/namespace", "http://www.w3.org/1999/xlink",
)

private val tokens = setOf("mi", "mn", "mo", "mtext", "ms")

private class Frame(val name: String, val attributes: Map<String, String>) {
    val children = ArrayList<MathMLNode>()
    val text = StringBuilder()
    val isToken = name in tokens

    fun node() = MathMLNode(name, attributes, children.toList(), text.toString())
}

private fun buildTree(parser: XmlPullParser): MathMLNode {
    val stack = ArrayList<Frame>()
    var root: MathMLNode? = null
    var elements = 0
    var tokenDepth = 0
    while (true) {
        when (parser.nextToken()) {
            XmlPullParser.START_TAG -> {
                elements++
                if (elements > MathLimits.NODES || stack.size >= MathLimits.DEPTH) throw MathLayoutException.LimitExceeded()
                if (tokenDepth > 0) {
                    tokenDepth++
                    continue
                }
                val name = parser.name
                if (!parser.prefix.isNullOrEmpty() && parser.namespace.isNullOrEmpty()) throw MathLayoutException.InvalidMarkup("namespace")
                val attributes = LinkedHashMap<String, String>()
                val names = HashSet<Pair<String, String>>()
                for (index in 0 until parser.attributeCount) {
                    val namespace = parser.getAttributeNamespace(index).orEmpty()
                    val localName = parser.getAttributeName(index)
                    if (!parser.getAttributePrefix(index).isNullOrEmpty() && namespace.isEmpty()) throw MathLayoutException.InvalidMarkup("namespace")
                    if (!names.add(namespace to localName)) throw MathLayoutException.InvalidMarkup("duplicate attribute")
                    if (namespace in attributeNamespaces) {
                        attributes[localName] = parser.getAttributeValue(index)
                    }
                }
                val token = stack.lastOrNull()?.takeIf { it.isToken }
                if (token == null) {
                    stack.add(Frame(name, attributes))
                } else {
                    val offset = if (name == "malignmark") token.text.length else null
                    if (name == "mglyph") token.text.append('\uFFFC')
                    token.children.add(MathMLNode(name, attributes, tokenTextOffset = offset))
                    tokenDepth = 1
                }
            }
            XmlPullParser.END_TAG -> {
                if (tokenDepth > 0) {
                    tokenDepth--
                    continue
                }
                if (stack.isEmpty()) throw MathLayoutException.InvalidMarkup("XML")
                val node = stack.removeAt(stack.lastIndex).node()
                val parent = stack.lastOrNull()
                if (parent != null) parent.children.add(node)
                else if (root == null) root = node
                else throw MathLayoutException.InvalidMarkup("XML")
            }
            XmlPullParser.TEXT, XmlPullParser.CDSECT, XmlPullParser.IGNORABLE_WHITESPACE, XmlPullParser.ENTITY_REF -> {
                val text = parser.text ?: throw MathLayoutException.InvalidMarkup("entity")
                if (parser.eventType == XmlPullParser.ENTITY_REF && parser.name !in setOf("lt", "gt", "amp", "apos", "quot") && !parser.name.startsWith("#")) {
                    throw MathLayoutException.InvalidMarkup("entity")
                }
                if (stack.isEmpty() && text.any { it !in " \t\r\n" }) throw MathLayoutException.InvalidMarkup("XML")
                val token = stack.lastOrNull()?.takeIf { it.isToken }
                if (token != null) {
                    for (character in text) if (character != '\uFFFC') token.text.append(character)
                }
            }
            XmlPullParser.DOCDECL -> throw MathLayoutException.InvalidMarkup("DOCTYPE")
            XmlPullParser.END_DOCUMENT -> {
                if (stack.isNotEmpty()) throw MathLayoutException.InvalidMarkup("XML")
                return root ?: throw MathLayoutException.InvalidMarkup("XML")
            }
        }
    }
}

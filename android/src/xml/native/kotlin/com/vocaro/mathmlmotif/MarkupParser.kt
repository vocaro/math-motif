package com.vocaro.mathmlmotif

import android.util.Xml
import java.io.IOException
import java.io.StringReader
import org.xmlpull.v1.XmlPullParser
import org.xmlpull.v1.XmlPullParserException

/** The Android SDK's pull parser, with the same token tree and resource bounds as the Rust core. */
internal fun parseMarkup(data: ByteArray): MathMLNode {
    val text = Native.decodeMarkup(data)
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
                val attributes = LinkedHashMap<String, String>()
                for (index in 0 until parser.attributeCount) {
                    if (parser.getAttributeNamespace(index) != "http://www.w3.org/2000/xmlns/") {
                        attributes[parser.getAttributeName(index)] = parser.getAttributeValue(index)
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

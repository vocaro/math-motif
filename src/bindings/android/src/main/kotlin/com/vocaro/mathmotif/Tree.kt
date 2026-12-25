package com.vocaro.mathmotif

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Locale

/**
 * A tree as it crosses to the core and back, in one array: each element opens with its name, its
 * attributes, its text and where it stands in its token's text, and closes after its children. Text
 * is UTF-8 after its length in bytes, and numbers are little-endian. `tree_from` and `put_tree` in the
 * JNI layer are the other end.
 *
 * @property sources The `src`s of its `mglyph`s, each once, in the markup's order.
 * @property isWhole Whether all of it that matters is here: false when it is past the bounds on what
 * is handed over.
 */
internal class Tree private constructor(val bytes: ByteArray, val sources: List<String>, val isWhole: Boolean) {
    private class Output {
        var bytes = ByteArray(1024)
        var length = 0

        private fun reserve(count: Int) {
            if (length + count > bytes.size) bytes = bytes.copyOf(maxOf(2 * bytes.size, length + count))
        }

        fun byte(value: Byte) {
            reserve(1)
            bytes[length++] = value
        }

        fun int(value: Int) {
            reserve(4)
            for (shift in 0..24 step 8) bytes[length++] = (value shr shift).toByte()
        }

        fun long(value: Long) {
            reserve(8)
            for (shift in 0..56 step 8) bytes[length++] = (value shr shift).toByte()
        }

        /** Writes `value`, and returns how many bytes of UTF-8 it is. */
        fun string(value: String): Int {
            val encoded = value.toByteArray(Charsets.UTF_8)
            int(encoded.size)
            reserve(encoded.size)
            encoded.copyInto(bytes, length)
            length += encoded.size
            return encoded.size
        }
    }

    companion object {
        private const val OPEN: Byte = 1
        private const val CLOSE: Byte = 2

        /**
         * How deep a tree is handed over. The core refuses to lay out, and leaves out of a reading, what
         * is deeper than this, so a host's deeper tree costs no more.
         */
        private const val DEPTH = MathLimits.DEPTH + 2

        /** Elements that draw nothing and say nothing, whatever they hold. */
        private val silent = setOf("none", "mprescripts", "annotation", "annotation-xml")
        private val annotations = setOf("annotation", "annotation-xml")
        private val presentation = setOf("mathml-presentation", "application/mathml-presentation+xml")

        /** An annotation that the core draws and reads where a `semantics` has Content MathML. */
        private fun isPresentation(node: MathMLNode): Boolean =
            node.name == "annotation-xml" && node.children.isNotEmpty() && node.attributes["encoding"]?.trim()?.lowercase(Locale.ROOT) in presentation

        private fun isSilent(node: MathMLNode): Boolean = node.name in silent && !isPresentation(node)

        /** An element that is being handed over. */
        private class Frame(val source: MathMLNode) {
            var next = 0

            /** Whether a child that is no annotation was handed over. */
            var hasShown = false
        }

        /**
         * Hands `root` over. In a tree that a host builds, one list of children may be under many
         * parents: it is in memory once, but the core has each element apart. So this stops, in document
         * order, past several times the elements that the core lays out or reads, and past as much text
         * as the parser accepts. It is walked without recursing, for a tree deeper than the calling
         * thread has stack for.
         */
        fun encode(root: MathMLNode): Tree {
            val output = Output()
            val sources = LinkedHashSet<String>()
            var count = 1
            var size = 0L
            // The annotations looked at past the child that stands for their `semantics`, which one list
            // under many parents could make endless.
            var passed = 0

            /**
             * Where the next child is that the core has a use for, or -1. After the one that stands for a
             * `semantics` that is the first annotation of Presentation MathML alone.
             */
            fun nextChild(frame: Frame): Int {
                val children = frame.source.children
                if (frame.next >= children.size || isSilent(frame.source)) return -1
                if (frame.source.name != "semantics" || !frame.hasShown) return frame.next
                if (children[frame.next - 1].name in annotations) return -1
                var index = frame.next
                while (index < children.size && passed <= 4 * MathLimits.NODES) {
                    passed++
                    if (isPresentation(children[index])) return index
                    index++
                }
                return -1
            }

            // `text` is the token's that the element is in.
            fun open(source: MathMLNode, text: String) {
                if (source.name == "mglyph") source.attributes["src"]?.takeIf { it.isNotEmpty() }?.let(sources::add)
                output.byte(OPEN)
                output.string(source.name)
                if (isSilent(source)) {
                    output.int(0)
                    output.string("")
                    output.long(-1)
                    return
                }
                val attributes = source.attributes.entries.toList()
                output.int(attributes.size)
                for ((name, value) in attributes) size += output.string(name) + output.string(value)
                size += output.string(source.text)
                output.long(source.tokenTextOffset?.let { bytesBefore(it, text) } ?: -1)
            }

            val frames = ArrayList<Frame>()
            open(root, "")
            frames.add(Frame(root))
            while (true) {
                val last = frames[frames.lastIndex]
                val isWhole = count <= 4 * MathLimits.NODES && size <= 4 shl 20
                val index = if (isWhole && frames.size < DEPTH) nextChild(last) else -1
                if (index >= 0) {
                    val child = last.source.children[index]
                    last.next = index + 1
                    if (child.name !in annotations) last.hasShown = true
                    count++
                    open(child, last.source.text)
                    frames.add(Frame(child))
                    continue
                }
                output.byte(CLOSE)
                frames.removeAt(frames.lastIndex)
                if (frames.isEmpty()) return Tree(output.bytes.copyOf(output.length), sources.toList(), isWhole)
            }
        }

        /** A place in `text` that is given in UTF-16 units, in bytes of UTF-8. Inside a surrogate pair, before it. */
        private fun bytesBefore(units: Int, text: String): Long {
            var place = units.coerceIn(0, text.length)
            if (place in 1 until text.length && Character.isLowSurrogate(text[place]) && Character.isHighSurrogate(text[place - 1])) place--
            return text.substring(0, place).toByteArray(Charsets.UTF_8).size.toLong()
        }

        /** A place in `text` that is given in bytes of UTF-8, in UTF-16 units. */
        private fun unitsBefore(bytes: Long, text: String): Int {
            var seen = 0L
            var index = 0
            while (index < text.length && seen < bytes) {
                val character = text.codePointAt(index)
                seen += when {
                    character < 0x80 -> 1
                    character < 0x800 -> 2
                    character < 0x10000 -> 3
                    else -> 4
                }
                index += Character.charCount(character)
            }
            return index
        }

        /** A tree that the parser made, whose depth it bounds. */
        fun decode(bytes: ByteArray): MathMLNode {
            class Open(val name: String, val attributes: Map<String, String>, val text: String, val offset: Long, val tokenText: String) {
                val children = ArrayList<MathMLNode>()
            }

            val input = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
            fun string(): String {
                val length = input.int
                val text = String(bytes, input.position(), length, Charsets.UTF_8)
                input.position(input.position() + length)
                return text
            }

            val open = ArrayList<Open>()
            while (input.hasRemaining()) {
                if (input.get() == OPEN) {
                    val name = string()
                    val count = input.int
                    val attributes = LinkedHashMap<String, String>()
                    repeat(count) {
                        val attribute = string()
                        attributes[attribute] = string()
                    }
                    val text = string()
                    open.add(Open(name, attributes, text, input.long, open.lastOrNull()?.text ?: ""))
                } else {
                    val done = open.removeAt(open.lastIndex)
                    val offset = if (done.offset >= 0) unitsBefore(done.offset, done.tokenText) else null
                    val node = MathMLNode(done.name, done.attributes, done.children, done.text, offset)
                    if (open.isEmpty()) return node
                    open[open.lastIndex].children.add(node)
                }
            }
            throw MathLayoutException.InvalidMarkup("internal error")
        }
    }
}

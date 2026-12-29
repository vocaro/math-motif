package com.vocaro.mathmotif

import java.nio.ByteBuffer
import java.nio.ByteOrder

/** A tree on its way to the core and back. */
internal object Tree {
    /** The version of the format that [decode] reads: `TREE_FORMAT` in `src/capi/src/bytes.rs`. */
    const val FORMAT = 1

    private const val OPEN: Byte = 1
    private const val CLOSE: Byte = 2

    /** An element that is being handed over, with how many of its children were offered. */
    private class Frame(val node: MathMLNode) {
        var next = 0
    }

    /**
     * Calls `body` with `root` as the core has it: an `MMLTree`, which holds what the core draws and
     * reads of `root`, within the core's bounds on what is handed over. It is freed after the call. With
     * `keepsPlaces` its elements keep their places in document order in `root`, those that the core has no
     * use for counted too, up to the core's bound on them.
     */
    inline fun <Result> handed(root: MathMLNode, keepsPlaces: Boolean = false, body: (Long) -> Result): Result {
        val tree = Native.treeNew()
        try {
            hand(root, tree, keepsPlaces)
            return body(tree)
        } finally {
            Native.treeFree(tree)
        }
    }

    /**
     * Hands `root` over to `tree`. The core says of each element whether it has a use for it and for
     * its children, so a tree in which one list of children is under many parents costs no more than
     * the core's bounds. It is walked without recursing, for a tree deeper than the calling thread has
     * stack for.
     */
    fun hand(root: MathMLNode, tree: Long, keepsPlaces: Boolean = false) {
        if (keepsPlaces) Native.treeKeepPlaces(tree)

        // Has the core count the children that `frame` has left, which are not offered, and all in them.
        fun passOver(frame: Frame) {
            if (!keepsPlaces || frame.next >= frame.node.children.size) return
            val pending = arrayListOf(frame)
            while (pending.isNotEmpty()) {
                val last = pending[pending.lastIndex]
                if (last.next >= last.node.children.size) {
                    pending.removeAt(pending.lastIndex)
                    continue
                }
                val child = last.node.children[last.next++]
                if (!Native.treePassOver(tree, 1)) return
                if (child.children.isNotEmpty()) pending.add(Frame(child))
            }
        }

        // Whether the core now has `node` open, with what it has apart from its children.
        fun open(node: MathMLNode): Boolean {
            if (!Native.treeOpen(tree, node.name)) {
                passOver(Frame(node))
                return false
            }
            if (node.attributes.isNotEmpty() || node.text.isNotEmpty()) {
                val attributes = ArrayList<String>(2 * node.attributes.size)
                for ((name, value) in node.attributes) {
                    attributes.add(name)
                    attributes.add(value)
                }
                Native.treeFill(tree, attributes.toTypedArray(), node.text)
            }
            node.tokenTextOffset?.let { Native.treeSetTokenTextOffset(tree, it.toLong()) }
            return true
        }

        val frames = ArrayList<Frame>()
        if (open(root)) frames.add(Frame(root))
        while (frames.isNotEmpty()) {
            val last = frames[frames.lastIndex]
            if (last.next < last.node.children.size && Native.treeWantsChild(tree)) {
                val child = last.node.children[last.next++]
                if (open(child)) frames.add(Frame(child))
            } else {
                passOver(last)
                Native.treeClose(tree)
                frames.removeAt(frames.lastIndex)
            }
        }
    }

    /**
     * A tree that the parser made, whose depth it bounds, from the one array it crosses in.
     * `src/capi/src/bytes.rs` writes the array and says what its bytes are. Throws an
     * [IllegalStateException] for an array of another version of the format, and for one that is not
     * what this version has: a library that is not of this package's sources wrote it.
     */
    fun decode(bytes: ByteArray): MathMLNode {
        class Open(val name: String, val attributes: Map<String, String>, val text: String, val offset: Long) {
            val children = ArrayList<MathMLNode>()
        }

        val input = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        ByteFormat.expect("tree", FORMAT, input)
        try {
            val open = ArrayList<Open>()
            while (input.hasRemaining()) {
                when (val mark = input.get()) {
                    OPEN -> {
                        val name = ByteFormat.string(input)
                        val count = input.int
                        // Each attribute has two counts at the least.
                        check(count >= 0 && count <= input.remaining() / (2 * Int.SIZE_BYTES)) { "$count attributes with ${input.remaining()} bytes left" }
                        val attributes = LinkedHashMap<String, String>()
                        repeat(count) {
                            val attribute = ByteFormat.string(input)
                            attributes[attribute] = ByteFormat.string(input)
                        }
                        val text = ByteFormat.string(input)
                        open.add(Open(name, attributes, text, input.long))
                    }
                    CLOSE -> {
                        check(open.isNotEmpty()) { "an element closes that did not open" }
                        val done = open.removeAt(open.lastIndex)
                        val node = MathMLNode(done.name, done.attributes, done.children, done.text, if (done.offset >= 0) done.offset.toInt() else null)
                        if (open.isEmpty()) {
                            check(!input.hasRemaining()) { "${input.remaining()} bytes follow the tree" }
                            return node
                        }
                        open[open.lastIndex].children.add(node)
                    }
                    else -> throw IllegalStateException("$mark neither opens nor closes an element")
                }
            }
            throw IllegalStateException("the tree does not end")
        } catch (failure: RuntimeException) {
            throw ByteFormat.malformed("tree", failure)
        }
    }
}

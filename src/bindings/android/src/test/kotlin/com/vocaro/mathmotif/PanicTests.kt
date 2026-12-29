package com.vocaro.mathmotif

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Before
import org.junit.Test

/**
 * A panic in the core is a [MathLayoutException.Internal], and the library works afterwards. These run on the
 * host's JVM, on a library that `scripts/build-panic-tests.sh kotlin` builds with the package's own JNI layer: the
 * one that is packaged cannot be made to panic. Gradle leaves them out unless it is told where that library is.
 */
class PanicTests {
    /**
     * Makes one call of this thread into the core panic: the next, before it does anything, or the next that
     * parses or lays out, once it has its result (`src/capi/src/hooks.rs`).
     */
    private external fun panicNext(isAfterWork: Boolean)

    private val xml = "<math><mfrac><mi>a</mi><msqrt><mn>2</mn></msqrt></mfrac></math>".toByteArray()
    private val latex = "\\frac{a}{\\sqrt{2}}"

    /** What the library makes of the formula: its tree from both parsers and its reading. */
    private fun results(): List<Any> {
        val node = MathMLNode.parse(xml)
        return listOf(node, MathMLNode.parseLatex(latex), node.accessibilityDescription)
    }

    /** The layout as the package asks the library for it, but without fonts: those are Android's. */
    private fun layOut() {
        Tree.handed(MathMLNode.parse(xml)) { tree ->
            Native.layout(tree, 0, 20.0, 0, false, true, 0.0, emptyArray(), DoubleArray(0), Double.POSITIVE_INFINITY, Double.NaN, 0, null, null)
        }
    }

    private lateinit var before: List<Any>

    /** Also loads the library, which has [panicNext] too. */
    @Before
    fun theFormulaIsRead() {
        before = results()
        assertEquals("start fraction a over the square root of 2 end fraction", before[2])
    }

    private fun onAnotherThread(work: () -> Unit) {
        var failure: Throwable? = null
        val thread = Thread { failure = runCatching(work).exceptionOrNull() }
        thread.start()
        thread.join()
        failure?.let { throw it }
    }

    /**
     * The library gives what it gave before any panic, on this thread and on another, and an error of the markup
     * is still that error, with its own detail.
     */
    private fun assertWorks() {
        val work = {
            assertArrayEquals(before.toTypedArray(), results().toTypedArray())
            val invalid = assertThrows(MathLayoutException.InvalidMarkup::class.java) { MathMLNode.parse("<math><mi>x</math>".toByteArray()) }
            assertEquals("expected 'mi' tag, not 'math' at 1:12", invalid.reason)
            assertThrows(MathLayoutException.FontUnavailable::class.java) { layOut() }
            Unit
        }
        work()
        onAnotherThread(work)
    }

    private fun assertInternal(isAfterWork: Boolean, work: () -> Unit) {
        panicNext(isAfterWork)
        assertThrows(MathLayoutException.Internal::class.java) { work() }
    }

    @Test
    fun aPanicBeforeAParseIsAnInternalError() {
        assertInternal(false) { MathMLNode.parse(xml) }
        assertInternal(false) { MathMLNode.parseLatex(latex) }
        assertWorks()
    }

    @Test
    fun aPanicAfterAParseIsAnInternalError() {
        assertInternal(true) { MathMLNode.parse(xml) }
        assertInternal(true) { MathMLNode.parseLatex(latex) }
        assertWorks()
    }

    @Test
    fun aPanicInALayoutIsAnInternalError() {
        // The next call into the library is the one that lays out.
        Tree.handed(MathMLNode.parse(xml)) { tree ->
            assertInternal(false) {
                Native.layout(tree, 0, 20.0, 0, false, true, 0.0, emptyArray(), DoubleArray(0), Double.POSITIVE_INFINITY, Double.NaN, 0, null, null)
            }
        }
        assertWorks()
    }

    @Test
    fun aPanicOnAnotherThreadIsAnInternalErrorThere() {
        onAnotherThread { assertInternal(true) { MathMLNode.parse(xml) } }
        assertWorks()
    }

    @Test
    fun theLibraryWorksAfterManyPanics() {
        repeat(100) { assertInternal(true) { MathMLNode.parse(xml) } }
        assertWorks()
    }
}

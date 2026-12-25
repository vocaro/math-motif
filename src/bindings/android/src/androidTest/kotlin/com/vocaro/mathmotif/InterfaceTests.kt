package com.vocaro.mathmotif

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class InterfaceTests {
    @Test
    fun theLoadedLibraryHasTheInterfaceOfThisPackage() {
        assertEquals(Native.INTERFACE_VERSION, Native.abiVersion())
        assertNull(Native.mismatch(Native.abiVersion()))
    }

    @Test
    fun aLibraryWithAnotherInterfaceIsRefusedByBothNumbers() {
        val other = Native.INTERFACE_VERSION + 41
        val message = Native.mismatch(other)!!
        assertTrue(message, message.contains("has version $other of its C interface"))
        assertTrue(message, message.contains("needs version ${Native.INTERFACE_VERSION}."))
    }
}

package com.vocaro.mathmlmotif

internal fun parseMarkup(data: ByteArray): MathMLNode = Tree.decode(Native.parse(data))

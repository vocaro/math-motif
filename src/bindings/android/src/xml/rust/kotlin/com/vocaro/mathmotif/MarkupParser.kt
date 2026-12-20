package com.vocaro.mathmotif

internal fun parseMarkup(data: ByteArray): MathMLNode = Tree.decode(Native.parse(data))

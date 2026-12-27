package com.vocaro.mathmotif.javacaller;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;

import com.vocaro.mathmotif.MathBuiltInVocabulary;
import com.vocaro.mathmotif.MathLayout;
import com.vocaro.mathmotif.MathLayoutException;
import com.vocaro.mathmotif.MathMLNode;
import com.vocaro.mathmotif.MathPhrase;
import com.vocaro.mathmotif.MathReading;
import com.vocaro.mathmotif.MathStyle;
import com.vocaro.mathmotif.MathVocabulary;
import com.vocaro.mathmotif.MathVocabularyCatalog;
import com.vocaro.mathmotif.MathWord;

import org.junit.Test;

import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** The package as an app in Java uses it: from another package, by its public names alone. */
public class JavaCallerTests {
    private static final String SQUARE = "<math><msup><mi>x</mi><mn>2</mn></msup></math>";

    private static MathMLNode parse(String markup) throws MathLayoutException {
        return MathMLNode.parse(markup.getBytes(StandardCharsets.UTF_8));
    }

    @Test
    public void aFormulaIsParsedLaidOutDrawnAndRead() throws MathLayoutException {
        MathMLNode formula = parse(SQUARE);
        assertEquals("math", formula.getName());
        assertEquals("x", formula.getChildren().get(0).getChildren().get(0).getText());
        assertEquals("x squared", MathMLNode.parseLatex("x^2").getAccessibilityDescription());

        MathLayout layout = new MathLayout(formula, new MathStyle(40f));
        assertTrue(layout.getWidth() > 0 && layout.getAscent() > 0);
        assertEquals(1, layout.getRows().size());
        Bitmap blank = Bitmap.createBitmap(120, 120, Bitmap.Config.ARGB_8888);
        Bitmap drawn = Bitmap.createBitmap(120, 120, Bitmap.Config.ARGB_8888);
        layout.draw(new Canvas(drawn), 10f, 80f);
        assertFalse(blank.sameAs(drawn));
        MathLayout narrow = new MathLayout(parse("<math><mi>a</mi><mo>=</mo><mi>b</mi><mo>+</mo><mi>c</mi></math>"),
                new MathStyle(40f, Color.RED, true), 60f);
        assertTrue(narrow.getRows().size() > 1);

        assertEquals("x squared", formula.getAccessibilityDescription());
        assertEquals(new MathReading("x au carré", "fr"), formula.accessibilityDescription(Locale.FRENCH));
        assertTrue(MathReading.getSupportedLocales().contains("en-GB"));
    }

    @Test
    public void aRefusalIsACheckedException() {
        assertThrows(MathLayoutException.InvalidMarkup.class, () -> parse("<math>"));
        MathLayoutException.Unsupported refusal =
                assertThrows(MathLayoutException.Unsupported.class, () -> new MathLayout(parse("<math><unknown/></math>"), new MathStyle(20f)));
        assertEquals("unknown", refusal.getElement());
    }

    /** Has only what the interface requires of a vocabulary. */
    private static final class Klingon implements MathVocabulary {
        private final MathVocabulary english = new MathBuiltInVocabulary("en");
        RuntimeException failure;

        @Override
        public String getLanguage() {
            return "tlh";
        }

        @Override
        public Map<MathWord, String> getWords() {
            return english.getWords();
        }

        @Override
        public String compose(MathPhrase phrase, List<String> parts, long number, boolean flag) {
            if (failure != null) throw failure;
            return phrase == MathPhrase.SQUARED ? parts.get(0) + " cha'" : english.compose(phrase, parts, number, flag);
        }
    }

    @Test
    public void aVocabularyInJavaReadsAndItsExceptionIsThrown() throws MathLayoutException {
        MathMLNode formula = parse(SQUARE);
        Locale locale = Locale.forLanguageTag("tlh");
        Klingon klingon = new Klingon();
        MathVocabularyCatalog closed;
        try (MathVocabularyCatalog catalog = new MathVocabularyCatalog(List.of(klingon))) {
            closed = catalog;
            assertEquals(new MathReading("x cha'", "tlh"), formula.accessibilityDescription(locale, catalog));
            klingon.failure = new IllegalArgumentException("no words");
            assertSame(klingon.failure, assertThrows(IllegalArgumentException.class, () -> formula.accessibilityDescription(locale, catalog)));
        }
        assertThrows(IllegalStateException.class, () -> formula.accessibilityDescription(locale, closed));
    }
}

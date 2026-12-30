# Speech wording audit

This audit traces the [wording table](#wording-table), [structural readings](#structural-readings) and [multiscript labels](#multiscript-labels) to their sources. The [review checklist](#remaining-human-review) covers expressions whose full wording needs native-speaker review.

The reference files come from two pinned revisions.

- [MathCAT `85c89a37073d6efdb08efba5765dd69c7efddaf9`](https://github.com/daisy/MathCAT/tree/85c89a37073d6efdb08efba5765dd69c7efddaf9) (MIT).
- [Speech Rule Engine `28cac44da8eba13bce646823183e959d6d943e79`](https://github.com/Speech-Rule-Engine/speech-rule-engine/tree/28cac44da8eba13bce646823183e959d6d943e79) (Apache-2.0).

## Evaluating evidence

Prefer a rule for the construct, then a test in the requested language, then a symbol name. Math Motif preserves operand order, explicit closing phrases and whole-language fallback. A source can establish a term without establishing how a complete expression sounds to a listener or which convention a region teaches.

MathCAT's `SharedRules/default.yaml` `diacriticals` rule reads a variable followed by its accent. Its French and German `shared.rs::modified_vars` tests exercise that construction. Its Spanish test of the same name calls `test("en", ...)` and expects English; it is **not** Spanish-language verification. Several Unicode entries cite Google or DeepL, so upstream agreement is wording evidence, not proof that each entry received independent human review. MathCAT [credits named French, German and Spanish translators](https://daisy.github.io/MathCAT/#acknowledgements); that project-level provenance does not establish review of an individual rule or our adaptations. MathCAT has no Italian language directory at this revision.

SRE's symbol maps supply names, not necessarily complete utterances. Its German `overbar` action and Italian `Bar001` ClearSpeak expectation give direct evidence for a bar over a variable. SRE's `alphabets.json::greekSmall[26]` supplies the name of ∂; its [alphabet definition](https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/ts/speech_rules/alphabet.ts) substitutes U+2202 into the Greek small-letter sequence at that position. The [Bar001 input][S-bar-input] is `<mover accent="true"><mi>f</mi><mo>¯</mo></mover>`; its German and Italian expected readings directly support the postfix bar names below.

## Wording table

Each citation identifies the source for the term or template. **Needs review** marks descriptions composed for Math Motif without a matching upstream reading.

| Construct | French | German | Spanish | Italian |
| --- | --- | --- | --- | --- |
| Double-dot accent | `x tréma` [M-fr-test], [M-fr-full], [S-fr-symbols] | `x diaeresis` [M-de-test], [S-de-symbols] | `x diéresis` [M-es-full], [S-es-symbols] | `x dieresi` [S-it-symbols] |
| Check accent | `x caron` [M-fr-test], [M-fr-full] | `x Caron` [M-de-test], [M-de-full]; capitalize the name in this vocabulary | `x carón` [M-es-full] | `x con caron` [S-it-latin], U+010D `c con caron`; name evidence, adapted to the existing postfix accent template |
| Hat accent | `x accent circonflexe` [M-fr-test], [M-fr-unicode] | `x Zirkumflex` [M-de-test], [M-de-unicode]; capitalize the noun | `x circunflejo` [S-es-symbols]; MathCAT uses `acento circunflejo` [M-es-unicode] | `x accento circonflesso` [S-it-symbols] |
| Bar accent | `x barre` [M-fr-full], the modified-variable branch for U+00AF | `x Überstrich` [S-de-actions] `overbar`, [S-de-adornments] `Bar001`; MathCAT's modified-variable branch instead says `bar` [M-de-full] | `x barra` [M-es-full], [S-es-actions] `overbar` | `x barra sopra` [S-it-adornments] `Bar001`; Mathspeak's `overbar` uses `con barra sopra` [S-it-actions] |
| ∂ | `dérivée partielle` [M-fr-unicode], [S-fr-alphabet] | `partielle Ableitung` [M-de-full], [S-de-alphabet] | `parcial`, MathCAT's terse form [M-es-unicode]. Its longer `derivada parcial` and SRE's `diferencial parcial` disagree [S-es-alphabet]; the terse source-backed form is accepted without claiming regional preference | `derivata parziale` [S-it-alphabet] |
| ∮ | `l'intégrale de contour`; both name `intégrale de contour` [M-fr-unicode], [S-fr-symbols] | `das Randintegral`; both name `Randintegral` [M-de-full], [S-de-symbols] | `la integral de contorno` [M-es-full], [S-es-symbols] | `l'integrale di contorno` [S-it-symbols] |
| Carry/borrow introduction | **Needs review** `retenues ou emprunts` | **Needs review** `Überträge oder Entlehnungen` | **Needs review** `acarreos o préstamos`; regional alternatives are not selected by the locale | **Needs review** `riporti o prestiti` |
| A stack's line | **Needs review** `trait` with endpoint/full-width descriptions | **Needs review** `Strich` with endpoint/full-width descriptions | **Needs review** `línea` with endpoint/full-width descriptions | **Needs review** `linea` with endpoint/full-width descriptions |

The double-dot names are used for both U+00A8 and combining U+0308 inside `mover`. Equivalent spacing and combining forms of the hat and bar accents also share names. A double dot names the accent without inferring a second derivative.

The pinned sources provide names for bars and table rows but no matching rules for arithmetic lines or carry and borrow introductions. The complete descriptions need review.

## Structural readings

- French comparisons use `est inférieur à` and `est supérieur à` for < and >, following MathCAT's non-terse U+003C/U+003E rules [M-fr-unicode] and SRE's maps [S-fr-symbols]. The ≤ and ≥ readings include `ou égal`.
- Stack rows and carries announce logical column coordinates using shared drawing geometry. Nested positions/shifts, all stack alignments, line endpoints, carry locations and all ten division frames are represented. `mstyle` and decimal alignment follow the renderer's grid.
- Carries are introduced as **carries or borrows** in all languages. MathML 3 does not encode which one an `mscarries` annotation denotes, so this avoids a false classification. Crossout styles are named, including inherited styles, overrides and multiple simultaneous strikes.
- Direct stack-row numbers and simple numeric divisor/result/carry tokens are spelled out digit by digit. Period, comma and space are named literally; their numerical role is not guessed.
- Known symbols in `mi` receive the localized symbol names. Free text and image `alt` remain author-authored content; automatic translation is outside presentation MathML speech.
- Large-operator side scripts use limit wording. Under-accents, combined accents, prime sequences, configured fence separators and compound-power endings are represented.
- Small integer root indices use ordinal forms. `n` uses an upstream-supported ordinal in English, French, German and Italian; Spanish keeps its explicit index template. Other indices retain the explicit index template. French `de` elides before a written vowel in roots and lower limits.

The [MathML 3 elementary-math rules](https://www.w3.org/TR/MathML3/chapter3.html#presm.mstack) and [fence expansion](https://www.w3.org/TR/MathML3/chapter3.html#presm.mfenced) establish the presentation geometry and separator behavior. They do not prescribe speech wording. The shared `MathStackAlignment` calculations retain the renderer's existing coordinates and attribute bounds; the structural tests cover independently calculated positions for nested shifts, punctuation, blanks, center/right/decimal alignment, inheritance, strike overrides and frame aliases.

The bounded root grammar is source-backed as detailed below: numeric indices 1 and 4–10 use upstream ordinal forms, with the existing square/cube-root special cases retained. This is not a general ordinal generator or an assertion that every root index is a numeral. Unsupported variable or compound indices keep explicit index labels rather than guessed suffixes.

The Government of Canada's [élision guide](https://nos-langues.canada.ca/fr/cles-de-la-redaction/elision) supports `de` elision before vowels and records uncertainty before letter names. The engine's vowel-based joining policy yields `d'a` for `de` followed by `a`. It does not infer silent `h`, apply agreement to arbitrary author text, or claim to resolve every letter-name or regional convention. The full structural policies and examples are in the [speech guide](user-guide.md#spoken-readings).

### Accents and braces

| Language | Adopted underbar phrase | Adopted overbrace / underbrace names | Evidence |
| --- | --- | --- | --- |
| English | `x underbar` | `top brace` / `bottom brace` | [S-en-actions] `underbar`; [S-en-delimiters] U+23DE/U+23DF |
| French | `x trait souscrit` | `accolade supérieure` / `accolade inférieure` | [S-fr-actions] `underbar-enclose` and [S-fr-messages] `enclose.bottom`; [S-fr-delimiters] U+23DE/U+23DF |
| German | `x Unterstrich` | `Obere geschweifte Klammer` / `Untere geschweifte Klammer` | [S-de-actions] `underbar`; [S-de-delimiters] U+23DE/U+23DF |
| Spanish | `x subbarra` | `corchete rizado superior` / `corchete rizado inferior` | [S-es-actions] `underbar`; [S-es-delimiters] U+23DE/U+23DF |
| Italian | `x con barra sotto` | `parentesi graffa superiore` / `parentesi graffa inferiore` | [S-it-actions] `underbar`; [S-it-delimiters] U+23DE/U+23DF |

French uses the exact enclosure label as its postfix name instead of copying SRE's separate `début` / `fin` enclosure scope. Brace names are name evidence in the existing postfix accent template; they are not represented as identical complete upstream accent utterances. Italian [S-it-latin] U+010D explicitly names `c con caron`; this supports `con caron` for the check accent. The inconsistent `caronte` in one double-accent entry is not adopted.

### Further symbols and accents

A vocabulary may leave out these names, and a built-in one has all of them. After each wording is its evidence:

- **M** and **S**: MathCAT's `unicode.yaml` or `unicode-full.yaml`, or the Speech Rule Engine's symbol maps, have the wording for the character in that language. An article, a copula or a side is added or dropped, or the grammar corrected, as the language's other names have them. The German `senkrecht auf` is the name that both have for ⊥.
- **W**: the Wikipedia article named below for the language has the wording for the character, or the term for what the character means.
- **R**: **needs review**. No source has the wording for the character. It is composed for Math Motif, or adapted from a source that says something else.

| Character | English | French | German | Spanish | Italian |
| --- | --- | --- | --- | --- | --- |
| ∥ | parallel to (S) | parallèle à (S) | parallel zu (S) | paralelo a (M) | parallelo a (S) |
| ⟂ | perpendicular to (S) | perpendiculaire à (S) | senkrecht auf (M) | perpendicular a (M) | perpendicolare a (S) |
| ⊥ | bottom (M) | taquet vers le haut (S) | umgekehrtes T (R) | T invertida (R) | tornello verso l'alto (R) |
| ⊤ | top (M) | taquet vers le bas (M) | T-Symbol (R) | símbolo T (R) | tornello verso il basso (S) |
| ≅ | is congruent to (M) | est congru à (R) | kongruent zu (W) | es congruente con (W) | è congruente a (W) |
| ≃ | is asymptotically equal to (M) | est asymptotiquement égal à (S) | asymptotisch gleich (S) | es asintóticamente igual a (S) | è asintoticamente uguale a (S) |
| ≪ | is much less than (S) | est beaucoup plus petit que (S) | viel kleiner als (S) | es mucho menor que (S) | è molto minore di (S) |
| ≫ | is much greater than (S) | est beaucoup plus grand que (S) | viel größer als (S) | es mucho mayor que (S) | è molto maggiore di (S) |
| ↦ | maps to (W) | a pour image (R) | wird abgebildet auf (R) | tiene por imagen (R) | ha per immagine (R) |
| ↔ | left right arrow (M) | flèche bilatérale (M) | Pfeil nach links und rechts (M) | flecha hacia izquierda y derecha (M) | freccia sinistra e destra (S) |
| ↑ | up arrow (M) | flèche vers le haut (M) | Pfeil nach oben (R) | flecha arriba (M) | freccia verso l'alto (S) |
| ↓ | down arrow (M) | flèche vers le bas (M) | Pfeil nach unten (M) | flecha abajo (M) | freccia verso il basso (S) |
| ∅ | the empty set (M) | l'ensemble vide (M) | leere Menge (M) | conjunto vacío (M) | insieme vuoto (S) |
| ∖ | set minus (M) | privé de (W) | ohne (W) | menos (M) | meno (W) |
| ⊃ | is a superset of (M) | est un sur-ensemble de (M) | Obermenge von (W) | es superconjunto de (M) | è soprainsieme di (W) |
| ⊇ | is a superset of or equal to (M) | est un sur-ensemble de ou égal à (M) | Obermenge von oder gleich (M) | es superconjunto de o igual a (M) | è soprainsieme di o uguale a (W) |
| ⊊ | is a proper subset of (W) | est strictement inclus dans (W) | echte Teilmenge von (W) | es subconjunto propio de (R) | è sottoinsieme proprio di (W) |
| ⊕ | circled plus (M) | plus cerclé (M) | eingekreistes Plus (S) | más en círculo (S) | più cerchiato (S) |
| ⊗ | circled times (M) | multiplié par cerclé (M) | eingekreiste Multiplikation (M) | por en círculo (S) | moltiplicazione cerchiata (S) |
| ∘ | composed with (M) | rond (W) | verknüpft mit (M) | compuesta con (W) | composta con (W) |
| ⋃ | the union (M) | l'union (M) | die Vereinigung (M) | la unión (M) | l'unione (S) |
| ⋂ | the intersection (M) | l'intersection (M) | der Durchschnitt (M) | la intersección (M) | l'intersezione (S) |
| ⨁ | the direct sum (W) | la somme directe (W) | die direkte Summe (W) | la suma directa (W) | la somma diretta (W) |
| ∐ | the coproduct (M) | le coproduit (M) | das Koprodukt (M) | el coproducto (M) | il coprodotto (S) |
| ∬ | the double integral (M) | l'intégrale double (M) | das Doppelintegral (M) | la integral doble (M) | l'integrale doppio (S) |
| ∭ | the triple integral (M) | l'intégrale triple (M) | das Dreifachintegral (M) | la integral triple (M) | l'integrale triplo (S) |
| ℏ | h bar (M) | h barre (W) | h quer (W) | h barra (S) | h tagliata (S) |
| ℓ | script l (M) | l minuscule en script (S) | Schreibschrift l (M) | l cursiva (R) | l corsiva (R) |
| ℜ | real part (R) | partie réelle (W) | Realteil (W) | parte real (W) | parte reale (W) |
| ℑ | imaginary part (R) | partie imaginaire (W) | Imaginärteil (W) | parte imaginaria (W) | parte immaginaria (W) |
| ℵ | aleph (W) | alef (M) | Aleph (M) | alef (M) | alef (R) |
| ∠ | angle (M) | angle (M) | Winkel (M) | ángulo (M) | angolo (S) |
| ⌊ | left floor (M) | plancher à gauche (M) | linke Abrundungsklammer (M) | suelo izquierdo (R) | parentesi sinistra di arrotondamento per difetto (S) |
| ⌋ | right floor (M) | plancher à droite (M) | rechte Abrundungsklammer (M) | suelo derecho (R) | parentesi destra di arrotondamento per difetto (S) |
| ⌈ | left ceiling (M) | plafond à gauche (M) | linke Aufrundungsklammer (M) | techo izquierdo (R) | parentesi sinistra di arrotondamento per eccesso (S) |
| ⌉ | right ceiling (M) | plafond à droite (M) | rechte Aufrundungsklammer (M) | techo derecho (R) | parentesi destra di arrotondamento per eccesso (S) |
| ⊢ | proves (M) | taquet droit (M) | ergibt (M) | demuestra (R) | tornello (S) |
| ⊧ | models (M) | modélise (M) | ist Modell von (R) | modela (M) | modella (S) |
| ∴ | therefore (M) | par conséquent (M) | folglich (M) | por lo tanto (M) | quindi (S) |
| ∵ | because (M) | parce que (M) | weil (M) | porque (M) | poiché (S) |
| † | dagger (M) | obèle (M) | Dolch (M) | daga (S) | obelisco (S) |
| ≺ | precedes (M) | précède (M) | Vorgänger von (R) | precede a (M) | precede (S) |
| ≻ | succeeds (M) | suit (M) | Nachfolger von (R) | sigue a (M) | segue (S) |
| ⋮ | vertical ellipsis (M) | trois points suspendus (M) | vertikale Ellipsis (M) | puntos suspensivos verticales (M) | puntini in verticale (S) |
| ⋱ | diagonal ellipsis (M) | trois points diagonaux (M) | diagonale Ellipsis (R) | puntos suspensivos diagonales (M) | puntini in diagonale (S) |
| accent ´ | acute (M) | accent aigu (M) | Akut (M) | acento agudo (M) | accento acuto (S) |
| accent &#96; | grave (M) | accent grave (M) | Gravis (M) | acento grave (M) | accento grave (S) |
| accent ˚ | ring (M) | rond en chef (M) | Ring (M) | anillo (S) | anello (S) |
| accent ← | with left arrow above (R) | avec flèche vers la gauche au-dessus (R) | mit Pfeil nach links darüber (R) | con flecha hacia la izquierda encima (R) | con freccia verso sinistra sopra (R) |
| accent ↔ | with left right arrow above (R) | avec flèche bilatérale au-dessus (R) | mit Pfeil nach links und rechts darüber (R) | con flecha hacia izquierda y derecha encima (R) | con freccia sinistra e destra sopra (R) |

The articles are, for English, [Glossary of mathematical symbols](https://en.wikipedia.org/w/index.php?oldid=1391218996); for French, [Table de symboles mathématiques](https://fr.wikipedia.org/w/index.php?oldid=240363637), [Algèbre des parties d'un ensemble](https://fr.wikipedia.org/w/index.php?oldid=230997197), [Inclusion (mathématiques)](https://fr.wikipedia.org/w/index.php?oldid=232221573), [Nombre complexe](https://fr.wikipedia.org/w/index.php?oldid=241190498) and [Constante de Planck](https://fr.wikipedia.org/w/index.php?oldid=242295886); for German, [Liste mathematischer Symbole](https://de.wikipedia.org/w/index.php?oldid=270859178), [Mengenlehre](https://de.wikipedia.org/w/index.php?oldid=272595379), [Kongruenz (Geometrie)](https://de.wikipedia.org/w/index.php?oldid=268741865) and [Planck-Konstante](https://de.wikipedia.org/w/index.php?oldid=271465296); for Spanish, [Congruencia (geometría)](https://es.wikipedia.org/w/index.php?oldid=171265968), [Número complejo](https://es.wikipedia.org/w/index.php?oldid=176729146), [Suma directa](https://es.wikipedia.org/w/index.php?oldid=176435656) and [Función compuesta](https://es.wikipedia.org/w/index.php?oldid=173777079); and for Italian, [Glossario della simbologia matematica](https://it.wikipedia.org/w/index.php?oldid=153343039), [Insieme complemento](https://it.wikipedia.org/w/index.php?oldid=137505558) and [Composizione di funzioni](https://it.wikipedia.org/w/index.php?oldid=145642220). An encyclopedia shows that a term is in use. It is no evidence of how a formula is read aloud.

- ⟼, ⟷ and ⊨ have the names of ↦, ↔ and ⊧, ħ has that of ℏ, and the combining accents have those of the spacing ones. ⟶, ⟵, ⟹ and ⟺ have the names of the arrows that they lengthen.
- ∣ is a vertical bar. It may stand for "divides", "such that" or "given", and the markup does not say which.
- ∥ is `parallel to` where it is the only one of its row and is between two operands, or is a script alone. It is a double vertical bar anywhere else, as in a norm. ⊥ is `perpendicular to` between two operands or as a script alone, and `bottom` anywhere else. Both rules, and the wording of a script such as `V to the power of perpendicular to`, need review.
- ∘ or ° over a number is read as degrees. Over anything else ∘ is read as it is written, because it composes nothing there.
- ⨁ is the direct sum, the usual meaning of the large operator. The binary ⊕ keeps a name that says how it looks, because it is as often an exclusive or.
- ℜ and ℑ are named for the real and the imaginary part, and not for the letters that they are drawn as.

A prime is said before a subscript: `f prime sub 1`. The Speech Rule Engine's Mathspeak rule `prime-subscript` has that order. A listener could take the prime in `f sub 1 prime` for the subscript's.

### Blanks

A [blank](user-guide.md#blanks) has the word that each vocabulary also has for an empty cell of a grid. The letter **R** is that of the [table above](#further-symbols-and-accents).

| Reading | English | French | German | Spanish | Italian |
| --- | --- | --- | --- | --- | --- |
| Blank to fill in | blank | vide (R) | leer (R) | vacío (R) | vuoto (R) |

- **Needs review** in French, German, Spanish and Italian: the words are adjectives that describe a cell. A term for a gap in an exercise, such as `trou`, `Lücke`, `hueco` or `spazio vuoto`, may suit a blank better. An app can give [its own words](user-guide.md#blanks-in-a-reading).

### Labels, binomials and strikes

The letters are those of the [table above](#further-symbols-and-accents): **M** for a rule of MathCAT, **S** for one of the Speech Rule Engine, **W** for a Wikipedia article and **R** for wording that **needs review**. MathCAT has no Italian. Where a line has a short and a closed form, the evidence of the closed one is given apart.

| Reading | English | French | German | Spanish | Italian |
| --- | --- | --- | --- | --- | --- |
| Line of equations | line 1: (M) | ligne 1 : (M) | Zeile 1: (M) | línea 1: (M) | riga 1: (S) |
| Label | label 1 (S) | étiquette 1 (S) | Bezeichner 1 (S) | etiqueta 1 (S) | etichetta 1 (S) |
| Binomial | n choose k (M, S, W) | k parmi n (S, W) | n über k (S, W) | binomial n en k (S, W) | n su k (S, W) |
| Closed binomial | binomial … over … end binomial (R) | binôme … parmi … fin du binôme (R) | Binomial … über … Ende Binomial (R) | binomial … en … fin de binomial (S) | binomiale … su … fine binomiale (R) |
| Stack | n above k (R) | n au-dessus de k (R) | n oberhalb von k (R) | n encima de k (R) | n sopra k (R) |
| Closed stack | start stack … above … end stack (R) | début d'empilement … au-dessus de … fin d'empilement (R) | Anfang Stapel … oberhalb von … Ende Stapel (R) | inicio de pila … encima de … fin de pila (R) | inizio pila … sopra … fine pila (R) |
| Struck | crossed out x (S) | biffé x (S) | durchgestrichen x (S) | tachado x (S) | cancellato x (S) |
| Closed strike | crossed out … end crossout (S) | biffé … fin biffé (S) | durchgestrichen … Ende durchgestrichen (S) | tachado … fin de tachado (S) | cancellato … fine cancellato (S) |

- The Speech Rule Engine's evidence is its `binomial`, `crossout`, `crossout-end`, `line-with-label-brief` and `row-with-text-label` actions: [English ClearSpeak][S-en-clearspeak] and Mathspeak in [English][S-en-actions], [French][S-fr-actions], [German][S-de-actions], [Spanish][S-es-actions] and [Italian][S-it-actions], with ClearSpeak for the short binomials in [French][S-fr-roots], [German][S-de-roots] and [Italian][S-it-roots]. `riga` is its Italian ClearSpeak word for a line. MathCAT's words for a line are in the ClearSpeak rules of each language.
- The articles are, for English, [Binomial coefficient](https://en.wikipedia.org/w/index.php?oldid=1393330682); for French, [Coefficient binomial](https://fr.wikipedia.org/w/index.php?oldid=240927087); for German, [Binomialkoeffizient](https://de.wikipedia.org/w/index.php?oldid=270849262); for Spanish, [Coeficiente binomial](https://es.wikipedia.org/w/index.php?oldid=172954630), which has `n en k` alone; for Italian, [Coefficiente binomiale](https://it.wikipedia.org/w/index.php?oldid=150477967). Each says how the coefficient is read. German also has `k aus n` and `n tief k`.
- French says the lower part first. MathCAT's French rule says `n parmi k`, which is the wrong way around.
- Spanish says `binomial` in the short form too, as the Speech Rule Engine does. `n sobre k` is also this vocabulary's reading of a fraction, and no source here has it for a binomial coefficient.
- The parts of the closed binomials have sources: `binomial` and its ending in the Speech Rule Engine or MathCAT, and the word between the parts in the short form. English takes `over` instead of MathCAT's `choose`. The complete phrases are composed for Math Motif.
- `fin de binomial` and `fin de tachado` follow this vocabulary's other endings, where the Speech Rule Engine has `finalizar`. Its German ending is misspelled as `Ende duchgestrichen`, and it begins the French strike with `début biffé`. MathCAT's French word for a strike is `barré`, which a listener could take for the bar in `x barre`.
- The Speech Rule Engine and MathCAT say a label before its equation. Math Motif says it after the equation. It leaves out the parentheses around the label, as the Speech Rule Engine does.
- An `mfrac` without a line is a binomial coefficient only in parentheses. Anywhere else it is said to be one part above the other, which claims nothing about its meaning.

### Words of cases

A `piecewise` of Content MathML is drawn and read with [two words](user-guide.md#the-language-of-content-mathml). The article named for each language has both in one definition by cases. German also writes `wenn` or `für` before a condition. Spanish also writes `en otro caso`, as [Función de distribución](https://es.wikipedia.org/w/index.php?oldid=165742668) does. Neither the words nor the choice among them has had a native speaker's review.

| Language | Condition | Last case | Evidence |
| --- | --- | --- | --- |
| French | `si` | `sinon` | [Loi normale](https://fr.wikipedia.org/w/index.php?oldid=242413391) |
| German | `falls` | `sonst` | [Indikatorfunktion](https://de.wikipedia.org/w/index.php?oldid=260784260) |
| Spanish | `si` | `en caso contrario` | [Función infinitamente diferenciable](https://es.wikipedia.org/w/index.php?oldid=173403760) |
| Italian | `se` | `altrimenti` | [Funzione di Möbius](https://it.wikipedia.org/w/index.php?oldid=144211869) |

### Words of Content MathML operators

[Operator names](user-guide.md#the-language-of-content-mathml) follow the reading language. The localized names for the truth values, median and mode also occur in the LibreOffice formula catalogs for [French](https://github.com/LibreOffice/translations/blob/master/source/fr/formula/messages.po), [German](https://github.com/LibreOffice/translations/blob/master/source/de/formula/messages.po), [Spanish](https://github.com/LibreOffice/translations/blob/master/source/es/formula/messages.po) and [Italian](https://github.com/LibreOffice/translations/blob/master/source/it/formula/messages.po). The names in formulas use ordinary capitalization and accents. German uses [Modalwert](https://de.wikipedia.org/w/index.php?oldid=201082814) for the statistical mode.

The image is the set of values attained, which can be smaller than the codomain. The function terminology follows [French](https://fr.wikipedia.org/w/index.php?oldid=240455742), [German](https://de.wikipedia.org/w/index.php?oldid=273200937), [Spanish](https://es.wikipedia.org/w/index.php?oldid=176087626) and [Italian](https://it.wikipedia.org/w/index.php?oldid=153671705) usage. French [codomaine](https://fr.wikipedia.org/w/index.php?oldid=202039008) is also called *ensemble d’arrivée*.

The reading expands the two arithmetic abbreviations so that a speech engine need not guess how to pronounce them:

| Language | Greatest common divisor | Least common multiple |
| --- | --- | --- |
| French | [plus grand commun diviseur](https://fr.wikipedia.org/w/index.php?oldid=230850508) | [plus petit commun multiple](https://fr.wikipedia.org/w/index.php?oldid=241103996) |
| German | [größter gemeinsamer Teiler](https://de.wikipedia.org/w/index.php?oldid=266959611) | [kleinstes gemeinsames Vielfaches](https://de.wikipedia.org/w/index.php?oldid=273275238) |
| Spanish | [máximo común divisor](https://es.wikipedia.org/w/index.php?oldid=175953424) | [mínimo común múltiplo](https://es.wikipedia.org/w/index.php?oldid=176311428) |
| Italian | [massimo comune divisore](https://it.wikipedia.org/w/index.php?oldid=153703098) | [minimo comune multiplo](https://it.wikipedia.org/w/index.php?oldid=153703089) |

### Equations, cases, boxes and what is over a base

The letters are those of the [table above](#further-symbols-and-accents). A line of equations has the words of a [labeled one](#labels-binomials-and-strikes).

| Reading | English | French | German | Spanish | Italian |
| --- | --- | --- | --- | --- | --- |
| Cases | 2 cases (M, S) | 2 cas (M, S) | 2 Fälle (S) | 2 casos (M) | 2 casi (S) |
| Case | case 1: (M, S) | cas 1 : (M, S) | Fall 1: (M, S) | caso 1: (M) | caso 1: (S) |
| End of cases | end cases (R) | fin des cas (R) | Ende der Fälle (R) | fin de los casos (R) | fine dei casi (R) |
| Conditions | conditions … end conditions (R) | conditions … fin des conditions (R) | Bedingungen … Ende der Bedingungen (R) | condiciones … fin de las condiciones (R) | condizioni … fine delle condizioni (R) |
| Boxed | boxed x (R) | encadré x (R) | eingerahmt x (R) | recuadrado x (R) | riquadrato x (R) |
| Closed box | boxed … end box (R) | encadré … fin encadré (R) | eingerahmt … Ende eingerahmt (R) | recuadrado … fin de recuadrado (R) | riquadrato … fine riquadrato (R) |
| Quantity | quantity … end quantity (R) | quantité … fin de quantité (R) | Größe … Ende Größe (R) | cantidad … fin de cantidad (R) | quantità … fine quantità (R) |
| Above | with f above (S) | avec f au-dessus (R) | mit f darüber (R) | con f encima (R) | con f sopra (R) |
| Below | with f below (S) | avec f en dessous (R) | mit f darunter (R) | con f debajo (R) | con f sotto (R) |
| ! over a base | exclamation mark (S) | point d'exclamation (M) | Ausrufezeichen (M) | signo de exclamación (R) | punto esclamativo (S) |

- The evidence for cases is the Speech Rule Engine's ClearSpeak `cases` and `cases-summary` actions, in [English][S-en-clearspeak], [French][S-fr-roots], [German][S-de-roots] and [Italian][S-it-roots], and the words for a line and for `cases` in MathCAT's `general.yaml` and ClearSpeak rules of each language. `with … above` and `with … below` are actions of the English one.
- The Speech Rule Engine calls a box `enclosed with box`, which is longer and has no sourced short form. `boxed` follows `crossed out`.
- MathCAT opens a base with `quantity` in English and French and `größe` in German. The endings are composed for Math Motif.
- French ClearSpeak has `avec … dessus` and `avec … dessous`. Math Motif takes the adverbs `au-dessus` and `en dessous`, which it has for the arrows over a base.
- MathCAT's English name of an "!" that is no factorial is `exclamation point`. The Speech Rule Engine's is `exclamation mark`, which British listeners know too. Neither project has a Spanish name for it: both say `factorial`.
- Math Motif adds no `if` to the condition of a case, because authors often write one.

### Root indices

SRE [number maps][S-en-numbers] and the language-specific number functions provide digit names and ordinals. English [S-en-number-code] supplies `first`, `fourth` through `tenth`; French [S-fr-number-code] supplies `première` and the `-ième` forms, including `cinquième` and `neuvième`; German [S-de-number-code] supplies `erste`, `siebte`, `achte` and the regular forms. Spanish [S-es-numbers] `onesOrdinals` supplies the feminine forms directly. Italian [S-it-numbers] `onesOrdinals` plus [S-it-number-code] `wordOrdinal` with gender `f` supplies `prima` through `decima`.

MathCAT's [French root rule][M-fr-root-rules] orders `racine` before the ordinal; its [fixtures][M-fr-roots] `ordinal_root` and `simple_mi_root` support that order and `n-ième`. Its [German fixture][M-de-roots] `variable_root_index_uses_german_ordinal_suffix` supports `n-te`. SRE's [German][S-de-root-tests] `HighRoot012` supports the numeric `vierte Wurzel aus` core. SRE's [Italian][S-it-root-tests] `HighRoot012` and `HighRoot015` support `radice quarta di` and `radice n-esima di`, including `fine radice`. Math Motif omits the optional French/German article and retains its existing explicit root ending and punctuation policy; these are documented adaptations, not fixture equality.

The Spanish [MathCAT root rule][M-es-simple] places the ordinal before `raíz` and follows it with `de`, as in `cuarta raíz de x`. MathCAT's [Spanish definitions][M-es-definitions] supply masculine forms. Math Motif uses SRE's feminine ordinals to agree with `raíz`. The variable branch uses the English `-th` ending, and the sources provide no matching Spanish ordinal for `n`. The reader uses the explicit form `raíz de índice n de x fin de raíz` for this case and the same template for compound indices.

### Digits and punctuation

**Digit and punctuation names** are accepted from each locale's number map: [English][S-en-numbers], [French][S-fr-numbers], [German][S-de-numbers], [Spanish][S-es-numbers], [Italian][S-it-numbers]. French `zéro` retains normal orthography rather than SRE's unaccented `zero`. Each locale's `math_symbols.json` entries U+002C, U+002E, U+003A and U+003B provide punctuation names; French colon/semicolon hyphens retain normal orthography. German uses SRE's `Strichpunkt`. English uses MathCAT's [U+002E `point`][M-en-unicode] name, without adopting its context-dependent pronunciation logic. The U+0020 space names come from the whitespace maps: [English][S-en-space], [French][S-fr-space], [German][S-de-space], [Spanish][S-es-space], [Italian][S-it-space]. Reading numeric cells individually and announcing coordinates is Math Motif's structural policy; the component vocabulary is sourced.

### Evidence by construct

| Accepted wording | Evidence and limits |
| --- | --- |
| Accent and symbol names in the table above, including Italian caron | Actual accent rules/fixtures where available; otherwise explicit symbol-name evidence applied to the established accent template. Equivalent spacing/combining aliases share a name. |
| Underbar and brace names | Exact SRE underbar actions or enclosure labels and U+23DE/U+23DF maps in [Accents and braces](#accents-and-braces). |
| Bounded ordinal roots | Upstream root templates, numeric ordinal rules and root fixtures; Spanish `n` deliberately falls back to the explicit index phrase. |
| Positional multiscript labels | Exact SRE labels, including French `indice droite` / `exposant droite`; compound closing phrases remain adaptations requiring the limited review below. |
| Digit and punctuation names | SRE number/whitespace/symbol maps and MathCAT's English `point` name; literal character naming is a structural policy, not a claim about decimal or grouping intent. |
| Ordinary French vowel elision | The Canadian language guide supports the grammar. Its application to mathematical letter tokens is a separate joining policy below. |

## Remaining human review

Review complete utterances in English, French, German, Spanish and Italian. The following descriptions and joining policies lack a matching complete upstream reading. Native-speaker review and voice validation remain open.

- **Elementary-math narration.** Stack and working-row introductions and endings; signed logical column coordinates; alignment; full-width and endpoint line descriptions; all ten long-division frame descriptions. The wording should communicate presentation geometry without implying an arithmetic interpretation.
- **Carry and borrow descriptions.** The combined category label; compass locations; which column digit is struck; direction-specific and simultaneous crossouts; the order of these details. Assess regional carry and borrow terminology in context, including Spanish alternatives and the German line and prime distinctions. Presentation MathML does not say whether an annotation is a carry or a borrow.
- **Scoped compositions.** Positional compound-script endings, arbitrary compound-index descriptions and combined lower and upper accent descriptions. Check that listeners can tell where nested operands end and which base or script each label describes.
- **Further symbols and accents.** The wordings marked **R** in [the table](#further-symbols-and-accents), whether ∥ and ⊥ are told apart as a listener expects, and primes before subscripts.
- **Labels, binomials and strikes.** The wordings marked **R** in [the table](#labels-binomials-and-strikes), whether a label after its equation is heard as one, and whether the endings of binomials, stacks and strikes are recognized.
- **Blanks.** The words marked **R** in [the table](#blanks), and whether a listener hears one as something to fill in.
- **Equations, cases, boxes and what is over a base.** The wordings marked **R** in [the table](#equations-cases-boxes-and-what-is-over-a-base), whether cases and conditions are heard as such, and whether what is over and under a base is told apart.
- **French formula joining.** Elision before vowel-letter variables and before arbitrary author text whose spelling does not establish pronunciation. Normal-word elision is already sourced; review mathematical letter-name conventions and regional differences instead of reopening the general grammar rule.

### Review material

[Generate the review packet](developer-guide.md#testing-custom-vocabularies) to see 97 examples with MathML inputs, rendered images, readings and case-specific questions. Send a reviewer the standalone `review-<language>.html` file for their language. It includes the readings, concealed context with embedded images, and a response template. It opens in a browser without a repository or separate images. The [Rust vocabularies](../src/core/src/speech) and [Swift providers](../src/bindings/apple/Sources/MathMotif/Speech) contain the corresponding templates.

| Case IDs | Review focus |
| --- | --- |
| S | Stacks, signed columns, alignment and lines |
| C | Carries and borrows, including all eight locations and four strike styles |
| D | Ten long-division frames with zero, one or several working rows |
| P | Compound-script corners, nesting, compound indices and combined accents |
| F | French letter names, author text, joining controls, roots and limits |
| Y | Symbols and accents without a source, the places of ∥, ⊥ and ∘, and primes with subscripts |
| B | Equation labels, binomial coefficients, stacks without a line, and strikes |
| E | Lines of equations, cases, conditions under an operator, boxes, and what is over and under a base |

[SpeechStructureTests](../tests/apple/SpeechStructureTests.swift) and [MultiscriptSpeechTests](../tests/apple/MultiscriptSpeechTests.swift) supply the parsed examples the packet draws on.

### Reviewer checklist

1. State your language, region or teaching convention, and attribution (or an agreed anonymous one).
2. Read or listen to each selected utterance and paraphrase it before seeing the intended structure and image.
3. Check whether the positions, struck digit, frame geometry and expression boundaries can be recovered. Assess regional terminology and the complete phrase order.
4. Record **accept**, **revise**, **unclear** or **not reviewed** for each case ID. For a revision, give the complete replacement utterance and the reason.
5. List unresolved or unreviewed cases explicitly. Keep voice and screen-reader observations separate from the linguistic verdict.

A partial review is useful. A review by an AI system does not count.

### Finding reviewers

General translators are a poor fit, because the questions concern how carrying and borrowing are taught in each country, German line and prime terms, and how French speaks variable names. The best reviewers are native speakers who teach mathematics or read it with a screen reader. The MathCAT and Speech Rule Engine communities, which maintain locale files for these same languages, are natural places to ask. Two independent reviewers per language help; where they disagree, it is usually a regional difference to record.

### Completion criteria

- Record the reviewed examples, language and region, reviewer attribution (or an agreed anonymous one), and the accepted wording or corrections for each scope item.
- Incorporate corrections into the vocabularies, the parsed regression expectations and this audit, preserving structural behavior and traversal budgets.
- Where practical, listen with host voices and screen-reader users, and record platform, voice and findings separately from the translation review.
- Mark wording as human-reviewed only when that review actually took place, and keep any remaining language, regional or usability limitations explicit.

## Multiscript labels

The [MathML 3 paired-slot definition](https://www.w3.org/TR/MathML3/chapter3.html#presm.mmultiscripts) places subscripts before superscripts in each pair and orders both pair lists left to right in an LTR context. Thus right pairs go outward from the base, and left pairs go toward it. Math Motif reads the base, right pairs, then left pairs, preserving source order within each side. Silent `none` elements occupy slots; `mprescripts` starts the left subscript slot. This source-order policy avoids buffering or revisiting children and retains the bounded speech traversal budgets. All pairs receive explicit side and kind labels, including those beyond upstream special-case counts.

### Pinned vocabulary and fixture evidence

MathCAT's `default` rule tagged `mmultiscripts` in each language's `SharedRules/default.yaml` distinguishes subscript and superscript, skips `none`, and reads the base, prescripts, then postscripts. Its limited positional special cases and its prescript-first order are not copied. The `shared.rs::tensor_mmultiscripts` fixture exercises alternating occupied/empty slots across four right pairs:

- English [rules][M-en-scripts] and [fixture][M-en-test] supply `subscript` / `superscript`.
- French [rules][M-fr-scripts] and [fixture][M-fr-test] supply `indice` / `exposant`. SRE's `leftSubscriptVerbose` and `leftSuperscriptVerbose` [S-fr-script] directly supply `indice gauche` / `exposant gauche`. ClearSpeak `right-sub` / `right-super` [S-fr-roots] supply `indice droite` / `exposant droite`.
- German [rules][M-de-scripts] and [fixture][M-de-test] use `Index` / `Hochstellung`. Math Motif instead adopts SRE's `left-sub` / `left-super` and `right-sub` / `right-super` ClearSpeak action labels [S-de-roots], including `linker unterer Index` / `linker oberer Index` and their explicit right counterparts.
- Spanish [rules][M-es-scripts] retain English `subscript` / `superscript` strings. The [tensor fixture][M-es-test] explicitly calls `test_prefs("en", ...)`, so it is structural evidence only. SRE's Spanish `MS.SUBSCRIPT` / `MS.SUPERSCRIPT` [S-es-messages] supply `subíndice` / `superíndice`. Its prefix actions `leftsub`, `leftsuper`, `rightsub`, `rightsuper` [S-es-prefix] directly supply all four complete positional labels adopted here.
- MathCAT has no Italian directory at this revision. SRE's Italian `MS.SUBSCRIPT` / `MS.SUPERSCRIPT` [S-it-messages] supply `pedice` / `apice`. Its prefix actions `leftsub`, `leftsuper`, `rightsub`, `rightsuper` [S-it-prefix] directly supply all four complete positional labels adopted here.

SRE's `mathspeak_tensors.json::PartialTensorABCD_default` fixtures also provide actual four-slot utterances in [English][S-en-tensors], [French][S-fr-tensors], [German][S-de-tensors], [Spanish][S-es-tensors] and [Italian][S-it-tensors]. French explicitly uses left `indice gauche` / `exposant gauche`; Spanish and Italian confirm their subscript/superscript nouns in complete readings. German Mathspeak uses `Index` / `hoch`, so the more positional German wording is adopted from ClearSpeak rules instead. These SRE fixtures read left slots, base, then right slots and use a baseline announcement; Math Motif deliberately keeps its base-first source order and explicit side labels. The fixture comparison does not claim identical utterances.

The complete four-corner templates and reading order are in the [speech guide](user-guide.md#multiscripts). Compound expressions close with language-specific subscript/superscript endings (German uses `Ende Index` for both). These closing phrases are Math Motif compositions, following its existing explicit fraction, power and radical closure policy; they are not claimed as complete upstream utterances. A selected single token through `semantics` or `maction` stays simple. A nested multiscript closes before its next outer partner, so the outer side labels can be interpreted without guessing where the nested expression ends.

The positional labels have direct source support. The composed endings are part of [Remaining human review](#remaining-human-review).

## Regression coverage and attribution

[SpeechStructureTests](../tests/apple/SpeechStructureTests.swift) covers positional geometry, division frames, accents, strikes, primes, root ordinals, elision and truncation. Speech and drawing use the same selected child for `maction` and `semantics`.

`MultiscriptSpeechTests` checks parsed formulas in all five languages, every combination of occupied/empty corners, five pairs on each side, empty pairs, the adapted tensor fixture, incomplete partners and repeated markers, compound/nested expressions, selected simple tokens, silent expressions, regional/script language tags and whole-language fallback. `SpeechBoundsRegressionTests` checks the last allowed positional script, depth and UTF-16 cutoffs, and the absence of dangling labels.

[SpeechWordingTests](../tests/apple/SpeechWordingTests.swift) covers language tags, spacing and combining accent aliases, underbars, braces, roots, ∂ and ∮ in context, and strict versus non-strict French comparisons. These tests verify the chosen readings. Assessing linguistic quality requires human review.

Selected names and test expectations are adapted; neither upstream engine is a runtime dependency. See [third-party notices](licenses/THIRD_PARTY_NOTICES.md) for the retained MIT and Apache licenses, copyright notices and SRE NOTICE. The notices also retain the German fixtures' ETH Zurich sponsorship and the Italian fixtures' TextHelp acknowledgment. Apps distributing the compiled speech material must include the [license and attribution copies](licenses/THIRD_PARTY_NOTICES.md#redistributing-mathmotif).

[M-fr-test]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/tests/Languages/fr/shared.rs
[M-de-test]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/tests/Languages/de/shared.rs
[M-fr-unicode]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/fr/unicode.yaml
[M-de-unicode]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/de/unicode.yaml
[M-es-unicode]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/es/unicode.yaml
[M-fr-full]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/fr/unicode-full.yaml
[M-de-full]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/de/unicode-full.yaml
[M-es-full]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/es/unicode-full.yaml
[M-fr-roots]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/tests/Languages/fr/ClearSpeak/mroot.rs
[M-de-roots]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/tests/Languages/de/ClearSpeak/mroot.rs
[M-es-simple]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/es/SimpleSpeak_Rules.yaml
[S-fr-symbols]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/fr/symbols/math_symbols.json
[S-de-symbols]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/de/symbols/math_symbols.json
[S-es-symbols]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/es/symbols/math_symbols.json
[S-it-symbols]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/symbols/math_symbols.json
[S-fr-alphabet]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/fr/messages/alphabets.json
[S-de-alphabet]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/de/messages/alphabets.json
[S-es-alphabet]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/es/messages/alphabets.json
[S-it-alphabet]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/messages/alphabets.json
[S-de-actions]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/de/rules/mathspeak_german_actions.json
[S-es-actions]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/es/rules/mathspeak_spanish_actions.json
[S-it-actions]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/rules/mathspeak_italian_actions.json
[S-de-adornments]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/de/clearspeak/clearspeak_part3_adornments.json
[S-it-adornments]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/it/clearspeak/clearspeak_part3_adornments.json
[S-en-clearspeak]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/en/rules/clearspeak_english_actions.json
[S-fr-roots]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/fr/rules/clearspeak_french_actions.json
[S-de-roots]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/de/rules/clearspeak_german_actions.json
[S-it-roots]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/rules/clearspeak_italian_actions.json
[S-fr-script]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/ts/speech_rules/mathspeak_french_util.ts
[S-it-messages]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/messages/messages.json
[S-bar-input]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/input/clearspeak/clearspeak_part3_adornments.json

[M-en-scripts]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/en/SharedRules/default.yaml
[M-fr-scripts]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/fr/SharedRules/default.yaml
[M-de-scripts]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/de/SharedRules/default.yaml
[M-es-scripts]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/es/SharedRules/default.yaml
[M-en-test]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/tests/Languages/en/shared.rs
[M-es-test]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/tests/Languages/es/shared.rs
[S-es-messages]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/es/messages/messages.json

[S-en-tensors]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/en/mathspeak/mathspeak_tensors.json
[S-fr-tensors]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/fr/mathspeak/mathspeak_tensors.json
[S-de-tensors]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/de/mathspeak/mathspeak_tensors.json
[S-es-tensors]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/es/mathspeak/mathspeak_tensors.json
[S-it-tensors]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/it/mathspeak/mathspeak_tensors.json

[S-es-prefix]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/es/rules/prefix_spanish_actions.json
[S-it-prefix]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/rules/prefix_italian_actions.json

[S-en-numbers]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/en/messages/numbers.json

[S-en-number-code]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/ts/l10n/numbers/numbers_en.ts

[S-en-delimiters]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/en/symbols/math_delimiters.json

[S-en-space]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/en/symbols/math_whitespace.json

[S-fr-numbers]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/fr/messages/numbers.json

[S-fr-number-code]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/ts/l10n/numbers/numbers_fr.ts

[S-fr-delimiters]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/fr/symbols/math_delimiters.json

[S-fr-space]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/fr/symbols/math_whitespace.json

[S-de-numbers]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/de/messages/numbers.json

[S-de-number-code]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/ts/l10n/numbers/numbers_de.ts

[S-de-delimiters]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/de/symbols/math_delimiters.json

[S-de-space]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/de/symbols/math_whitespace.json

[S-es-numbers]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/es/messages/numbers.json

[S-es-number-code]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/ts/l10n/numbers/numbers_es.ts

[S-es-delimiters]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/es/symbols/math_delimiters.json

[S-es-space]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/es/symbols/math_whitespace.json

[S-it-numbers]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/messages/numbers.json

[S-it-number-code]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/ts/l10n/numbers/numbers_it.ts

[S-it-delimiters]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/symbols/math_delimiters.json

[S-it-space]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/symbols/math_whitespace.json

[S-en-actions]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/en/rules/mathspeak_english_actions.json

[S-fr-actions]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/fr/rules/mathspeak_french_actions.json

[S-fr-messages]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/fr/messages/messages.json

[S-it-latin]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/mathmaps/it/symbols/latin-lower-single-accent.json

[S-de-root-tests]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/de/clearspeak/clearspeak_roots.json

[S-it-root-tests]: https://github.com/Speech-Rule-Engine/speech-rule-engine/blob/28cac44da8eba13bce646823183e959d6d943e79/testsuite/expected/it/clearspeak/clearspeak_roots.json

[M-fr-root-rules]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/fr/ClearSpeak_Rules.yaml

[M-en-unicode]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/en/unicode.yaml

[M-es-definitions]: https://github.com/daisy/MathCAT/blob/85c89a37073d6efdb08efba5765dd69c7efddaf9/Rules/Languages/es/definitions.yaml

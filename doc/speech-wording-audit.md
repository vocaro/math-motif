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
- **French formula joining.** Elision before vowel-letter variables and before arbitrary author text whose spelling does not establish pronunciation. Normal-word elision is already sourced; review mathematical letter-name conventions and regional differences instead of reopening the general grammar rule.

### Review material

[Generate the review packet](developer-guide.md#testing-custom-vocabularies) to see 54 examples with MathML inputs, rendered images, readings and case-specific questions. Send a reviewer the standalone `review-<language>.html` file for their language. It includes the readings, concealed context with embedded images, and a response template. It opens in a browser without a repository or separate images. The [Rust vocabularies](../src/core/src/speech) and [Swift providers](../src/bindings/apple/Sources/MathMotif/Speech) contain the corresponding templates.

| Case IDs | Review focus |
| --- | --- |
| S | Stacks, signed columns, alignment and lines |
| C | Carries and borrows, including all eight locations and four strike styles |
| D | Ten long-division frames with zero, one or several working rows |
| P | Compound-script corners, nesting, compound indices and combined accents |
| F | French letter names, author text, joining controls, roots and limits |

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

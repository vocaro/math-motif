using System;
using System.Collections.Generic;
using System.Collections.Frozen;
using System.Linq;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace MathMotif;

/// <summary>A spoken reading of a formula and the language it is written in.</summary>
/// <param name="Text">What is read.</param>
/// <param name="Language">
/// The actual selected BCP 47 vocabulary tag, including a supported region, script or variant.
/// Unsupported locales use the base language or a whole-reading English fallback ("en"). Literal author
/// text may use a different language; it is never translated.
/// </param>
/// <param name="ExceededLimit">
/// The bound on untrusted input that the formula is past, the first that was met, when the reading leaves out
/// some of it. <c>null</c> for a reading of the whole formula.
/// </param>
public sealed record MathReading(string Text, string Language, MathLimit? ExceededLimit = null)
{
    /// <summary>The built-in base languages, as BCP 47 tags. See <see cref="SupportedLocales"/> for variants.</summary>
    public static IReadOnlyList<string> Languages { get; } = Array.AsReadOnly(new[] { "en", "fr", "de", "es", "it" });

    /// <summary>All built-in language and variant tags.</summary>
    public static IReadOnlyList<string> SupportedLocales => MathVocabularyCatalog.Standard.Languages;
}

/// <summary>The four corners of an <c>mmultiscripts</c> base, independent of reading order.</summary>
public enum MathScriptPosition
{
    RightSubscript,
    RightSuperscript,
    LeftSubscript,
    LeftSuperscript,
}

/// <summary>
/// The phrases a vocabulary composes: the parts that each is given, already read, then what
/// <c>number</c> and <c>flag</c> are. They are zero and false for the others. A part is empty where the
/// formula leaves it out or the bounds do. The order is the core's <c>MMLPhrase</c>.
/// </summary>
public enum MathPhrase
{
    /// <summary>Any number of parts to join, such as a row's. Leave empty ones out.</summary>
    Join,

    /// <summary>The accent's word and its base. <c>flag</c>: the word goes before the base.</summary>
    Accent,

    /// <summary><c>number</c>: the column, which may be negative.</summary>
    Column,

    /// <summary>The alignment's word. <c>number</c>: which it is, from 0 for <see cref="MathWord.AlignmentLeft"/>.</summary>
    Alignment,

    /// <summary>The radicand and the index's ordinal.</summary>
    OrdinalRoot,

    /// <summary>The numerator and the denominator. <c>flag</c>: both are single tokens.</summary>
    Fraction,
    Squared,
    Cubed,

    /// <summary>The base. <c>number</c>: how many primes.</summary>
    Primed,

    /// <summary>The base and the exponent. <c>flag</c>: the exponent is a single token.</summary>
    Power,

    /// <summary>The base and the script.</summary>
    Subscripted,

    /// <summary>The radicand. <c>flag</c>: it is more than a single token, so say where it ends.</summary>
    SquareRoot,
    CubeRoot,

    /// <summary>The radicand and the index.</summary>
    Root,

    /// <summary>The base and the script.</summary>
    Under,
    Over,

    /// <summary>The base, the lower limit and the upper limit.</summary>
    Limits,

    /// <summary>The script. <c>number</c>: a <see cref="MathScriptPosition"/>, by its place among them. <c>flag</c>: it is a single token.</summary>
    Script,

    /// <summary><c>number</c>: how many rows.</summary>
    Table,

    /// <summary><c>number</c>: which row of a table or stack, from 1.</summary>
    Row,

    /// <summary><c>number</c>: how many rows of digits.</summary>
    Stack,

    /// <summary>The carries or borrows over a row, joined.</summary>
    Carries,

    /// <summary>The carry.</summary>
    CrossedOut,

    /// <summary><c>number</c>: how many rows of working.</summary>
    LongDivision,
    Divisor,
    Dividend,
    Result,

    // A vocabulary need not have those from here on. Where it returns an empty text for one, the reading says it
    // in the vocabulary's other phrases.

    /// <summary><c>number</c>: which line of several equations, from 1. If empty, <see cref="Row"/> is read.</summary>
    EquationLine,

    /// <summary>The label of an equation, without the parentheses around it. If empty, the label alone is read.</summary>
    Label,

    /// <summary>The upper and the lower part of a binomial coefficient. <c>flag</c>: both are single tokens, and nothing follows that could be heard as part of them. If empty, a <see cref="Fraction"/> in parentheses is read.</summary>
    Binomial,

    /// <summary>The upper and the lower part of a stack without a line or parentheses. <c>flag</c>: as for <see cref="Binomial"/>. If empty, a <see cref="Fraction"/> is read.</summary>
    Above,

    /// <summary>What is struck out. <c>flag</c>: it is a single token, and nothing follows that could be heard as part of it. If empty, the content alone is read.</summary>
    Struck,

    /// <summary>What has a box around it. <c>flag</c>: as for <see cref="Struck"/>. If empty, the content alone is read.</summary>
    Boxed,

    /// <summary>The cases of a definition by cases, joined, each after its <see cref="CaseLine"/>, without the brace before them. <c>number</c>: how many. <c>flag</c>: nothing follows them in the formula. If empty, a <see cref="Table"/> after the brace is read.</summary>
    Cases,

    /// <summary><c>number</c>: which case, from 1. If empty, <see cref="Row"/> is read.</summary>
    CaseLine,

    /// <summary>Two or more conditions under an operator, with a comma between each. If empty, the conditions alone are read.</summary>
    Conditions,

    /// <summary>A base of more than one part that a brace, or what is over or under it, belongs to. If empty, the base alone is read.</summary>
    Quantity,

    /// <summary>The base and the script over it, which is neither a limit nor an accent. If empty, <see cref="Over"/> is read.</summary>
    WithAbove,

    /// <summary>The base and the script under it, likewise. If empty, <see cref="Under"/> is read.</summary>
    WithBelow,
}

/// <summary>The words a vocabulary has one by one. The order is the core's <c>MMLWord</c>.</summary>
public enum MathWord
{
    // The symbols, as `speech::Symbols` has them.
    Plus, Minus, PlusOrMinus, MinusOrPlus, Times, DividedBy, Slash, Equals, NotEqual, Less, Greater,
    LessOrEqual, GreaterOrEqual, Approximately, Equivalent, Similar, Proportional, RightArrow,
    LeftArrow, Implies, IfAndOnlyIf, Element, NotElement, Subset, SubsetOrEqual, Union,
    Intersection, Sum, Product, Integral, ContourIntegral, Partial, Nabla, SquareRoot, Prime,
    DoublePrime, Factorial, Percent, Degrees, Infinity, OpenParen, CloseParen, OpenBracket,
    CloseBracket, OpenBrace, CloseBrace, VerticalBar, DoubleVerticalBar, OpenAngle, CloseAngle,
    Ellipsis, ForAll, Exists, Not, And, Or,

    // Accents, over or under a base.
    AccentHat, AccentTilde, AccentBar, AccentUnderbar, AccentDot, AccentDoubleDot, AccentVector,
    AccentCheck, AccentBreve, AccentOverbrace, AccentUnderbrace,

    // Zero to nine.
    Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,

    // The characters of a number.
    Point, Comma, Space, Colon, Semicolon,

    // Elementary math: introductions to a column and to the alignment, an `msline` as wide as its stack, and a row of carries.
    Column, Alignment, FullWidth, CarriesOrBorrows,

    // The alignments of a stack.
    AlignmentLeft, AlignmentCenter, AlignmentRight, AlignmentDecimalPoint,

    // Where a carry stands.
    LocationWest, LocationNorthWest, LocationNorth, LocationNorthEast, LocationEast,
    LocationSouthEast, LocationSouth, LocationSouthWest,

    // How a carry strikes out its digit.
    StrikeUpwardDiagonal, StrikeDownwardDiagonal, StrikeVertical, StrikeHorizontal,

    // The notations of a long division, by `longdivstyle`.
    FrameLeftTop, FrameStackedRightRight, FrameMediumStackedRightRight, FrameShortStackedRightRight,
    FrameRightTop, FrameLeftSlashRight, FrameLeftParenRight, FrameColonRightEqualsRight,
    FrameStackedLeftLeft, FrameStackedLeftLineTop,

    // The end of a stack, an `msline`, a column or row with nothing in it, and the end of a long division.
    EndStack, Line, Blank, EndLongDivision,

    // More symbols. A vocabulary may leave out any of these: the symbol is then read as it is written.
    Parallel, Perpendicular, Bottom, Top, Congruent, AsymptoticallyEqual, MuchLess, MuchGreater,
    MapsTo, LeftRightArrow, UpArrow, DownArrow, EmptySet, SetMinus, Superset, SupersetOrEqual,
    ProperSubset, CircledPlus, CircledTimes, Composed, BigUnion, BigIntersection, DirectSum,
    Coproduct, DoubleIntegral, TripleIntegral, HBar, ScriptL, RealPart, ImaginaryPart, Aleph, Angle,
    LeftFloor, RightFloor, LeftCeiling, RightCeiling, Proves, Models, Therefore, Because, Dagger,
    Precedes, Succeeds, VerticalEllipsis, DiagonalEllipsis,

    /// <summary>What "!" is over, under or beside a base, where it is no <see cref="Factorial"/>.</summary>
    ExclamationMark,

    // More accents, over a base. A vocabulary may leave out any of these: the accent is then read as any other
    // script over the base is.
    AccentAcute, AccentGrave, AccentRing, AccentLeftArrow, AccentLeftRightArrow,

    // How many words there are.
}

/// <summary>
/// One language's way of reading a formula aloud. The speaker walks the tree and hands each construct's
/// spoken parts to <see cref="Compose"/>, so every language puts its own words in its own order: "x
/// squared" is "x au carré", "x vector" is "vecteur x". Nothing here is optional but the words
/// that <see cref="MathWord"/> says may be left out: a language that lacked another would otherwise borrow one in the
/// middle of a reading. doc/user-guide.md#custom-vocabularies says what a vocabulary must supply.
/// </summary>
public interface IMathVocabulary
{
    /// <summary>BCP 47 tag of the language: a language, and perhaps a script, a region and variants.</summary>
    string Language { get; }

    /// <summary>Every <see cref="MathWord"/>. A vocabulary with one missing or empty is left out of a catalog, except for those from <see cref="MathWord.Parallel"/> on: a symbol or accent of these without a word is read as it is written.</summary>
    IReadOnlyDictionary<MathWord, string> Words { get; }

    /// <summary>The accents, of the words that begin with <c>Accent</c>, that are said before their base.</summary>
    IReadOnlySet<MathWord> AccentsBefore => new HashSet<MathWord>();

    /// <summary>Ordinals for the roots of indices: "4" to "fourth". An index without one is read by <see cref="MathPhrase.Root"/>. A vocabulary with an empty ordinal is left out of a catalog.</summary>
    IReadOnlyDictionary<string, string> OrdinalRoots => new Dictionary<string, string>();

    /// <summary>
    /// Composes a phrase of parts that are already read, as long in proportion as they are. Any thread
    /// may call it, and several at once. It must not read the formula again or translate author text.
    /// An exception ends the reading, which throws it to its caller.
    /// </summary>
    string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag);
}

/// <summary>Inherits every word and composition from an explicit base. Override Compose for regional phrases.</summary>
public class MathRegionalVocabulary : IMathVocabulary
{
    private readonly IMathVocabulary source;
    public string Language { get; }
    public IReadOnlyDictionary<MathWord, string> Words { get; }
    public virtual IReadOnlySet<MathWord> AccentsBefore { get; }
    public virtual IReadOnlyDictionary<string, string> OrdinalRoots { get; }

    public MathRegionalVocabulary(string language, IMathVocabulary source, IReadOnlyDictionary<MathWord, string>? words = null)
    {
        this.source = source ?? throw new ArgumentNullException(nameof(source));
        Language = language;
        var inherited = new Dictionary<MathWord, string>(source.Words);
        if (words != null)
            foreach (var pair in words) inherited[pair.Key] = pair.Value;
        Words = new System.Collections.ObjectModel.ReadOnlyDictionary<MathWord, string>(inherited);
        AccentsBefore = source.AccentsBefore.ToFrozenSet();
        OrdinalRoots = new System.Collections.ObjectModel.ReadOnlyDictionary<string, string>(new Dictionary<string, string>(source.OrdinalRoots));
    }

    public virtual string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag) =>
        source.Compose(phrase, parts, number, flag);
}

/// <summary>A complete built-in vocabulary selected by its exact supported tag.</summary>
public sealed unsafe class MathBuiltInVocabulary : IMathVocabulary
{
    public string Language { get; }
    public IReadOnlyDictionary<MathWord, string> Words { get; }
    public IReadOnlySet<MathWord> AccentsBefore { get; }
    public IReadOnlyDictionary<string, string> OrdinalRoots { get; }

    public MathBuiltInVocabulary(string language)
    {
        Language = language;
        using var arena = new Arena();
        MMLString tag = arena.Add(language);
        var all = Enum.GetValues<MathWord>();
        MMLString* words = arena.Allocate<MMLString>(all.Length);
        uint before = 0;
        if (!Native.mml_builtin_words(tag, words, &before)) throw new ArgumentException("Unknown built-in vocabulary", nameof(language));
        var names = new Dictionary<MathWord, string>();
        foreach (MathWord word in all) names[word] = Native.Read(words[(int)word]);
        Words = new System.Collections.ObjectModel.ReadOnlyDictionary<MathWord, string>(names);
        var accents = new HashSet<MathWord>();
        for (int bit = 0; bit < MathVocabularyCatalog.Accents.Length; bit++)
            if ((before & (1u << bit)) != 0) accents.Add(MathVocabularyCatalog.Accents[bit]);
        AccentsBefore = accents.ToFrozenSet();
        var ordinals = new Dictionary<string, string>();
        for (nuint index = 0;; index++)
        {
            MMLOrdinal ordinal = Native.mml_builtin_ordinal(tag, index);
            if (ordinal.Index.Length == 0) break;
            ordinals.Add(Native.Read(ordinal.Index), Native.Read(ordinal.Name));
        }
        OrdinalRoots = new System.Collections.ObjectModel.ReadOnlyDictionary<string, string>(ordinals);
    }

    public string Compose(MathPhrase phrase, IReadOnlyList<string> parts, long number, bool flag)
    {
        if (!Enum.IsDefined(phrase)) return "";
        using var arena = new Arena();
        MMLString* texts = arena.Allocate<MMLString>(parts.Count);
        for (int index = 0; index < parts.Count; index++) texts[index] = arena.Add(parts[index]);
        MMLText* result = Native.mml_builtin_compose(arena.Add(Language), (uint)phrase, texts, (nuint)parts.Count, number, flag ? (byte)1 : (byte)0);
        try { return Native.Read(Native.mml_text_string(result)); }
        finally { Native.mml_text_free(result); }
    }
}

/// <summary>The core's catalog, freed with this.</summary>
internal sealed unsafe class CatalogHandle : SafeHandle
{
    public CatalogHandle() : base(IntPtr.Zero, true)
    {
    }

    public override bool IsInvalid => handle == IntPtr.Zero;

    protected override bool ReleaseHandle()
    {
        Native.mml_catalog_free((MMLCatalog*)handle);
        return true;
    }
}

/// <summary>
/// Immutable, per-call vocabulary selection. Custom entries precede the built-ins; the first complete
/// entry for a canonical tag wins. There is no mutable process-wide registration. Vocabularies are
/// trusted code: keep generated output bounded by the spoken operands.
/// </summary>
/// <remarks>
/// Invalid tags and incomplete vocabularies are ignored, allowing selection to fall back before the
/// tree is read. Tags support language, optional script and region, and BCP 47 variants. Extensions are
/// voice preferences, not independent vocabularies; they are stripped from requested locales.
/// </remarks>
public sealed unsafe class MathVocabularyCatalog
{
    /// <summary>The core's catalog, freed after this object is. <c>null</c> for the built-in vocabularies alone.</summary>
    internal CatalogHandle? Handle { get; }

    /// <summary>Whether a vocabulary of a host's can be called: a reading then runs on a thread of <see cref="DeepThreads"/>.</summary>
    internal bool HasCustomVocabularies { get; }

    /// <summary>Actual voice tags of the selectable complete vocabularies, in registration order.</summary>
    public IReadOnlyList<string> Languages { get; }

    // Before `Standard`, whose construction needs it.
    private static readonly int Words = Enum.GetValues<MathWord>().Length;

    // In the order of their bits in the C interface.
    internal static readonly MathWord[] Accents = Enum.GetValues<MathWord>().Where(word => word is
        (>= MathWord.AccentHat and <= MathWord.AccentUnderbrace) or (>= MathWord.AccentAcute and <= MathWord.AccentLeftRightArrow)).ToArray();

    /// <summary>The built-in vocabularies alone.</summary>
    public static MathVocabularyCatalog Standard { get; } = new(Array.Empty<IMathVocabulary>());

    public MathVocabularyCatalog(IReadOnlyList<IMathVocabulary> vocabularies)
    {
        ArgumentNullException.ThrowIfNull(vocabularies);
        int count = vocabularies.Count;
        MMLCatalog* catalog = null;
        if (count > 0)
        {
            // Everything a vocabulary says is read first: a property that throws leaves nothing behind.
            var languages = new string[count];
            var words = new string[count][];
            var accents = new uint[count];
            var ordinals = new List<KeyValuePair<string, string>>[count];
            for (int index = 0; index < count; index++)
            {
                IMathVocabulary vocabulary = vocabularies[index];
                languages[index] = vocabulary.Language ?? "";
                IReadOnlyDictionary<MathWord, string> given = vocabulary.Words;
                words[index] = new string[Words];
                for (int word = 0; word < Words; word++) words[index][word] = given != null && given.TryGetValue((MathWord)word, out string? text) ? text ?? "" : "";
                IReadOnlySet<MathWord>? before = vocabulary.AccentsBefore;
                // Bit 0 for the first accent, bit 1 for the next.
                for (int bit = 0; bit < Accents.Length; bit++)
                {
                    if (before != null && before.Contains(Accents[bit])) accents[index] |= 1u << bit;
                }
                ordinals[index] = new List<KeyValuePair<string, string>>(vocabulary.OrdinalRoots ?? new Dictionary<string, string>());
            }

            using var arena = new Arena();
            MMLVocabulary* natives = arena.Allocate<MMLVocabulary>(count);
            for (int index = 0; index < count; index++)
            {
                MMLString* texts = arena.Allocate<MMLString>(Words);
                for (int word = 0; word < Words; word++) texts[word] = arena.Add(words[index][word]);
                MMLOrdinal* names = arena.Allocate<MMLOrdinal>(ordinals[index].Count);
                for (int ordinal = 0; ordinal < ordinals[index].Count; ordinal++)
                {
                    names[ordinal] = new MMLOrdinal { Index = arena.Add(ordinals[index][ordinal].Key), Name = arena.Add(ordinals[index][ordinal].Value) };
                }
                natives[index] = new MMLVocabulary
                {
                    Language = arena.Add(languages[index]),
                    Words = texts,
                    AccentsBefore = accents[index],
                    Ordinals = names,
                    OrdinalCount = (nuint)ordinals[index].Count,
                    // The core calls `Release` once, also for a vocabulary that it leaves out.
                    Context = (void*)GCHandle.ToIntPtr(GCHandle.Alloc(vocabularies[index])),
                    Compose = &ComposeCallback,
                    Release = &ReleaseCallback,
                };
            }
            catalog = Native.mml_catalog_new(natives, (nuint)count);
        }
        if (catalog != null)
        {
            Handle = new CatalogHandle();
            Marshal.InitHandle(Handle, (IntPtr)catalog);
            HasCustomVocabularies = true;
        }
        var tags = new List<string>();
        nuint known = Native.mml_catalog_language_count(catalog);
        for (nuint index = 0; index < known; index++) tags.Add(Native.Read(Native.mml_catalog_language(catalog, index)));
        Languages = tags.AsReadOnly();
    }

    [UnmanagedCallersOnly]
    private static void ReleaseCallback(void* context)
    {
        try
        {
            GCHandle.FromIntPtr((IntPtr)context).Free();
        }
        catch
        {
            // Nothing may cross back into the core.
        }
    }

    /// <summary>
    /// What a composition of the reading that this thread is making threw. A vocabulary may read another
    /// formula, on a thread of its own, so a thread makes one reading at a time.
    /// </summary>
    [ThreadStatic]
    private static ExceptionDispatchInfo? failure;

    /// <summary>The exception of the reading that this thread has just made, if a composition threw one.</summary>
    internal static ExceptionDispatchInfo? TakeFailure()
    {
        ExceptionDispatchInfo? taken = failure;
        failure = null;
        return taken;
    }

    [UnmanagedCallersOnly]
    private static void ComposeCallback(void* context, int phrase, MMLString* parts, nuint partCount, long number, byte flag, MMLText* result)
    {
        // Nothing is composed after a failure, which ends the reading.
        if (failure != null) return;
        try
        {
            var vocabulary = (IMathVocabulary)GCHandle.FromIntPtr((IntPtr)context).Target!;
            var said = new string[(int)partCount];
            for (int index = 0; index < said.Length; index++) said[index] = Native.Read(parts[index]);
            // The library has the phrases of this assembly, which `Native.CheckCounts` holds it to, so another number is a defect.
            if (!Enum.IsDefined((MathPhrase)phrase)) throw new ArgumentOutOfRangeException(nameof(phrase));
            string composed = vocabulary.Compose((MathPhrase)phrase, said, number, flag != 0);
            byte[] bytes = Encoding.UTF8.GetBytes(composed ?? "");
            if (bytes.Length == 0) return;
            fixed (byte* data = bytes) Native.mml_text_append(result, new MMLString { Data = data, Length = (nuint)bytes.Length });
        }
        catch (Exception exception)
        {
            // Nothing may cross back into the core.
            failure = ExceptionDispatchInfo.Capture(exception);
        }
    }
}

/// <summary>
/// Threads with 16 MB of stack, for work that the core must not continue on a stack of its own: managed
/// code cannot run on one (on Windows, a fiber). A thread is kept for the next work for ten seconds.
/// </summary>
internal static class DeepThreads
{
    private const int StackSize = 16 << 20;
    private const int IdleMilliseconds = 10_000;

    /// <summary>Those that wait for work, the last one to finish at the end. Also the lock of the list.</summary>
    private static readonly List<Worker> Idle = new();

    /// <summary>
    /// What <paramref name="work"/> returns or throws, on such a thread, with the caller's execution
    /// context. Work that calls this again gets another thread, so none waits for itself.
    /// </summary>
    public static T Run<T>(Func<T> work)
    {
        T result = default!;
        ExceptionDispatchInfo? failure = null;
        ExecutionContext? context = ExecutionContext.Capture();
        // Not disposed: the thread may still be in `Set` when this one goes on, and it holds no handle.
        var done = new ManualResetEventSlim();
        void Job()
        {
            try
            {
                if (context == null) result = work();
                else ExecutionContext.Run(context, _ => result = work(), null);
            }
            catch (Exception caught)
            {
                failure = ExceptionDispatchInfo.Capture(caught);
            }
        }

        Worker? worker = null;
        lock (Idle)
        {
            if (Idle.Count > 0)
            {
                worker = Idle[^1];
                Idle.RemoveAt(Idle.Count - 1);
            }
        }
        if (worker != null) worker.Post(Job, done);
        else Worker.Start(Job, done);
        done.Wait();
        failure?.Throw();
        return result;
    }

    private sealed class Worker
    {
        private readonly SemaphoreSlim posted = new(0);
        private Action? job;
        private ManualResetEventSlim? done;

        public static void Start(Action job, ManualResetEventSlim done)
        {
            var worker = new Worker { job = job, done = done };
            // In the background, so that one that waits for work does not keep the process.
            var thread = new Thread(worker.Work, StackSize) { IsBackground = true, Name = "MathMotif reader" };
            // The work brings its own execution context.
            thread.UnsafeStart();
        }

        public void Post(Action job, ManualResetEventSlim done)
        {
            this.job = job;
            this.done = done;
            posted.Release();
        }

        private void Work()
        {
            while (true)
            {
                job!();
                ManualResetEventSlim finished = done!;
                // Nothing of the last work's is kept while this waits.
                job = null;
                done = null;
                bool isKept;
                lock (Idle)
                {
                    isKept = Idle.Count < Environment.ProcessorCount;
                    if (isKept) Idle.Add(this);
                }
                finished.Set();
                finished = null!;
                if (!isKept) return;
                if (posted.Wait(IdleMilliseconds)) continue;
                lock (Idle)
                {
                    if (Idle.Remove(this)) return;
                }
                // Someone took it from the list meanwhile, and is about to post.
                posted.Wait();
            }
        }
    }
}

internal static unsafe class MathSpeech
{
    public static MathReading Read(MathMLNode node, string locale, MathVocabularyCatalog vocabularies, IReadOnlyDictionary<string, string>? blanks = null)
    {
        using Tree tree = Tree.From(node);
        IntPtr root = (IntPtr)tree.Root;
        MathLimit? exceeded = tree.Exceeded;
        // The core may go on with a stack of its own where a thread has little left, and a vocabulary
        // of a host's is managed code.
        MathReading reading = vocabularies.HasCustomVocabularies
            ? DeepThreads.Run(() => ReadOn(root, locale, vocabularies, blanks))
            : ReadOn(root, locale, vocabularies, blanks);
        return exceeded == null ? reading : reading with { ExceededLimit = exceeded };
    }

    private static MathReading ReadOn(IntPtr root, string locale, MathVocabularyCatalog vocabularies, IReadOnlyDictionary<string, string>? blanks)
    {
        using var arena = new Arena();
        int count = blanks?.Count ?? 0;
        MMLBlank* words = arena.Allocate<MMLBlank>(count);
        if (blanks != null)
        {
            int next = 0;
            foreach (var pair in blanks)
            {
                if (next < count) words[next++] = new MMLBlank { Id = arena.Add(pair.Key), Words = arena.Add(pair.Value ?? "") };
            }
        }
        MMLText* language = null;
        MMLString exceeded = default;
        MMLText* text = Native.mml_node_read_with_blanks((MMLNode*)root, arena.Add(locale), (MMLCatalog*)(vocabularies.Handle?.DangerousGetHandle() ?? IntPtr.Zero), words, (nuint)count, &language, &exceeded);
        GC.KeepAlive(vocabularies);
        ExceptionDispatchInfo? failure = MathVocabularyCatalog.TakeFailure();
        if (failure != null)
        {
            Native.mml_text_free(text);
            Native.mml_text_free(language);
            failure.Throw();
        }
        if (text == null)
        {
            Native.mml_text_free(language);
            return new MathReading("", "en");
        }
        string said = Native.Take(text);
        string spoken = Native.Take(language);
        return new MathReading(said, spoken, Native.Limit(Native.Read(exceeded)));
    }
}

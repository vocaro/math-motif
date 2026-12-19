using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using MathMLMotif;

namespace MathMLMotif.Tests;

/// <summary>Opt-in timings of the C# package using the same workload as the other platform probes.</summary>
internal static class PackageProbe
{
    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentThread();

    [DllImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetThreadTimes(IntPtr thread, out long created, out long exited, out long kernel, out long user);

    private static long CpuNanoseconds()
    {
        if (!GetThreadTimes(GetCurrentThread(), out _, out _, out long kernel, out long user))
            throw new InvalidOperationException("GetThreadTimes failed");
        return (kernel + user) * 100;
    }

    private static long WallNanoseconds(long start) => (long)((Stopwatch.GetTimestamp() - start) * (1e9 / Stopwatch.Frequency));

    private static object Memory()
    {
        using var process = Process.GetCurrentProcess();
        return new { residentBytes = process.WorkingSet64, peakResidentBytes = process.PeakWorkingSet64 };
    }

    private static (T, long) FirstCall<T>(Func<T> action)
    {
        long start = Stopwatch.GetTimestamp();
        T result = action();
        return (result, WallNanoseconds(start));
    }

    private static object Measure(string formula, string work, string result, long firstCall, int count, int rounds, Action action)
    {
        for (int i = 0; i < Math.Max(count / 5, 1); i++) action();
        var cpu = new List<double>();
        var wall = new List<double>();
        for (int round = 0; round < rounds; round++)
        {
            long startWall = Stopwatch.GetTimestamp(), startCpu = CpuNanoseconds();
            for (int i = 0; i < count; i++) action();
            cpu.Add((CpuNanoseconds() - startCpu) / 1e6);
            wall.Add(Stopwatch.GetElapsedTime(startWall).TotalMilliseconds);
        }
        var calls = new List<long>();
        for (int i = 0; i < Math.Min(count, 1000); i++)
        {
            long start = Stopwatch.GetTimestamp();
            action();
            calls.Add(WallNanoseconds(start));
        }
        return new { thread = "main thread", stackBytes = 0, formula, work, result, cpuMilliseconds = cpu,
                     wallMilliseconds = wall, callNanoseconds = calls, firstCallNanoseconds = firstCall };
    }

    private static object[] ConcurrentLayouts(List<MathMLNode> nodes, MathStyle style, int count)
    {
        float[] widths = nodes.Select(node => { using var layout = new MathLayout(node, style); return layout.Width; }).ToArray();
        int total = count * nodes.Count;
        return new[] { 1, 4 }.Select(workers =>
        {
            long start = Stopwatch.GetTimestamp();
            Task.WaitAll(Enumerable.Range(0, workers).Select(worker => Task.Run(() =>
            {
                for (int index = worker; index < total; index += workers)
                {
                    int formula = index % nodes.Count;
                    using var layout = new MathLayout(nodes[formula], style);
                    if (layout.Width != widths[formula]) throw new InvalidOperationException("concurrent layout changed");
                }
            })).ToArray());
            return (object)new { workers, calls = total, wallNanoseconds = WallNanoseconds(start) };
        }).ToArray();
    }

    public static int Run(string[] args)
    {
        if (!OperatingSystem.IsWindows() || args.Length != 4)
            throw new ArgumentException("usage on Windows: --probe FORMULAS FONT COUNT ROUNDS");
        int count = int.Parse(args[2], CultureInfo.InvariantCulture), rounds = int.Parse(args[3], CultureInfo.InvariantCulture);
        if (count <= 0 || rounds <= 0) throw new ArgumentException("count and rounds must be positive");
        var memoryBefore = Memory();
        var style = new MathStyle(20) { FontFile = args[1] };
        var rows = new List<object>();
        var nodes = new List<MathMLNode>();
        foreach (string line in File.ReadLines(args[0]))
        {
            string[] formula = line.Split('\t', 2);
            string name = formula[0];
            string text = formula[1];
            byte[] markup = text.StartsWith("<?xml", StringComparison.Ordinal) && text.Contains("encoding=\"ISO-8859-1\"", StringComparison.Ordinal)
                ? Encoding.Latin1.GetBytes(text) : Encoding.UTF8.GetBytes(text);
            var (node, parseTime) = FirstCall(() => MathMLNode.Parse(markup));
            nodes.Add(node);
            var (layout, layoutTime) = FirstCall(() => new MathLayout(node, style));
            using var keep = layout;
            rows.Add(Measure(name, "parse", node.Name, parseTime, count, rounds, () => MathMLNode.Parse(markup)));
            string metrics = FormattableString.Invariant($"{layout.Width:F3} wide, {layout.Ascent:F3} above, {layout.Descent:F3} below");
            rows.Add(Measure(name, "layout", metrics, layoutTime, count, rounds, () => { using var fresh = new MathLayout(node, style); }));
            var (reading, readingTime) = FirstCall(() => node.AccessibilityDescription);
            rows.Add(Measure(name, "reading", reading, readingTime, count, rounds, () => _ = node.AccessibilityDescription));
            int width = (int)Math.Ceiling(layout.Width) + 8, height = (int)Math.Ceiling(layout.Ascent + layout.Descent) + 8;
            byte[] Render() => layout.Render(width, height, 4, 4 + layout.Ascent, 1, MathColor.White);
            var (_, renderTime) = FirstCall(Render);
            rows.Add(Measure(name, "render", $"{width}x{height}", renderTime, count, rounds, () => Render()));
        }
        if (rows.Count == 0) throw new InvalidOperationException("empty formula workload");
        var concurrentLayouts = ConcurrentLayouts(nodes, style, count);
        var report = new { platform = "Windows C#", system = Environment.OSVersion.VersionString,
                           simulator = new { architecture = RuntimeInformation.ProcessArchitecture.ToString() },
                           fontSize = 20, count, rounds, rows, memoryBefore, memoryAfter = Memory(), concurrentLayouts };
        Console.WriteLine("PROBE_JSON " + JsonSerializer.Serialize(report));
        return 0;
    }
}

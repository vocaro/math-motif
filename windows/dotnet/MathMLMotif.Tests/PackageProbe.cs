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

    private static object Measure(string formula, string work, string result, int count, int rounds, Action action)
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
            calls.Add((Stopwatch.GetTimestamp() - start) * 1_000_000_000 / Stopwatch.Frequency);
        }
        return new { thread = "main thread", stackBytes = 0, formula, work, result, cpuMilliseconds = cpu,
                     wallMilliseconds = wall, callNanoseconds = calls };
    }

    public static int Run(string[] args)
    {
        if (!OperatingSystem.IsWindows() || args.Length != 4)
            throw new ArgumentException("usage on Windows: --probe FORMULAS FONT COUNT ROUNDS");
        int count = int.Parse(args[2], CultureInfo.InvariantCulture), rounds = int.Parse(args[3], CultureInfo.InvariantCulture);
        if (count <= 0 || rounds <= 0) throw new ArgumentException("count and rounds must be positive");
        var style = new MathStyle(20) { FontFile = args[1] };
        var rows = new List<object>();
        foreach (string line in File.ReadLines(args[0]))
        {
            string[] formula = line.Split('\t', 2);
            string name = formula[0];
            byte[] markup = Encoding.UTF8.GetBytes(formula[1]);
            var node = MathMLNode.Parse(markup);
            using var layout = new MathLayout(node, style);
            rows.Add(Measure(name, "parse", node.Name, count, rounds, () => MathMLNode.Parse(markup)));
            string metrics = FormattableString.Invariant($"{layout.Width:F3} wide, {layout.Ascent:F3} above, {layout.Descent:F3} below");
            rows.Add(Measure(name, "layout", metrics, count, rounds, () => { using var fresh = new MathLayout(node, style); }));
            rows.Add(Measure(name, "reading", node.AccessibilityDescription, count, rounds, () => _ = node.AccessibilityDescription));
            int width = (int)Math.Ceiling(layout.Width) + 8, height = (int)Math.Ceiling(layout.Ascent + layout.Descent) + 8;
            rows.Add(Measure(name, "render", $"{width}x{height}", count, rounds, () =>
                layout.Render(width, height, 4, 4 + layout.Ascent, 1, MathColor.White)));
        }
        if (rows.Count == 0) throw new InvalidOperationException("empty formula workload");
        var report = new { platform = "Windows C#", system = Environment.OSVersion.VersionString,
                           simulator = new { architecture = RuntimeInformation.ProcessArchitecture.ToString() },
                           fontSize = 20, count, rounds, rows };
        Console.WriteLine("PROBE_JSON " + JsonSerializer.Serialize(report));
        return 0;
    }
}

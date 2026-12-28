using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using MathMotif;
using MathMotif.Tests;

// Each public method marked [Test] of a class here is run, and the program exits nonzero if one failed.
// The tests that need Windows are skipped elsewhere. With --panics it runs PanicTests, and otherwise the others:
// those need a library of their own.

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
NativeLibrary.SetDllImportResolver(typeof(MathMLNode).Assembly, Support.ResolveNativeLibrary);

if (args.Length > 0 && args[0] == "--probe") return PackageProbe.Run(args[1..]);

int passed = 0, skipped = 0;
var failures = new List<string>();
bool isForPanics = args.Length > 0 && args[0] == "--panics";
var pattern = args.Length > 0 && !isForPanics ? args[0] : null;
foreach (Type type in Assembly.GetExecutingAssembly().GetTypes().Where(type => type.IsClass && type.IsPublic && (type == typeof(PanicTests)) == isForPanics).OrderBy(type => type.Name))
{
    foreach (MethodInfo method in type.GetMethods(BindingFlags.Public | BindingFlags.Instance | BindingFlags.DeclaredOnly).OrderBy(method => method.Name))
    {
        TestAttribute? test = method.GetCustomAttribute<TestAttribute>();
        if (test == null) continue;
        string name = $"{type.Name}.{method.Name}";
        if (pattern != null && !name.Contains(pattern, StringComparison.OrdinalIgnoreCase)) continue;
        if (test.WindowsOnly && !OperatingSystem.IsWindows())
        {
            skipped++;
            continue;
        }
        try
        {
            method.Invoke(Activator.CreateInstance(type), null);
            passed++;
        }
        catch (TargetInvocationException failure)
        {
            failures.Add($"{name}: {failure.InnerException}");
        }
    }
}

foreach (string failure in failures) Console.Error.WriteLine($"FAILED {failure}");
Console.WriteLine($"{passed} passed, {failures.Count} failed, {skipped} skipped (Windows only)");
return failures.Count == 0 ? 0 : 1;

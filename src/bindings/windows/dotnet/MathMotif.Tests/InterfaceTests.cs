using System.Reflection;
using MathMotif;

namespace MathMotif.Tests;

public class InterfaceTests
{
    private static readonly Type Native = typeof(MathMLNode).Assembly.GetType("MathMotif.Native", throwOnError: true)!;

    private static uint Expected =>
        (uint)Native.GetField("InterfaceVersion", BindingFlags.NonPublic | BindingFlags.Static)!.GetRawConstantValue()!;

    private static void CheckInterface(uint version) =>
        Native.GetMethod("CheckInterface", BindingFlags.NonPublic | BindingFlags.Static)!.Invoke(null, new object[] { version });

    [Test]
    public void TheLoadedLibraryHasTheInterfaceOfTheseDeclarations()
    {
        object version = Native.GetMethod("mml_abi_version", BindingFlags.Public | BindingFlags.Static)!.Invoke(null, null)!;
        Check.Equal(Expected, (uint)version);
        CheckInterface((uint)version);
    }

    [Test]
    public void ALibraryWithAnotherInterfaceIsRefusedByBothNumbers()
    {
        uint other = Expected + 41;
        try
        {
            CheckInterface(other);
        }
        catch (TargetInvocationException failure) when (failure.InnerException is InvalidOperationException refusal)
        {
            Check.True(refusal.Message.Contains($"has version {other} of its C interface") && refusal.Message.Contains($"needs version {Expected}."));
            return;
        }
        Check.True(false);
    }
}

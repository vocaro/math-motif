using System.Runtime.InteropServices;

namespace MathMotif.Tests;

/// <summary>
/// A Direct2D render target of a host's own, on a bitmap in memory, with the settings that
/// <see cref="MathLayout.Render"/> draws with. Its methods are called by their places in the interfaces.
/// </summary>
internal sealed unsafe class RenderTarget : IDisposable
{
    [StructLayout(LayoutKind.Sequential)]
    private struct Properties
    {
        public int Type, Format, AlphaMode;
        public float DpiX, DpiY;
        public int Usage, MinimumLevel;
    }

    private static readonly Guid Direct2DFactory = new("06152247-6f50-465a-9245-118bfd3b6007");
    private static readonly Guid ImagingFactory = new("ec5ec8a9-c395-4314-9c77-54d7a935ff70");
    private static readonly Guid ImagingFactoryClass = new("cacaf262-9370-4615-a13b-9f5539da4c0a");
    private static readonly Guid PremultipliedBgra = new("6fddc324-4e03-4bfe-b185-3d77768dc910");
    private static readonly Guid Unknown = new("00000000-0000-0000-c000-000000000046");

    [DllImport("d2d1", ExactSpelling = true)]
    private static extern int D2D1CreateFactory(int type, in Guid interfaceId, void* options, out IntPtr factory);

    [DllImport("ole32", ExactSpelling = true)]
    private static extern int CoInitializeEx(void* reserved, uint concurrency);

    [DllImport("ole32", ExactSpelling = true)]
    private static extern void CoUninitialize();

    [DllImport("ole32", ExactSpelling = true)]
    private static extern int CoCreateInstance(in Guid classId, void* outer, uint context, in Guid interfaceId, out IntPtr instance);

    private readonly int width, height;
    private readonly bool hasStarted;
    private readonly IntPtr imaging, direct, bitmap, target, unknown;

    /// <summary>The <c>ID2D1RenderTarget</c>.</summary>
    public IntPtr Pointer => target;

    /// <summary>The same object by its <c>IUnknown</c>.</summary>
    public IntPtr AsUnknown => unknown;

    /// <summary>The bitmap, which is no render target.</summary>
    public IntPtr Bitmap => bitmap;

    public RenderTarget(int width, int height)
    {
        (this.width, this.height) = (width, height);
        hasStarted = CoInitializeEx(null, 0) >= 0;
        try
        {
            Succeed(CoCreateInstance(ImagingFactoryClass, null, 1, ImagingFactory, out imaging));
            Guid format = PremultipliedBgra;
            IntPtr made;
            // IWICImagingFactory::CreateBitmap, with WICBitmapCacheOnLoad.
            Succeed(((delegate* unmanaged[Stdcall]<IntPtr, uint, uint, Guid*, int, IntPtr*, int>)Method(imaging, 17))(imaging, (uint)width, (uint)height, &format, 2, &made));
            bitmap = made;
            Succeed(D2D1CreateFactory(0, Direct2DFactory, null, out direct));
            // Drawn in software, as DXGI_FORMAT_B8G8R8A8_UNORM with the colors multiplied by the alpha.
            var properties = new Properties { Type = 1, Format = 87, AlphaMode = 1, DpiX = 96, DpiY = 96 };
            // ID2D1Factory::CreateWicBitmapRenderTarget.
            Succeed(((delegate* unmanaged[Stdcall]<IntPtr, IntPtr, Properties*, IntPtr*, int>)Method(direct, 13))(direct, bitmap, &properties, &made));
            target = made;
            Succeed(Marshal.QueryInterface(target, Unknown, out unknown));
        }
        catch
        {
            Dispose();
            throw;
        }
    }

    /// <summary>What <paramref name="draw"/> draws over white, with each unit <paramref name="scale"/> pixels, as <see cref="MathLayout.Render"/> returns it.</summary>
    public byte[] Draw(float scale, Action draw)
    {
        ((delegate* unmanaged[Stdcall]<IntPtr, void>)Method(target, 48))(target); // BeginDraw
        try
        {
            float* white = stackalloc float[] { 1, 1, 1, 1 };
            ((delegate* unmanaged[Stdcall]<IntPtr, float*, void>)Method(target, 47))(target, white); // Clear
            ((delegate* unmanaged[Stdcall]<IntPtr, int, void>)Method(target, 34))(target, 2); // SetTextAntialiasMode, to grayscale
            float* matrix = stackalloc float[] { scale, 0, 0, scale, 0, 0 };
            ((delegate* unmanaged[Stdcall]<IntPtr, float*, void>)Method(target, 30))(target, matrix); // SetTransform
            draw();
        }
        finally
        {
            Succeed(((delegate* unmanaged[Stdcall]<IntPtr, ulong*, ulong*, int>)Method(target, 49))(target, null, null)); // EndDraw
        }
        var pixels = new byte[4 * width * height];
        fixed (byte* place = pixels)
        {
            // IWICBitmapSource::CopyPixels.
            Succeed(((delegate* unmanaged[Stdcall]<IntPtr, void*, uint, uint, byte*, int>)Method(bitmap, 7))(bitmap, null, (uint)(4 * width), (uint)pixels.Length, place));
        }
        return pixels;
    }

    public void Dispose()
    {
        foreach (IntPtr owned in new[] { unknown, target, bitmap, direct, imaging })
        {
            if (owned != IntPtr.Zero) Marshal.Release(owned);
        }
        if (hasStarted) CoUninitialize();
    }

    private static void* Method(IntPtr instance, int index) => (*(void***)instance)[index];

    private static void Succeed(int result) => Marshal.ThrowExceptionForHR(result);
}

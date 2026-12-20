using System.Drawing.Imaging;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using MathMotif;

record Formula(string Title, bool Display, MathMLNode Node)
{
    public override string ToString() => Title;

    public static Formula[] Load() => File.ReadAllLines(Path.Combine(AppContext.BaseDirectory, "formulas.tsv"))
        .Select(line => line.Split('\t', 3))
        .Select(fields => new Formula(fields[0], fields[1] == "display", MathMLNode.Parse(Encoding.UTF8.GetBytes(fields[2]))))
        .ToArray();

    public MathStyle Style(bool useFont) => new(28)
    {
        IsDisplay = Display,
        FontFile = useFont ? Path.Combine(AppContext.BaseDirectory, "STIXTwoMath.otf") : null,
        ImageProvider = Image,
    };

    private static MathImage? Image(string source)
    {
        if (source != "diamond") return null;
        var pixels = new byte[24 * 24 * 4];
        for (int y = 0; y < 24; y++)
        for (int x = 0; x < 24; x++)
        {
            if (Math.Abs(2*x - 23) + Math.Abs(2*y - 23) > 22) continue;
            int i = (y * 24 + x) * 4;
            pixels[i] = 153; pixels[i + 1] = 102; pixels[i + 3] = 255;
        }
        return new MathImage(pixels, 24, 24, 96, MathImagePixelFormat.PremultipliedBgra, new SizeF(28, 28));
    }
}

static class Program
{
    [STAThread]
    public static int Main(string[] args)
    {
        if (args.Length is 2 or 3 && args[0] == "--renderings")
            return RenderingProbe.Write(args[1], args.Length == 3 ? args[2] : null);
        if (args.Length is 2 or 3 && args[0] == "--font-comparison")
            return RenderingProbe.WriteFontComparison(args[1], args.Length == 3 ? args[2] : null);
        Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
        Application.EnableVisualStyles();
        var formulas = Formula.Load();
        if (formulas.Length == 0) return 1;
        if (args.Contains("--smoke"))
        {
            foreach (Formula formula in formulas)
            {
                using var layout = new MathLayout(formula.Node, formula.Style(false), 180);
                var pixels = layout.Render(512, 512, 2, layout.Ascent + 2, 1, MathColor.White);
                if (layout.Width <= 0 || pixels.All(value => value == 255) || string.IsNullOrEmpty(formula.Node.GetAccessibilityDescription(CultureInfo.GetCultureInfo("en-GB")).Text)) return 1;
            }
            return 0;
        }
        Application.Run(new Gallery(formulas));
        return 0;
    }
}

static class RenderingProbe
{
    public static int WriteFontComparison(string directory, string? font)
    {
        Directory.CreateDirectory(directory);
        if (font != null && !File.Exists(font)) throw new FileNotFoundException("Math comparison font", font);
        var examples = new (string Name, string Latex, float Size)[]
        {
            ("quadratic", @"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}", 56),
            ("nested", @"\frac{a_i^2 + \frac{b_j}{c_k}}{\sqrt{1+x^2}}", 36),
            ("large-operator", @"\sum_{i=1}^{n} \frac{x_i^2}{1+x_i^2}", 56),
        };
        foreach (var (name, latex, size) in examples)
        {
            var node = MathMLNode.ParseLatex(latex);
            using var layout = new MathLayout(node, new MathStyle(size) { FontFile = font, IsDisplay = true });
            if (!WriteLayout(directory, name, layout)) return 1;
        }
        return 0;
    }

    public static int Write(string directory, string? font)
    {
        Directory.CreateDirectory(directory);
        foreach (string line in File.ReadAllLines(Path.Combine(AppContext.BaseDirectory, "rendering-probe.tsv")))
        {
            var fields = line.Split('\t', 2);
            var node = MathMLNode.Parse(Encoding.UTF8.GetBytes(fields[1]));
            using var layout = new MathLayout(node, new MathStyle(56) { FontFile = font });
            if (!WriteLayout(directory, fields[0], layout)) return 1;
        }
        return 0;
    }

    private static bool WriteLayout(string directory, string name, MathLayout layout)
    {
        int width = checked((int)Math.Ceiling(layout.Width) + 48);
        int height = checked((int)Math.Ceiling(layout.Ascent + layout.Descent) + 48);
        var pixels = layout.Render(width, height, 24, 24 + (float)Math.Ceiling(layout.Ascent), 1, MathColor.White);
        if (pixels.All(value => value == 255)) return false;
        using var bitmap = FormulaBitmap.Create(width, height, pixels);
        bitmap.Save(Path.Combine(directory, name + ".png"), ImageFormat.Png);
        return true;
    }
}

static class FormulaBitmap
{
    public static Bitmap Create(int width, int height, byte[] pixels)
    {
        var bitmap = new Bitmap(width, height, PixelFormat.Format32bppPArgb);
        var data = bitmap.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.WriteOnly, bitmap.PixelFormat);
        try
        {
            for (int y = 0; y < height; y++) Marshal.Copy(pixels, y * width * 4, data.Scan0 + y * data.Stride, width * 4);
        }
        finally { bitmap.UnlockBits(data); }
        return bitmap;
    }
}

sealed class Gallery : Form
{
    public Gallery(Formula[] formulas)
    {
        Text = "Math Motif Gallery";
        ClientSize = new Size(680, 500);
        AutoScaleMode = AutoScaleMode.Dpi;
        MinimumSize = new Size(280, 420);
        var chooser = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, AccessibleName = "Choose formula", Width = 230, DropDownWidth = 230 };
        chooser.Items.AddRange(formulas);
        var language = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, AccessibleName = "Spoken description language", Width = 230, DropDownWidth = 230 };
        language.Items.AddRange(["System language", "English (UK)", "French"]);
        var font = new CheckBox { Text = "Use STIX Two Math", AutoSize = true, Enabled = File.Exists(Path.Combine(AppContext.BaseDirectory, "STIXTwoMath.otf")) };
        var view = new FormulaView { Dock = DockStyle.Fill, AccessibleRole = AccessibleRole.Graphic };
        var reading = new TextBox { Dock = DockStyle.Bottom, Height = 90, Multiline = true, ReadOnly = true, ScrollBars = ScrollBars.Vertical, AccessibleName = "Spoken formula" };
        var toolbar = new FlowLayoutPanel { Dock = DockStyle.Top, AutoSize = true, WrapContents = true, Padding = new Padding(8) };
        var languageGroup = new FlowLayoutPanel { AutoSize = true, FlowDirection = FlowDirection.TopDown, WrapContents = false };
        languageGroup.Controls.AddRange([new Label { Text = "Spoken description language", AutoSize = true }, language]);
        toolbar.Controls.AddRange([chooser, languageGroup, font]);
        Controls.Add(view);
        Controls.Add(reading);
        Controls.Add(toolbar);
        chooser.SelectedIndex = 0;
        language.SelectedIndex = 0;
        void Update()
        {
            if (chooser.SelectedItem is not Formula formula) return;
            var locale = language.SelectedIndex switch
            {
                1 => CultureInfo.GetCultureInfo("en-GB"),
                2 => CultureInfo.GetCultureInfo("fr"),
                _ => CultureInfo.CurrentUICulture,
            };
            var spoken = formula.Node.GetAccessibilityDescription(locale);
            reading.Text = $"{spoken.Language}: {spoken.Text}";
            // The custom graphic has an accessible formula name; the native edit control
            // additionally gives the full reading to screen readers and keyboard users.
            view.AccessibleName = spoken.Text;
            view.ShowFormula(formula, font.Checked);
        }
        chooser.SelectedIndexChanged += (_, _) => Update();
        language.SelectedIndexChanged += (_, _) => Update();
        font.CheckedChanged += (_, _) => Update();
        Update();
    }
}

sealed class FormulaView : Control
{
    private Formula? formula;
    private bool useFont;
    private MathLayout? layout;
    private float prefixWidth;
    private float textAscent;
    private const float PaddingDip = 12;
    public FormulaView() { DoubleBuffered = true; BackColor = Color.White; }

    public void ShowFormula(Formula value, bool selectedFont)
    {
        formula = value;
        useFont = selectedFont;
        Rebuild();
    }

    private Font PrefixFont(float scale) => new("Segoe UI", 28 * scale, GraphicsUnit.Pixel);
    private void Rebuild()
    {
        layout?.Dispose();
        layout = null;
        if (formula == null || Width <= 0) return;
        float scale = DeviceDpi / 96f;
        using var graphics = CreateGraphics();
        using var font = PrefixFont(scale);
        using var format = new StringFormat(StringFormat.GenericTypographic) { FormatFlags = StringFormatFlags.MeasureTrailingSpaces };
        prefixWidth = formula.Display ? 0 : graphics.MeasureString("Let  ", font, PointF.Empty, format).Width / scale;
        textAscent = 28f * font.FontFamily.GetCellAscent(font.Style) / font.FontFamily.GetEmHeight(font.Style);
        layout = new MathLayout(formula.Node, formula.Style(useFont), Math.Max(1, Width / scale - 2 * PaddingDip - prefixWidth));
        Invalidate();
    }
    protected override void OnResize(EventArgs e) { base.OnResize(e); Rebuild(); }
    protected override void OnDpiChangedAfterParent(EventArgs e) { base.OnDpiChangedAfterParent(e); Rebuild(); }

    protected override void OnPaint(PaintEventArgs e)
    {
        base.OnPaint(e);
        if (layout == null || formula == null) return;
        float scale = DeviceDpi / 96f;
        float baseline = PaddingDip + Math.Max(layout.Ascent, textAscent);
        float x = formula.Display ? Math.Max(PaddingDip, (Width / scale - layout.Width) / 2) : PaddingDip + prefixWidth;
        // Direct2D renders into a premultiplied BGRA buffer at the window's physical pixel scale.
        int width = Math.Max(1, Width), height = Math.Max(1, Height);
        var pixels = layout.Render(width, height, x, baseline, scale, MathColor.White);
        using var bitmap = FormulaBitmap.Create(width, height, pixels);
        e.Graphics.DrawImageUnscaled(bitmap, 0, 0);
        if (!formula.Display)
        {
            using var font = PrefixFont(scale);
            using var format = new StringFormat(StringFormat.GenericTypographic);
            e.Graphics.DrawString("Let  ", font, Brushes.Black, PaddingDip * scale, (baseline - textAscent) * scale, format);
        }
    }
    protected override void Dispose(bool disposing)
    {
        if (disposing) layout?.Dispose();
        base.Dispose(disposing);
    }
}

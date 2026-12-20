// A Win32 window using a Direct2D HWND render target and native accessible controls.
#include <windows.h>
#include <d2d1.h>
#include <dwrite.h>
#include <wrl/client.h>
#include <algorithm>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>
#include "math_motif.hpp"

namespace mm = math_motif;
using Microsoft::WRL::ComPtr;
namespace fs = std::filesystem;

struct Formula { std::wstring title; bool display; mm::Node node; };

std::wstring wide(const std::string &value) {
    if (value.empty()) return {};
    int length = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, value.data(), static_cast<int>(value.size()), nullptr, 0);
    if (!length) throw std::runtime_error("Invalid UTF-8");
    std::wstring result(length, L'\0');
    MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, value.data(), static_cast<int>(value.size()), result.data(), length);
    return result;
}

fs::path appDirectory() {
    std::wstring path(32768, L'\0');
    DWORD count = GetModuleFileNameW(nullptr, path.data(), static_cast<DWORD>(path.size()));
    if (!count || count == path.size()) throw std::runtime_error("Cannot find executable");
    path.resize(count);
    return fs::path(path).parent_path();
}

std::vector<Formula> readGallery() {
    std::ifstream input(appDirectory() / "formulas.tsv", std::ios::binary);
    std::vector<Formula> formulas;
    for (std::string line; std::getline(input, line);) {
        if (!line.empty() && line.back() == '\r') line.pop_back();
        auto first = line.find('\t'), second = line.find('\t', first + 1);
        if (first == std::string::npos || second == std::string::npos) throw std::runtime_error("Invalid gallery");
        formulas.push_back({wide(line.substr(0, first)), line.substr(first + 1, second - first - 1) == "display", mm::Node::parse(line.substr(second + 1))});
    }
    if (formulas.empty()) throw std::runtime_error("Missing gallery");
    return formulas;
}

mm::Style styleFor(const Formula &formula, bool useFont) {
    mm::Style style(28);
    style.is_display = formula.display;
    if (useFont) style.font_file = (appDirectory() / "STIXTwoMath.otf").u8string();
    style.image_provider = [](const std::string &source) -> std::optional<mm::Image> {
        if (source != "diamond") return std::nullopt;
        auto pixels = std::make_shared<std::vector<std::uint8_t>>(24 * 24 * 4);
        for (int y = 0; y < 24; ++y) for (int x = 0; x < 24; ++x) {
            if (std::abs(2*x - 23) + std::abs(2*y - 23) > 22) continue;
            auto i = (y * 24 + x) * 4;
            (*pixels)[i] = 153; (*pixels)[i+1] = 102; (*pixels)[i+3] = 255;
        }
        return mm::Image(pixels, 24, 24, 96, false, mm::Size{28, 28});
    };
    return style;
}

void check(HRESULT hr) { if (FAILED(hr)) throw std::runtime_error("Windows drawing failed"); }

class Gallery {
public:
    explicit Gallery(std::vector<Formula> formulas) : formulas(std::move(formulas)) {
        check(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, factory.GetAddressOf()));
        check(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown **>(write.GetAddressOf())));
        check(write->CreateTextFormat(L"Segoe UI", nullptr, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL, 28, L"en-US", textFormat.GetAddressOf()));
        check(write->CreateTextLayout(L"Let  ", 5, textFormat.Get(), 300, 200, prefix.GetAddressOf()));
    }

    void createControls(HWND window) {
        chooser = CreateWindowW(L"COMBOBOX", L"", WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST, 0, 0, 0, 0, window, reinterpret_cast<HMENU>(1), nullptr, nullptr);
        for (const auto &item : formulas) SendMessageW(chooser, CB_ADDSTRING, 0, reinterpret_cast<LPARAM>(item.title.c_str()));
        SendMessageW(chooser, CB_SETCURSEL, 0, 0);
        languageLabel = CreateWindowW(L"STATIC", L"Spoken description language", WS_CHILD | WS_VISIBLE, 0, 0, 0, 0, window, nullptr, nullptr, nullptr);
        language = CreateWindowW(L"COMBOBOX", L"", WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST, 0, 0, 0, 0, window, reinterpret_cast<HMENU>(2), nullptr, nullptr);
        SendMessageW(language, CB_ADDSTRING, 0, reinterpret_cast<LPARAM>(L"English (UK)"));
        SendMessageW(language, CB_ADDSTRING, 0, reinterpret_cast<LPARAM>(L"French"));
        SendMessageW(language, CB_SETCURSEL, 0, 0);
        font = CreateWindowW(L"BUTTON", L"Use STIX Two Math", WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX, 0, 0, 0, 0, window, reinterpret_cast<HMENU>(3), nullptr, nullptr);
        EnableWindow(font, fs::is_regular_file(appDirectory() / "STIXTwoMath.otf"));
        // The spoken reading lives in a native, focusable read-only edit control.
        // Windows supplies its accessibility provider; assistive technology can read its value.
        readingLabel = CreateWindowW(L"STATIC", L"Spoken formula", WS_CHILD | WS_VISIBLE, 0, 0, 0, 0, window, nullptr, nullptr, nullptr);
        reading = CreateWindowW(L"EDIT", L"", WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | ES_READONLY | ES_MULTILINE | ES_AUTOVSCROLL | WS_VSCROLL,
            0, 0, 0, 0, window, reinterpret_cast<HMENU>(4), nullptr, nullptr);
        for (HWND control : {chooser, languageLabel, language, font, readingLabel, reading}) SendMessageW(control, WM_SETFONT, reinterpret_cast<WPARAM>(GetStockObject(DEFAULT_GUI_FONT)), TRUE);
        update(window);
    }

    void update(HWND window) {
        int index = static_cast<int>(SendMessageW(chooser, CB_GETCURSEL, 0, 0));
        selected = static_cast<size_t>(std::max(index, 0));
        const char *locale = SendMessageW(language, CB_GETCURSEL, 0, 0) == 1 ? "fr" : "en-GB";
        const auto spoken = mm::read(formulas.at(selected).node, locale);
        SetWindowTextW(reading, wide(spoken.text).c_str());
        InvalidateRect(window, nullptr, FALSE);
    }

    void resize(HWND window) {
        RECT bounds{}; GetClientRect(window, &bounds);
        int dpi = GetDpiForWindow(window);
        auto px = [dpi](int dip) { return MulDiv(dip, dpi, 96); };
        int controlWidth = std::min<LONG>(px(230), std::max<LONG>(1, bounds.right - px(24)));
        MoveWindow(chooser, px(12), px(12), controlWidth, px(260), TRUE);
        MoveWindow(languageLabel, px(12), px(44), controlWidth, px(20), TRUE);
        MoveWindow(language, px(12), px(64), controlWidth, px(240), TRUE);
        MoveWindow(font, px(12), px(96), controlWidth, px(28), TRUE);
        int readingY = std::max<LONG>(px(158), bounds.bottom - px(100));
        MoveWindow(readingLabel, px(12), readingY - px(20), px(180), px(20), TRUE);
        MoveWindow(reading, px(12), readingY, std::max(1L, bounds.right - px(24)), px(88), TRUE);
        if (target) { target->SetDpi(static_cast<float>(dpi), static_cast<float>(dpi)); target->Resize(D2D1::SizeU(bounds.right, bounds.bottom)); }
        InvalidateRect(window, nullptr, FALSE);
    }

    void paint(HWND window) {
        RECT bounds{}; GetClientRect(window, &bounds);
        if (!bounds.right || !bounds.bottom) return;
        if (!target) {
            FLOAT dpi = static_cast<FLOAT>(GetDpiForWindow(window));
            check(factory->CreateHwndRenderTarget(D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1::PixelFormat(), dpi, dpi),
                D2D1::HwndRenderTargetProperties(window, D2D1::SizeU(bounds.right, bounds.bottom)), target.GetAddressOf()));
        }
        const auto &formula = formulas.at(selected);
        DWRITE_TEXT_METRICS metrics{}; check(prefix->GetMetrics(&metrics));
        DWRITE_LINE_METRICS line{}; UINT32 count{}; check(prefix->GetLineMetrics(&line, 1, &count));
        float prefixWidth = formula.display ? 0 : metrics.widthIncludingTrailingWhitespace;
        float available = std::max(1.0f, target->GetSize().width - 24 - prefixWidth);
        auto style = styleFor(formula, SendMessageW(font, BM_GETCHECK, 0, 0) == BST_CHECKED);
        mm::Layout layout(formula.node, style, available);
        float baseline = 136 + std::max(layout.ascent(), line.baseline);
        float x = formula.display ? std::max(12.0f, (target->GetSize().width - layout.width()) / 2) : 12 + prefixWidth;
        ComPtr<ID2D1SolidColorBrush> brush;
        check(target->CreateSolidColorBrush(D2D1::ColorF(D2D1::ColorF::Black), brush.GetAddressOf()));
        target->BeginDraw();
        target->Clear(D2D1::ColorF(D2D1::ColorF::White));
        if (!formula.display) target->DrawTextLayout(D2D1::Point2F(12, baseline - line.baseline), prefix.Get(), brush.Get());
        layout.draw(target.Get(), x, baseline);
        HRESULT result = target->EndDraw();
        if (result == D2DERR_RECREATE_TARGET) target.Reset(); else check(result);
    }

private:
    std::vector<Formula> formulas;
    size_t selected = 0;
    HWND chooser{}, languageLabel{}, language{}, font{}, readingLabel{}, reading{};
    ComPtr<ID2D1Factory> factory;
    ComPtr<ID2D1HwndRenderTarget> target;
    ComPtr<IDWriteFactory> write;
    ComPtr<IDWriteTextFormat> textFormat;
    ComPtr<IDWriteTextLayout> prefix;
};

LRESULT CALLBACK windowProc(HWND window, UINT message, WPARAM wparam, LPARAM lparam) {
    if (message == WM_NCCREATE) {
        auto create = reinterpret_cast<CREATESTRUCTW *>(lparam);
        SetWindowLongPtrW(window, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(create->lpCreateParams));
    }
    auto gallery = reinterpret_cast<Gallery *>(GetWindowLongPtrW(window, GWLP_USERDATA));
    try {
        if (gallery) switch (message) {
            case WM_CREATE: gallery->createControls(window); return 0;
            case WM_COMMAND:
                if (((LOWORD(wparam) == 1 || LOWORD(wparam) == 2) && HIWORD(wparam) == CBN_SELCHANGE) ||
                    (LOWORD(wparam) == 3 && HIWORD(wparam) == BN_CLICKED)) gallery->update(window);
                return 0;
            case WM_GETMINMAXINFO: {
                auto info = reinterpret_cast<MINMAXINFO *>(lparam);
                int dpi = GetDpiForWindow(window);
                info->ptMinTrackSize = {MulDiv(280, dpi, 96), MulDiv(420, dpi, 96)};
                return 0;
            }
            case WM_SIZE: gallery->resize(window); return 0;
            case WM_DPICHANGED: {
                auto r = reinterpret_cast<RECT *>(lparam);
                SetWindowPos(window, nullptr, r->left, r->top, r->right-r->left, r->bottom-r->top, SWP_NOZORDER | SWP_NOACTIVATE);
                gallery->resize(window); return 0;
            }
            case WM_PAINT: {
                PAINTSTRUCT paint{}; BeginPaint(window, &paint);
                try { gallery->paint(window); } catch (...) { EndPaint(window, &paint); throw; }
                EndPaint(window, &paint); return 0;
            }
            case WM_DESTROY: PostQuitMessage(0); return 0;
        }
    } catch (const std::exception &) { PostQuitMessage(1); return 0; }
    return DefWindowProcW(window, message, wparam, lparam);
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE, PWSTR command, int show) {
    try {
        auto formulas = readGallery();
        if (std::wstring(command) == L"--smoke") {
            for (const auto &formula : formulas) {
                mm::Layout layout(formula.node, styleFor(formula, false), 180);
                auto pixels = layout.render(512, 512, 2, 2 + layout.ascent(), 1, mm::Color{1,1,1,1});
                if (layout.width() <= 0 || std::all_of(pixels.begin(), pixels.end(), [](std::uint8_t value) { return value == 255; }) || mm::read(formula.node, "en-GB").text.empty()) return 1;
            }
            return 0;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        Gallery gallery(std::move(formulas));
        WNDCLASSW cls{}; cls.lpfnWndProc = windowProc; cls.hInstance = instance; cls.lpszClassName = L"MathMotifGallery"; cls.hCursor = LoadCursorW(nullptr, IDC_ARROW);
        RegisterClassW(&cls);
        HWND window = CreateWindowW(cls.lpszClassName, L"Math Motif Gallery", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 680, 520, nullptr, nullptr, instance, &gallery);
        if (!window) return 1;
        ShowWindow(window, show);
        MSG message{};
        while (GetMessageW(&message, nullptr, 0, 0) > 0) {
            if (!IsDialogMessageW(window, &message)) { TranslateMessage(&message); DispatchMessageW(&message); }
        }
        return static_cast<int>(message.wParam);
    } catch (const std::exception &) { return 1; }
}

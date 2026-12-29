// Saves a picture of a local page as the system's WebKit draws it, and prints WebKit's version.
// Usage: webkit_snapshot page.html picture.png width height
import AppKit
import WebKit

@MainActor final class Snapshot: NSObject, WKNavigationDelegate {
    let target: URL, size: CGSize, view: WKWebView

    init(target: URL, size: CGSize) {
        self.target = target
        self.size = size
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        view = WKWebView(frame: CGRect(origin: .zero, size: size), configuration: configuration)
        super.init()
        view.navigationDelegate = self
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        Task {
            do {
                _ = try await webView.callAsyncJavaScript("await document.fonts.ready", contentWorld: .page)
                // A view without a window draws at the main screen's scale. The snapshot's width is in points.
                let configuration = WKSnapshotConfiguration()
                configuration.snapshotWidth = NSNumber(value: size.width / (NSScreen.main?.backingScaleFactor ?? 1))
                let image = try await webView.takeSnapshot(configuration: configuration)
                guard let pixels = image.cgImage(forProposedRect: nil, context: nil, hints: nil),
                      let data = NSBitmapImageRep(cgImage: pixels).representation(using: .png, properties: [:])
                else { fail("no picture") }
                try data.write(to: target)
                print(Bundle(for: WKWebView.self).infoDictionary?["CFBundleVersion"] as? String ?? "unknown")
                exit(0)
            } catch { fail("\(error)") }
        }
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { fail("\(error)") }
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        fail("\(error)")
    }
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("webkit_snapshot: \(message)\n".utf8))
    exit(1)
}

let arguments = CommandLine.arguments
guard arguments.count == 5, let width = Double(arguments[3]), let height = Double(arguments[4]) else {
    fail("usage: webkit_snapshot page.html picture.png width height")
}
// Ends with the program that started it, which may be stopped while a page hangs.
let starter = getppid()
let watch = DispatchSource.makeProcessSource(identifier: starter, eventMask: .exit, queue: .main)
watch.setEventHandler { exit(1) }
watch.resume()
guard starter != 1, getppid() == starter else { exit(1) }
NSApplication.shared.setActivationPolicy(.prohibited)
let page = URL(fileURLWithPath: arguments[1])
let snapshot = Snapshot(target: URL(fileURLWithPath: arguments[2]), size: CGSize(width: width, height: height))
snapshot.view.loadFileURL(page, allowingReadAccessTo: page)
NSApplication.shared.run()

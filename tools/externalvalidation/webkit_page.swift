// Loads a page in the system's WebKit and stays until it is stopped or the page's process ends.
// Usage: webkit_page url
import AppKit
import WebKit

guard CommandLine.arguments.count == 2, let url = URL(string: CommandLine.arguments[1]) else {
    FileHandle.standardError.write(Data("usage: webkit_page url\n".utf8))
    exit(1)
}
// Without this, WebKit loads the page again in a new process.
@MainActor final class Watcher: NSObject, WKNavigationDelegate {
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        FileHandle.standardError.write(Data("webkit_page: the page's process ended\n".utf8))
        exit(1)
    }
}

NSApplication.shared.setActivationPolicy(.prohibited)
let configuration = WKWebViewConfiguration()
configuration.websiteDataStore = .nonPersistent()
// WebKit slows or suspends a page that no window shows, which would spoil a timing.
configuration.preferences.inactiveSchedulingPolicy = .none
let activity = ProcessInfo.processInfo.beginActivity(options: [.userInitiated, .latencyCritical], reason: "running a page")
let view = WKWebView(frame: CGRect(x: 0, y: 0, width: 1024, height: 768), configuration: configuration)
let watcher = Watcher()
view.navigationDelegate = watcher
view.load(URLRequest(url: url))
withExtendedLifetime((activity, watcher)) { NSApplication.shared.run() }

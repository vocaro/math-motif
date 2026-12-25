import AppKit
import Foundation

@main struct Compare {
    @MainActor static func main() throws {
        let args = CommandLine.arguments
        if args.count > 1, args[1] == "layouts" {
            _ = NSApplication.shared
            return try timeLayouts(Array(args.dropFirst(2)))
        }
        guard args.count == 6, let iterations = Int(args[5]), iterations > 0,
              ["motif", "swiftmath"].contains(args[4]) else { throw Failure.usage }
        _ = NSApplication.shared
        let formulas = try loadFormulas(URL(fileURLWithPath: args[1]))
        let output = URL(fileURLWithPath: args[3], isDirectory: true)
        try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
        let report = try measure(formulas, fontURL: URL(fileURLWithPath: args[2]), output: output, first: args[4], iterations: iterations)
        let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(report).write(to: output.appendingPathComponent("report.json"))
    }
}

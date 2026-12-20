import CryptoKit
import Foundation
import SwiftUI
import UIKit

@main struct ComparisonApp: App {
    var body: some Scene {
        WindowGroup { ComparisonView() }
    }
}

struct ComparisonView: View {
    @Environment(\.displayScale) private var displayScale
    @State private var first = "motif"
    @State private var cases = ""
    @State private var iterations = "200"
    @State private var status = "Run a visual comparison first and review the PNGs before selecting timing cases."
    @State private var running = false

    var body: some View {
        Form {
            Picker("First engine", selection: $first) {
                Text("Math Motif").tag("motif")
                Text("SwiftMath").tag("swiftmath")
            }
            TextField("Reviewed case IDs, comma-separated", text: $cases)
                .textInputAutocapitalization(.never).autocorrectionDisabled()
            TextField("Samples per warmed stage", text: $iterations).keyboardType(.numberPad)
            Button("Visual comparison (all formulas)") { start(timed: false) }.disabled(running)
            Button("Time reviewed cases") { start(timed: true) }.disabled(running)
            Text(status).textSelection(.enabled)
        }
        .task {
            let args = ProcessInfo.processInfo.arguments
            if args.contains("--visual") || args.contains("--timed") {
                func value(_ key: String) -> String? {
                    guard let index = args.firstIndex(of: key), index + 1 < args.count else { return nil }
                    return args[index + 1]
                }
                first = value("--first") ?? first
                cases = value("--cases") ?? cases
                iterations = value("--iterations") ?? iterations
                start(timed: args.contains("--timed"))
            }
        }
    }

    @MainActor private func start(timed: Bool) {
        guard !running else { return }
        running = true
        status = "Running…"
        Task { @MainActor in
            // Let UIKit display the status before blocking the main thread with measured work.
            try? await Task.sleep(for: .milliseconds(250))
            defer { running = false }
            do {
                let output = try run(timed: timed)
                status = "Saved in Files → On My iPhone/iPad → SwiftMathDeviceComparison → \(output.lastPathComponent)"
            } catch {
                status = "Failed: \(error)"
            }
        }
    }

    @MainActor private func run(timed: Bool) throws -> URL {
        #if targetEnvironment(simulator)
        guard !timed else { throw Failure.usage }
        #endif
        guard ["motif", "swiftmath"].contains(first),
              let fixture = Bundle.main.url(forResource: "latex-comparison", withExtension: "tsv"),
              let font = Bundle.main.url(forResource: "latinmodern-math", withExtension: "otf"),
              let revision = Bundle.main.url(forResource: "motif-revision", withExtension: "txt") else { throw Failure.usage }
        let hash = SHA256.hash(data: try Data(contentsOf: font)).map { String(format: "%02x", $0) }.joined()
        guard hash == "6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f" else { throw Failure.font }
        let all = try loadFormulas(fixture)
        var sampleCount = 0
        var selected = all
        if timed {
            guard let count = Int(iterations), (1...1000).contains(count) else { throw Failure.usage }
            let ids = Set(cases.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) })
            selected = all.filter { ids.contains($0.id) }
            guard !ids.isEmpty, selected.count == ids.count else { throw Failure.usage }
            sampleCount = count
        }
        let documents = try FileManager.default.url(for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        let output = documents.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
        UIDevice.current.isBatteryMonitoringEnabled = true
        defer { UIDevice.current.isBatteryMonitoringEnabled = false }
        var hardware = utsname()
        uname(&hardware)
        let model = withUnsafeBytes(of: &hardware.machine) { bytes in
            String(decoding: bytes.prefix(while: { $0 != 0 }), as: UTF8.self)
        }
        let info = ProcessInfo.processInfo
        var device = ["model": model, "os": info.operatingSystemVersionString,
                      "motifRevision": try String(contentsOf: revision, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines),
                      "swiftMathRevision": "c4e9bd8c572266dfde749673e0119548ff25face", "fontSHA256": hash,
                      "batteryLevel": String(UIDevice.current.batteryLevel),
                      "batteryState": String(UIDevice.current.batteryState.rawValue),
                      "thermalStateBefore": String(info.thermalState.rawValue),
                      "lowPowerMode": String(info.isLowPowerModeEnabled), "screenScale": String(Double(displayScale)),
                      "timed": String(timed), "firstEngine": first, "samplesPerStage": String(sampleCount)]
        #if targetEnvironment(simulator)
        device["simulator"] = "true"
        #else
        device["simulator"] = "false"
        #endif
        var report = try measure(selected, fontURL: font, output: output, first: first, iterations: sampleCount)
        device["thermalStateAfter"] = String(info.thermalState.rawValue)
        report.device = device
        // Visual-only runs retain geometry and PNGs, with no timing data available for aggregation.
        if !timed {
            report = Report(font: report.font, device: device, firstEngine: first, samples: [], geometry: report.geometry, errors: report.errors)
        }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(report).write(to: output.appendingPathComponent("report.json"))
        return output
    }
}

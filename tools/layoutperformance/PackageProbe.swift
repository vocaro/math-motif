// Times layouts and spoken readings through the package's public interface, which is what an app that
// links the package pays. package_probe.py builds it as a program of its own, for the iOS simulator or
// the Mac; it is never part of a test suite.
import CoreGraphics
import Darwin
import Foundation
import MathMotif

private let fontSize = 20.0

private func markupBytes(_ markup: String) -> Data {
    if markup.hasPrefix("<?xml"), markup.contains("encoding=\"ISO-8859-1\"") {
        return markup.data(using: .isoLatin1)!
    }
    return Data(markup.utf8)
}

#if targetEnvironment(simulator)
private let platform = "iOS simulator"
#elseif os(iOS)
private let platform = "iOS"
#else
private let platform = "macOS"
#endif

/// One formula's layouts or readings on one thread: each round's thread CPU and wall time, in milliseconds.
private struct Row: Codable, Sendable {
    var thread: String, stackBytes: Int, formula: String, work: String
    /// What the work gives, which every build of the same formula must give too.
    var result: String
    var firstCallNanoseconds: UInt64
    var cpuMilliseconds: [Double] = [], wallMilliseconds: [Double] = []
    var callNanoseconds: [UInt64] = []
}

private struct Report: Codable {
    var platform: String, system: String, simulator: [String: String]
    var count: Int, rounds: Int, fontSize: Double
    var rows: [Row]
    var memoryBefore: Memory, memoryAfter: Memory
    var concurrentLayouts: [Throughput]
}

private struct Memory: Codable {
    var residentBytes: UInt64, peakResidentBytes: UInt64
}

private struct Throughput: Codable {
    var workers: Int, calls: Int, wallNanoseconds: UInt64
}

private func memory() -> Memory {
    var usage = rusage()
    precondition(getrusage(RUSAGE_SELF, &usage) == 0)
    var info = mach_task_basic_info_data_t()
    var count = mach_msg_type_number_t(MemoryLayout<mach_task_basic_info_data_t>.size / MemoryLayout<integer_t>.size)
    let status = withUnsafeMutablePointer(to: &info) { pointer in
        pointer.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
            task_info(mach_task_self_, task_flavor_t(MACH_TASK_BASIC_INFO), $0, &count)
        }
    }
    precondition(status == KERN_SUCCESS)
    return Memory(residentBytes: info.resident_size, peakResidentBytes: UInt64(usage.ru_maxrss))
}

private func firstCall<T>(_ work: () -> T) -> (T, UInt64) {
    let start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
    let result = work()
    return (result, clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start)
}

/// Times `rounds` rounds of `count` calls, after a fifth of a round that is not timed. A round's time
/// includes the release of what its calls autoreleased, which an app pays as well.
private func measure(_ row: inout Row, count: Int, rounds: Int, _ work: () -> Void) {
    autoreleasepool { for _ in 0..<max(count / 5, 1) { work() } }
    for _ in 0..<rounds {
        let wall = clock_gettime_nsec_np(CLOCK_UPTIME_RAW), cpu = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        autoreleasepool { for _ in 0..<count { work() } }
        row.cpuMilliseconds.append(Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - cpu) / 1e6)
        row.wallMilliseconds.append(Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - wall) / 1e6)
    }
    // Keep the clock calls out of the batch measurements. Sample individual, warmed calls
    // separately to measure the latency distribution without timing every call in every round.
    autoreleasepool {
        for _ in 0..<min(count, 1_000) {
            let start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
            work()
            row.callNanoseconds.append(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start)
        }
    }
}

/// Every formula's rows, measured on the calling thread. Each formula is parsed once, outside the timing.
private func rows(thread: String, count: Int, rounds: Int) -> [Row] {
    let stack = pthread_get_stacksize_np(pthread_self())
    let style = MathStyle(fontSize: fontSize, color: CGColor(gray: 0, alpha: 1), fontName: "STIXTwoMath-Regular")
    var rows: [Row] = []
    for formula in formulas {
        let markup = markupBytes(formula.markup)
        let (node, parseTime) = firstCall { try! MathMLNode.parse(xml: markup) }
        let (layout, layoutTime) = firstCall { try! MathLayout(node, style: style) }
        var row = Row(thread: thread, stackBytes: stack, formula: formula.name, work: "parse", result: node.name,
                      firstCallNanoseconds: parseTime)
        measure(&row, count: count, rounds: rounds) { _ = try! MathMLNode.parse(xml: markup) }
        rows.append(row)
        row = Row(thread: thread, stackBytes: stack, formula: formula.name, work: "layout",
                      result: String(format: "%.3f wide, %.3f above, %.3f below", layout.width, layout.ascent, layout.descent),
                      firstCallNanoseconds: layoutTime)
        measure(&row, count: count, rounds: rounds) { _ = try! MathLayout(node, style: style) }
        rows.append(row)
        let (reading, readingTime) = firstCall { node.accessibilityDescription }
        row = Row(thread: thread, stackBytes: stack, formula: formula.name, work: "reading", result: reading,
                  firstCallNanoseconds: readingTime)
        measure(&row, count: count, rounds: rounds) { _ = node.accessibilityDescription }
        rows.append(row)
        let width = Int(ceil(layout.width)) + 8, height = Int(ceil(layout.ascent + layout.descent)) + 8
        func render() {
            let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8,
                                    bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
            context.setFillColor(CGColor(gray: 1, alpha: 1))
            context.fill(CGRect(x: 0, y: 0, width: width, height: height))
            layout.draw(in: context, baselineOrigin: CGPoint(x: 4, y: 4 + layout.descent))
            _ = context.data
        }
        let (_, renderTime) = firstCall(render)
        row = Row(thread: thread, stackBytes: stack, formula: formula.name, work: "render", result: "\(width)x\(height)",
                  firstCallNanoseconds: renderTime)
        measure(&row, count: count, rounds: rounds, render)
        rows.append(row)
    }
    return rows
}

private func concurrentLayouts(count: Int) -> [Throughput] {
    let style = MathStyle(fontSize: fontSize, color: CGColor(gray: 0, alpha: 1), fontName: "STIXTwoMath-Regular")
    let nodes = formulas.map { try! MathMLNode.parse(xml: markupBytes($0.markup)) }
    let widths = nodes.map { try! MathLayout($0, style: style).width }
    let total = count * nodes.count
    return [1, 4].map { workers in
        let start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        DispatchQueue.concurrentPerform(iterations: workers) { worker in
            autoreleasepool {
                for index in stride(from: worker, to: total, by: workers) {
                    let formula = index % nodes.count
                    precondition(try! MathLayout(nodes[formula], style: style).width == widths[formula])
                }
            }
        }
        return Throughput(workers: workers, calls: total, wallNanoseconds: clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start)
    }
}

/// The rows measured on a new thread whose stack has `stackBytes`.
private func rows(onThreadWithStack stackBytes: Int, count: Int, rounds: Int) -> [Row] {
    final class Collected: @unchecked Sendable { var rows: [Row] = [] }
    let collected = Collected(), done = DispatchSemaphore(value: 0)
    let thread = Thread {
        collected.rows = rows(thread: "\(stackBytes >> 10) KB thread", count: count, rounds: rounds)
        done.signal()
    }
    thread.stackSize = stackBytes
    thread.start()
    done.wait()
    return collected.rows
}

/// Repeats work for a sampling profiler, untimed. `pipeline` takes every formula from its markup to
/// pixels and its reading. `font` lays out the first formula with a font the package has not loaded.
private func loop(_ work: String, seconds: Double) -> Bool {
    guard work == "pipeline" || work == "font" else { return false }
    let markup = formulas.map { markupBytes($0.markup) }
    let first = try! MathMLNode.parse(xml: markup[0])
    let color = CGColor(gray: 0, alpha: 1)
    let context = CGContext(data: nil, width: 512, height: 256, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let style = MathStyle(fontSize: fontSize, color: color, fontName: "STIXTwoMath-Regular")
    let end = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) + UInt64(seconds * 1e9)
    var pass = 0
    while clock_gettime_nsec_np(CLOCK_UPTIME_RAW) < end {
        pass += 1
        autoreleasepool {
            if work == "font" {
                // Fonts are kept by their variations, whether or not they have the axis.
                let unseen = MathStyle(fontSize: fontSize, color: color, fontName: "STIXTwoMath-Regular", fontVariations: [0x7A7A7A7A: Double(pass)])
                _ = try! MathLayout(first, style: unseen)
                return
            }
            for bytes in markup {
                let node = try! MathMLNode.parse(xml: bytes)
                let layout = try! MathLayout(node, style: style)
                layout.draw(in: context, baselineOrigin: CGPoint(x: 4, y: 128))
                _ = node.accessibilityDescription
            }
        }
    }
    return true
}

@main
enum PackageProbe {
    static func main() throws {
        let arguments = Array(CommandLine.arguments.dropFirst())
        if arguments.count == 3, arguments[0] == "loop", let seconds = Double(arguments[2]), seconds > 0 {
            guard loop(arguments[1], seconds: seconds) else {
                FileHandle.standardError.write(Data("the work to loop is pipeline or font\n".utf8))
                exit(2)
            }
            return
        }
        let numbers = CommandLine.arguments.dropFirst().compactMap { Int($0) }
        guard numbers.count == CommandLine.arguments.count - 1, numbers.count <= 2, numbers.allSatisfy({ $0 > 0 }) else {
            FileHandle.standardError.write(Data("usage: PackageProbe [COUNT [ROUNDS]] | loop WORK SECONDS\n".utf8))
            exit(2)
        }
        let count = numbers.first ?? 1_000, rounds = numbers.dropFirst().first ?? 15
        let simulator = ProcessInfo.processInfo.environment.filter {
            ["SIMULATOR_DEVICE_NAME", "SIMULATOR_MODEL_IDENTIFIER", "SIMULATOR_RUNTIME_VERSION",
             "SIMULATOR_RUNTIME_BUILD_VERSION"].contains($0.key)
        }
        // A secondary thread of an app has 512 KB unless the app asks for more.
        let before = memory()
        let measured = rows(onThreadWithStack: 512 << 10, count: count, rounds: rounds)
            + rows(thread: "main thread", count: count, rounds: rounds)
        let concurrent = concurrentLayouts(count: count)
        let report = Report(
            platform: platform, system: ProcessInfo.processInfo.operatingSystemVersionString, simulator: simulator,
            count: count, rounds: rounds, fontSize: fontSize,
            rows: measured, memoryBefore: before, memoryAfter: memory(), concurrentLayouts: concurrent)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        print("PROBE_JSON " + String(decoding: try encoder.encode(report), as: UTF8.self))
    }
}

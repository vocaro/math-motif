// Built temporarily into the XCTest bundle by benchmark.py; never part of the default suite.
// Workload and digest originate in issue #124's preserved measurement probe.
import CoreGraphics
import CoreText
import CryptoKit
import Darwin
import Foundation
import Synchronization
import XCTest
@testable import MathMLMotif

// Each sample holds the interrupted PC and LR, then the return addresses of the frame-pointer
// chain, bounded by the worker's own stack. Darwin's arm64 ABI keeps frame pointers.
private let sampleCapacity = 65_536
private let sampleDepth = 128
private let sampleWorkerCapacity = 18
// User addresses fit in 47 bits; the bits above hold pointer-authentication signatures.
private let sampleAddressMask: UInt = (1 << 47) - 1
nonisolated(unsafe) private let sampledFrames = UnsafeMutablePointer<UInt>.allocate(capacity: sampleCapacity * sampleDepth)
nonisolated(unsafe) private let sampledDepths = UnsafeMutablePointer<UInt8>.allocate(capacity: sampleCapacity)
nonisolated(unsafe) private let sampledWorkers = UnsafeMutablePointer<UInt8>.allocate(capacity: sampleCapacity)
nonisolated(unsafe) private let sampledCPU = UnsafeMutablePointer<UInt64>.allocate(capacity: sampleCapacity)
nonisolated(unsafe) private let sampleThreads = UnsafeMutablePointer<UInt>.allocate(capacity: sampleWorkerCapacity)
nonisolated(unsafe) private let sampleStackLow = UnsafeMutablePointer<UInt>.allocate(capacity: sampleWorkerCapacity)
nonisolated(unsafe) private let sampleStackHigh = UnsafeMutablePointer<UInt>.allocate(capacity: sampleWorkerCapacity)
nonisolated(unsafe) private let sampleStartCPU = UnsafeMutablePointer<UInt64>.allocate(capacity: sampleWorkerCapacity)
private let sampleNext = Atomic<Int>(0)

/// Called on the worker itself, before it reports ready, so the handler only reads the table.
private func registerSampledWorker(_ index: Int) {
    let thread = pthread_self()
    let high = UInt(bitPattern: pthread_get_stackaddr_np(thread))
    sampleStackLow[index] = high - UInt(pthread_get_stacksize_np(thread))
    sampleStackHigh[index] = high
    sampleThreads[index] = UInt(bitPattern: thread)
}

private func installSampler() {
    // Force Swift's lazy global initialization before entering a signal handler.
    sampledFrames[0] = 0
    sampledDepths[0] = 0
    sampledWorkers[0] = 0
    sampledCPU[0] = 0
    _ = (sampleThreads[0], sampleStackLow[0], sampleStackHigh[0], sampleStartCPU[0])
    _ = sampleNext.load(ordering: .relaxed)
    var action = sigaction()
    // Only async-signal-safe work: table reads, stack reads within the worker's own bounds,
    // and clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID), which is a single kernel trap.
    action.__sigaction_u.__sa_sigaction = { _, _, context in
        let slot = sampleNext.wrappingAdd(1, ordering: .relaxed).oldValue
        guard slot < sampleCapacity, let context,
              let machine = context.assumingMemoryBound(to: ucontext_t.self).pointee.uc_mcontext else { return }
        let me = UInt(bitPattern: pthread_self())
        var worker = 0
        while worker < sampleWorkerCapacity, sampleThreads[worker] != me { worker += 1 }
        guard worker < sampleWorkerCapacity else { sampledDepths[slot] = 0; return }
        let state = machine.pointee.__ss
        let frames = sampledFrames + slot * sampleDepth
        frames[0] = UInt(state.__pc) & sampleAddressMask
        frames[1] = UInt(state.__lr) & sampleAddressMask
        var depth = 2
        var frame = UInt(state.__fp)
        let low = sampleStackLow[worker], high = sampleStackHigh[worker]
        while depth < sampleDepth, frame >= low, frame <= high - 16, frame & 7 == 0 {
            let words = UnsafePointer<UInt>(bitPattern: frame)!
            let returnAddress = words[1] & sampleAddressMask
            guard returnAddress != 0 else { break }
            frames[depth] = returnAddress
            depth += 1
            guard words[0] > frame else { break }
            frame = words[0]
        }
        sampledDepths[slot] = UInt8(depth)
        sampledWorkers[slot] = UInt8(worker)
        sampledCPU[slot] = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
    }
    action.sa_flags = SA_SIGINFO | SA_RESTART
    sigemptyset(&action.sa_mask)
    sigaction(SIGPROF, &action, nil)
}

private func reportSamples(to path: String?, interval: Int, workers: Int) throws {
    var images: [String] = [], imageIndex: [String: Int] = [:]
    var symbols: [[Any]] = [], symbolIndex: [String: Int] = [:], addressIndex: [UInt: Int] = [:]
    // Return addresses point after their call; look up the call itself.
    func symbol(_ address: UInt, returnAddress: Bool) -> Int {
        let key = returnAddress ? address &- 1 : address
        if let known = addressIndex[key] { return known }
        var info = Dl_info()
        var image = "?", name = "?"
        if let pointer = UnsafeMutableRawPointer(bitPattern: key), dladdr(pointer, &info) != 0 {
            image = info.dli_fname.map { String(cString: $0).split(separator: "/").last.map(String.init) ?? "?" } ?? "?"
            name = info.dli_sname.map { String(cString: $0) } ?? "?"
        }
        let qualified = image + "`" + name
        if let known = symbolIndex[qualified] { addressIndex[key] = known; return known }
        let imageID = imageIndex[image] ?? { imageIndex[image] = images.count; images.append(image); return images.count - 1 }()
        symbols.append([imageID, name])
        symbolIndex[qualified] = symbols.count - 1
        addressIndex[key] = symbols.count - 1
        return symbols.count - 1
    }
    let recorded = min(sampleNext.load(ordering: .relaxed), sampleCapacity)
    var stacks: [[Int]: (samples: Int, cpu: UInt64)] = [:]
    var previousCPU = (0..<workers).map { sampleStartCPU[$0] }
    var pairs: [String: Int] = [:]
    var unregistered = 0, truncated = 0
    for slot in 0..<recorded {
        let depth = Int(sampledDepths[slot])
        guard depth >= 2 else { unregistered += 1; continue }
        if depth == sampleDepth { truncated += 1 }
        let frames = sampledFrames + slot * sampleDepth
        let worker = Int(sampledWorkers[slot])
        // Thread CPU consumed since this worker's previous sample, or since its timed start. A
        // signal can arrive between the start barrier and the worker's reading of its start time.
        let cpu = sampledCPU[slot] > previousCPU[worker] ? sampledCPU[slot] - previousCPU[worker] : 0
        previousCPU[worker] = max(previousCPU[worker], sampledCPU[slot])
        let pc = symbol(frames[0], returnAddress: false)
        var leafToRoot = [pc]
        // The LR names the caller of a function that has not saved it (a leaf, or one still in
        // its prologue). Otherwise it equals the first saved return address or lies in the
        // interrupted function itself.
        let lr = symbol(frames[1], returnAddress: true)
        if lr != pc, depth == 2 || frames[1] != frames[2] { leafToRoot.append(lr) }
        for index in 2..<depth { leafToRoot.append(symbol(frames[index], returnAddress: true)) }
        stacks[leafToRoot, default: (0, 0)].samples += 1
        stacks[leafToRoot, default: (0, 0)].cpu += cpu
        let name = { (id: Int) in images[symbols[id][0] as! Int] + "`" + (symbols[id][1] as! String) }
        pairs[name(pc) + " <- " + name(lr), default: 0] += 1
    }
    for (symbol, count) in pairs.sorted(by: { $0.value > $1.value }).prefix(40) {
        print("PC_SAMPLE \(count) \(symbol)")
    }
    guard let path else { return }
    let output: [String: Any] = [
        "intervalMicroseconds": interval, "capacity": sampleCapacity, "depthLimit": sampleDepth,
        "signaled": sampleNext.load(ordering: .relaxed), "recorded": recorded,
        "unregistered": unregistered, "truncated": truncated, "workers": workers,
        "images": images, "symbols": symbols,
        "stacks": stacks.map { ["frames": $0.key, "samples": $0.value.samples, "cpuNanoseconds": $0.value.cpu] },
    ]
    try JSONSerialization.data(withJSONObject: output).write(to: URL(fileURLWithPath: path))
}

final class ZZContentionProbe: XCTestCase {
    func testProbe() throws {
        let environment = ProcessInfo.processInfo.environment
        let threads = Int(environment["MATHML_PROBE_THREADS"]!)!
        let total = Int(environment["MATHML_PROBE_LAYOUTS"] ?? "480")!
        let offset = Int(environment["MATHML_PROBE_OFFSET"] ?? "0")!
        let stride = Int(environment["MATHML_PROBE_STRIDE"] ?? "1")!
        let privateInputs = environment["MATHML_PROBE_PRIVATE_INPUTS"] == "1"
        let sampling = environment["MATHML_PROBE_SAMPLE"] == "1"
        let sampleInterval = Int(environment["MATHML_PROBE_SAMPLE_MICROSECONDS"] ?? "5000")!
        precondition((1...18).contains(threads) && total > 0 && stride > 0 && offset >= 0 && sampleInterval > 0)
        typealias Case = (root: MathMLNode, style: MathStyle, width: CGFloat, first: CGFloat?)
        func makeCases() -> [Case] {
            (0..<40 as Range<UInt64>).flatMap { seed -> [Case] in
                let formula = LineBreakingFuzzTests.formula(seed: seed)
                var style = formula.style
                style.mathDeviceScale = nil
                return formula.widths.prefix(3).map { (formula.root, style, $0.0, $0.1) }
            }
        }
        let cases = makeCases()
        @Sendable func result(_ item: Case) -> ([CGFloat]?, Double) {
            var before = timespec(), after = timespec()
            clock_gettime(CLOCK_THREAD_CPUTIME_ID, &before)
            let lines = try? MathLayout(item.root, style: item.style,
                maximumWidth: item.width, firstRowMaximumWidth: item.first)
            clock_gettime(CLOCK_THREAD_CPUTIME_ID, &after)
            let cpu = Double(after.tv_sec - before.tv_sec) + Double(after.tv_nsec - before.tv_nsec) / 1e9
            guard let lines else { return (nil, cpu) }
            return (LineBreakingFuzzTests.geometry(lines)
                + LineBreakingFuzzTests.marks(lines.rows.map(\.box)).flatMap { [CGFloat($0.kind & 0xFFFF), $0.y] }, cpu)
        }
        let expected = cases.map { result($0).0 }
        let primary = MathFont.named(nil).base
        let fontURL = CTFontCopyAttribute(primary, kCTFontURLAttribute) as? URL
        let fontData = try fontURL.map { try Data(contentsOf: $0) }
        let fontIdentity: [String: Any] = [
            "postScriptName": CTFontCopyPostScriptName(primary) as String,
            "version": CTFontCopyName(primary, kCTFontVersionNameKey) as String? ?? "unknown",
            "url": fontURL?.absoluteString ?? "unknown",
            "fileSHA256": fontData.map { SHA256.hash(data: $0).map { String(format: "%02x", $0) }.joined() } ?? "unknown",
        ]
        var calibration = timespec()
        let calibrationStart = DispatchTime.now().uptimeNanoseconds
        for _ in 0..<2_000 { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &calibration) }
        let clockPairNanoseconds = Double(DispatchTime.now().uptimeNanoseconds - calibrationStart) / 1_000
        var digest: UInt64 = 0xcbf29ce484222325
        for item in expected {
            for word in item.map({ [UInt64($0.count)] + $0.map { Double($0).bitPattern } }) ?? [UInt64.max] {
                digest = (digest ^ word) &* 0x100000001b3
            }
        }
        // One padded storage slot per worker; no concurrent writes to a Swift Array's COW storage.
        struct WorkerResult {
            var attempts = 0, successes = 0, rejected = 0, mismatches = 0
            var cpu = 0.0, layoutCPU = 0.0
            var padding = (UInt64(0), UInt64(0), UInt64(0), UInt64(0), UInt64(0), UInt64(0), UInt64(0), UInt64(0))
        }
        final class Shared: @unchecked Sendable {
            let results: UnsafeMutablePointer<WorkerResult>
            let workerIDs: UnsafeMutablePointer<pthread_t?>
            let finished = Atomic<Int>(0)
            let exit = DispatchSemaphore(value: 0)
            let ready = DispatchSemaphore(value: 0), start = DispatchSemaphore(value: 0), done = DispatchSemaphore(value: 0)
            init(_ count: Int) {
                results = .allocate(capacity: count)
                results.initialize(repeating: WorkerResult(), count: count)
                workerIDs = .allocate(capacity: count)
                workerIDs.initialize(repeating: nil, count: count)
            }
            deinit { results.deallocate(); workerIDs.deallocate() }
        }
        let shared = Shared(threads)
        for thread in 0..<threads {
            // Regeneration outside timing gives this worker independent node/array buffers while
            // retaining exactly the same inputs and the library's shared global font caches.
            let workerCases = privateInputs ? makeCases() : cases
            let worker = Thread {
                shared.workerIDs[thread] = pthread_self()
                if sampling { registerSampledWorker(thread) }
                shared.ready.signal()
                shared.start.wait()
                var before = timespec(), after = timespec()
                clock_gettime(CLOCK_THREAD_CPUTIME_ID, &before)
                if sampling { sampleStartCPU[thread] = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) }
                var measured = WorkerResult()
                var index = offset + thread * stride
                while index < total {
                    let item = workerCases[index % workerCases.count]
                    let (value, layoutCPU) = result(item)
                    measured.layoutCPU += layoutCPU
                    measured.attempts += 1
                    if value == nil { measured.rejected += 1 } else { measured.successes += 1 }
                    if value != expected[index % cases.count] { measured.mismatches += 1 }
                    index += threads * stride
                }
                clock_gettime(CLOCK_THREAD_CPUTIME_ID, &after)
                measured.cpu = Double(after.tv_sec - before.tv_sec) + Double(after.tv_nsec - before.tv_nsec) / 1e9
                shared.results[thread] = measured
                shared.finished.wrappingAdd(1, ordering: .relaxed)
                shared.done.signal()
                shared.exit.wait()
            }
            worker.stackSize = 8 << 20
            worker.start()
        }
        for _ in 0..<threads { shared.ready.wait() }
        // Multiprocess controls give every process its own complete serial warmup, then wait
        // outside the timed region until the Python coordinator sees all participants ready.
        if let barrier = environment["MATHML_PROBE_BARRIER"], let identity = environment["MATHML_PROBE_ID"] {
            FileManager.default.createFile(atPath: barrier + "/ready-" + identity, contents: Data())
            let deadline = Date().addingTimeInterval(120)
            while !FileManager.default.fileExists(atPath: barrier + "/start") {
                guard Date() < deadline else { throw NSError(domain: "probe barrier", code: 1) }
                usleep(5_000)
            }
        }
        var before = rusage(), after = rusage()
        if sampling { installSampler() }
        getrusage(RUSAGE_SELF, &before)
        let clock = DispatchTime.now().uptimeNanoseconds
        for _ in 0..<threads { shared.start.signal() }
        if sampling {
            while shared.finished.load(ordering: .relaxed) < threads {
                for index in 0..<threads { if let worker = shared.workerIDs[index] { pthread_kill(worker, SIGPROF) } }
                usleep(useconds_t(sampleInterval))
            }
        }
        for _ in 0..<threads { shared.done.wait() }
        let wall = Double(DispatchTime.now().uptimeNanoseconds - clock) / 1e9
        getrusage(RUSAGE_SELF, &after)
        for _ in 0..<threads { shared.exit.signal() }
        func seconds(_ a: timeval, _ b: timeval) -> Double {
            Double(b.tv_sec - a.tv_sec) + Double(b.tv_usec - a.tv_usec) / 1e6
        }
        let workers = (0..<threads).map { shared.results[$0] }
        let output: [String: Any] = [
            "threads": threads, "total": total, "offset": offset, "stride": stride,
            "privateInputs": privateInputs,
            "attempts": workers.reduce(0) { $0 + $1.attempts },
            "successes": workers.reduce(0) { $0 + $1.successes },
            "rejected": workers.reduce(0) { $0 + $1.rejected },
            "mismatches": workers.reduce(0) { $0 + $1.mismatches },
            "wall": wall, "user": seconds(before.ru_utime, after.ru_utime),
            "system": seconds(before.ru_stime, after.ru_stime),
            "workerCPU": workers.map(\.cpu), "digest": String(format: "%016llx", digest),
            "layoutCPU": workers.map(\.layoutCPU),
            "clockPairNanoseconds": clockPairNanoseconds,
            "warmupAttempts": cases.count, "warmupSuccesses": expected.compactMap { $0 }.count,
            "generationAttempts": 40, "seedRange": "0..<40", "font": fontIdentity,
            "qos": "Foundation Thread default", "stackBytes": 8 << 20,
        ]
        let json = try JSONSerialization.data(withJSONObject: output, options: [.sortedKeys])
        print("PROBE_JSON " + String(decoding: json, as: UTF8.self))
        if sampling {
            try reportSamples(to: environment["MATHML_PROBE_SAMPLE_FILE"], interval: sampleInterval, workers: threads)
        }
        XCTAssertEqual(workers.reduce(0) { $0 + $1.mismatches }, 0)
    }
}

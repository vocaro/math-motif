import CMathMotif
import CoreGraphics
import Foundation

/// The Rust core that does the package's work, through its C interface (src/capi).
enum RustCore {
    /// The version of the C interface that these sources are written for. It is a number of their own,
    /// and not the header's `MML_ABI_VERSION`: the header comes with the library.
    static let interfaceVersion: UInt32 = 13

    /// Why these sources cannot use a library with `version` of the interface, or nil when they can.
    static func mismatch(_ version: UInt32) -> String? {
        version == interfaceVersion ? nil : """
            The linked Math Motif core has version \(version) of its C interface, and this package needs version \(interfaceVersion). \
            Use the package and the core of one release, or build the core with scripts/build-rust-core.sh.
            """
    }

    /// The `MMLFeature`s of the linked library, once its interface is known to be the one of these sources.
    /// The library is linked into the app, so another interface is an error of the build, and ends the process.
    private static let features: UInt32 = {
        if let mismatch = mismatch(mml_abi_version()) { fatalError(mismatch) }
        return mml_features()
    }()

    /// Every way into the core begins with this.
    static func checkInterface() { _ = features }

    static func has(_ feature: MMLFeature) -> Bool { features & feature.rawValue != 0 }

    static func parse(_ data: Data, latex: Bool = false) throws -> MathMLNode {
        checkInterface()
        var node: OpaquePointer?, detail: OpaquePointer?
        let status = data.withUnsafeBytes {
            latex ? mml_node_parse_latex($0.baseAddress?.assumingMemoryBound(to: UInt8.self), $0.count, &node, &detail)
                : mml_node_parse_with_decoder($0.baseAddress?.assumingMemoryBound(to: UInt8.self), $0.count, nil, decode, &node, &detail)
        }
        defer { mml_node_free(node) }
        guard let node else { throw error(status, detail) }
        return tree(node, at: -1)
    }

    /// A parsed tree with its source, or the error and the place of what is at fault.
    static func parseWithSource(_ data: Data, latex: Bool) -> Result<(node: MathMLNode, source: OpaquePointer), MathSourceError> {
        checkInterface()
        var node: OpaquePointer?, source: OpaquePointer?, detail: OpaquePointer?, offset: Int64 = -1
        let status = data.withUnsafeBytes {
            let bytes = $0.baseAddress?.assumingMemoryBound(to: UInt8.self)
            return latex ? mml_node_parse_latex_with_source(bytes, $0.count, true, &node, &source, &offset, &detail)
                : mml_node_parse_with_source(bytes, $0.count, nil, decode, true, &node, &source, &offset, &detail)
        }
        defer { mml_node_free(node) }
        guard let node, let source else {
            mml_source_free(source)
            return .failure(MathSourceError(error: error(status, detail), offset: offset >= 0 ? Int(offset) : nil))
        }
        return .success((tree(node, at: -1), source))
    }

    /// Decodes a document in the encoding that its XML declaration names, which the core reads. Foundation
    /// has the tables for the encodings that are not Unicode's, so a core that is built without them asks here.
    private static let decode: @convention(c) (UnsafeMutableRawPointer?, MMLString, UnsafePointer<UInt8>?, Int, OpaquePointer?) -> Bool = { _, name, bytes, count, decoded in
        let encoding = CFStringConvertIANACharSetNameToEncoding(RustCore.string(name) as CFString)
        guard encoding != kCFStringEncodingInvalidId, let bytes else { return false }
        let data = Data(bytesNoCopy: UnsafeMutableRawPointer(mutating: bytes), count: count, deallocator: .none)
        guard let text = String(data: data, encoding: .init(rawValue: CFStringConvertEncodingToNSStringEncoding(encoding))) else { return false }
        RustCore.with(text) { mml_text_append(decoded, $0) }
        return true
    }

    /// The error for `status`, freeing `detail`.
    static func error(_ status: MMLStatus, _ detail: OpaquePointer?) -> MathLayoutError {
        error(status, text(taking: detail))
    }

    /// The error for a `status` that came without a result, and the detail that came with it. A status
    /// that the core does not answer this package with, such as that of a missing argument, is a defect.
    static func error(_ status: MMLStatus, _ detail: String) -> MathLayoutError {
        switch status {
        case MML_STATUS_UNSUPPORTED: return .unsupported(detail)
        case MML_STATUS_LIMIT_EXCEEDED: return MathLimit(rawValue: detail).map(MathLayoutError.limitExceeded) ?? .internalError
        case MML_STATUS_INVALID_MARKUP: return .invalidMarkup(detail)
        case MML_STATUS_FONT_UNAVAILABLE: return .fontUnavailable
        case MML_STATUS_PARSER_UNAVAILABLE: return .parserUnavailable(detail)
        default: return .internalError
        }
    }

    static func string(_ string: MMLString) -> String {
        guard let data = string.data else { return "" }
        return data.withMemoryRebound(to: UInt8.self, capacity: string.length) {
            String(decoding: UnsafeBufferPointer(start: $0, count: string.length), as: UTF8.self)
        }
    }

    /// What `text` says, freeing it.
    static func text(taking text: OpaquePointer?) -> String {
        defer { mml_text_free(text) }
        return string(mml_text_string(text))
    }

    /// Calls `body` with `string` as the core takes it, for the time of the call.
    static func with<Result>(_ string: String, _ body: (MMLString) throws -> Result) rethrows -> Result {
        var string = string
        return try string.withUTF8 { bytes in
            try bytes.withMemoryRebound(to: CChar.self) { try body(MMLString(data: $0.baseAddress, length: $0.count)) }
        }
    }

    /// A parsed element, whose parser bounds its depth. `offset` is where it stands in the text of the
    /// token that it is a child of, in UTF-16 units, and negative for none.
    private static func tree(_ node: OpaquePointer, at offset: Int64) -> MathMLNode {
        var result = MathMLNode(name: string(mml_node_name(node)), text: string(mml_node_text(node)))
        withUnsafeMutablePointer(to: &result.attributes) { attributes in
            mml_node_each_attribute(node, attributes) { context, name, value in
                context!.assumingMemoryBound(to: [String: String].self).pointee[RustCore.string(name)] = RustCore.string(value)
            }
        }
        if offset >= 0 { result.tokenTextOffset = Int(offset) }
        let count = mml_node_child_count(node)
        var offsets = [Int64](repeating: -1, count: count)
        _ = mml_node_child_token_text_offsets_utf16(node, &offsets, count)
        result.children = (0..<count).map { tree(mml_node_child(node, $0), at: offsets[$0]) }
        return result
    }

    /// A tree as the core has it: what the core draws and reads of an app's tree, within the core's
    /// bounds on what is handed over.
    struct Tree: ~Copyable {
        fileprivate let tree: OpaquePointer?

        /// The tree, for the core to lay out or read. It is the core's until this value goes.
        var node: OpaquePointer? { mml_tree_node(tree) }

        /// The `src`s of its `mglyph`s, each once, in the markup's order.
        var sources: [String] { (0..<mml_tree_source_count(tree)).map { RustCore.string(mml_tree_source(tree, $0)) } }

        /// The bound on what is handed over that kept it from having all that matters, and nil when it has it.
        var exceeded: MathLimit? { MathLimit(rawValue: RustCore.string(mml_tree_exceeded(tree))) }

        deinit { mml_tree_free(tree) }
    }

    /// Hands `root` over. The core says of each element whether it has a use for it and for its children,
    /// so a tree in which one list of children is under many parents costs no more than the core's bounds.
    /// It is walked without recursing, for a tree deeper than the calling thread has stack for.
    ///
    /// With `keepsPlaces` its elements keep their places in document order in `root`, those that the core
    /// has no use for counted too, up to the core's bound on them.
    static func tree(_ root: MathMLNode, keepsPlaces: Bool = false) -> Tree {
        let tree = mml_tree_new()
        if keepsPlaces { mml_tree_keep_places(tree) }
        /// Has the core count `nodes`, which are not offered, and all in them, as far as its bound.
        func passOver(_ nodes: ArraySlice<MathMLNode>) {
            guard keepsPlaces, !nodes.isEmpty else { return }
            var pending = [nodes]
            while let last = pending.indices.last {
                guard let node = pending[last].popFirst() else { pending.removeLast(); continue }
                guard mml_tree_pass_over(tree, 1) else { return }
                if !node.children.isEmpty { pending.append(node.children[...]) }
            }
        }
        /// Whether the core now has `node` open, with what it has apart from its children.
        func open(_ node: MathMLNode) -> Bool {
            guard with(node.name, { mml_tree_open(tree, $0) }) else {
                passOver(node.children[...])
                return false
            }
            for (name, value) in node.attributes {
                with(name) { name in with(value) { mml_tree_set_attribute(tree, name, $0) } }
            }
            if !node.text.isEmpty { with(node.text) { mml_tree_set_text(tree, $0) } }
            if let offset = node.tokenTextOffset { mml_tree_set_token_text_offset_utf16(tree, Int64(offset)) }
            return true
        }
        // The elements that are open, each with how many of its children were offered.
        var frames: [(node: MathMLNode, next: Int)] = open(root) ? [(root, 0)] : []
        while let last = frames.indices.last {
            if frames[last].next < frames[last].node.children.count, mml_tree_wants_child(tree) {
                let child = frames[last].node.children[frames[last].next]
                frames[last].next += 1
                if open(child) { frames.append((child, 0)) }
            } else {
                passOver(frames[last].node.children[frames[last].next...])
                mml_tree_close(tree)
                frames.removeLast()
            }
        }
        return Tree(tree: tree)
    }
}

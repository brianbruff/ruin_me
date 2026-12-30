import SwiftUI

/// Hertz for each click of the Crown, as the arrow keys on the Mac.
private let step = 100.0

struct RadioView: View {
    let host: String
    let code: String
    let change: () -> Void

    @StateObject private var link = Link()
    @Environment(\.scenePhase) private var phase
    @Environment(\.isLuminanceReduced) private var dimmed
    @State private var crown = 0.0
    @State private var clicks = 0.0
    @FocusState private var focused: Bool

    var body: some View {
        ZStack {
            Color.black
            Waterfall(history: link.history)
                .accessibilityLabel("Waterfall")
            marker
            VStack(spacing: 2) {
                figures
                Spacer()
                if case .failed(let problem) = link.status {
                    Text(problem).font(.headline).foregroundStyle(cream)
                    Button("Change", action: change).buttonStyle(.bordered).fixedSize()
                } else if link.status == .connecting {
                    Text("Connecting…").foregroundStyle(cream)
                }
            }
            .padding(.vertical, 6)
        }
        .ignoresSafeArea(edges: .bottom)
        .focusable()
        .focused($focused)
        .digitalCrownRotation(
            $crown, from: -1_000_000, through: 1_000_000, by: 1, sensitivity: .low, isContinuous: true,
            isHapticFeedbackEnabled: true
        )
        .onChange(of: crown) { old, new in
            // Whole clicks, with what's left over kept for the next.
            var moved = new - old
            if abs(moved) > 1_000_000 { moved -= moved > 0 ? 2_000_000 : -2_000_000 }
            clicks += moved
            let whole = clicks.rounded(.towardZero)
            if whole != 0 {
                clicks -= whole
                link.tune(by: whole * step)
            }
        }
        .onLongPressGesture(perform: change)
        .onAppear { focused = true }
        // Asks only while on screen, and less often with the wrist down.
        .task(id: [phase == .background, dimmed]) {
            if phase != .background {
                await link.watch(host: host, code: code, every: dimmed ? 2 : 0.33)
            }
        }
    }

    private var figures: some View {
        VStack(spacing: 0) {
            Text(link.tuned.map(dotted) ?? "--.---.---")
                .font(.system(.title3, design: .rounded).weight(.bold).monospacedDigit())
                .foregroundStyle(amber)
            if let signal = link.state?.signal, link.status == .connected {
                Text("\(sUnits(signal))  \(Int(signal.rounded())) dBm")
                    .font(.footnote.monospacedDigit())
                    .foregroundStyle(cream)
            }
        }
        .padding(.horizontal, 8)
        .background(.black.opacity(0.65), in: RoundedRectangle(cornerRadius: 8))
        .accessibilityElement(children: .combine)
        .accessibilityAdjustableAction { link.tune(by: $0 == .increment ? step : -step) }
    }

    /// A line down the waterfall at the frequency tuned.
    private var marker: some View {
        GeometryReader { space in
            if let state = link.state, let tuned = link.tuned {
                Rectangle()
                    .fill(cream.opacity(0.5))
                    .frame(width: 1)
                    .position(x: space.size.width * (tuned - state.low) / state.span, y: space.size.height / 2)
            }
        }
        .accessibilityHidden(true)
    }
}

/// A row for each spectrum, newest at the top.
struct Waterfall: View {
    let history: History

    var body: some View {
        if let image = picture(history) {
            Image(decorative: image, scale: 1).resizable().interpolation(.low)
        } else {
            Color.black
        }
    }
}

/// A pixel for each column of each row. Rows still to come are black.
private func picture(_ history: History) -> CGImage? {
    let (width, height) = (history.width, History.limit)
    guard width > 0, !history.rows.isEmpty else { return nil }
    var pixels = [UInt32](repeating: 0, count: width * height)
    for (y, row) in history.rows.enumerated() {
        for (x, level) in row.enumerated() {
            pixels[y * width + x] = enhanced[Int(level)]
        }
    }
    let bytes = pixels.withUnsafeBufferPointer { Data(buffer: $0) }
    // Each pixel is 0xRRGGBB, stored little end first.
    let layout = CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
    return CGDataProvider(data: bytes as CFData).flatMap { provider in
        CGImage(
            width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: layout, provider: provider, decode: nil,
            shouldInterpolate: true, intent: .defaultIntent)
    }
}

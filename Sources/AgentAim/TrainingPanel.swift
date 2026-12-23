import AppKit
import AgentAimCore

/// The view is only constructed when the user asks to review a round.
@MainActor
final class TrainingPanel: NSWindowController {
    private let picker = NSPopUpButton()
    private let plot = ShotPlot()
    private let accuracy = NSTextField(labelWithString: "")
    private let fraction = NSTextField(labelWithString: "")
    private let scoreTitle = NSTextField(labelWithString: "得分")
    private let score = NSTextField(labelWithString: "")
    private let streakTitle = NSTextField(labelWithString: "最高连击")
    private let streak = NSTextField(labelWithString: "")
    private let duration = NSTextField(labelWithString: "")
    private let game = NSTextField(labelWithString: "")
    private let legend = NSTextField(labelWithString: "")
    private let start = NSButton()
    private var rounds: [RoundResult] = []
    var onStart: ((TrainingMode) -> Void)?

    init() {
        let panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 614, height: 424),
                            styleMask: [.titled, .closable], backing: .buffered, defer: false)
        panel.title = "训练记录"
        panel.isReleasedWhenClosed = false
        super.init(window: panel)
        guard let content = panel.contentView else { return }

        func add(_ view: NSView, _ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) {
            view.frame = NSRect(x: x, y: y, width: w, height: h)
            content.addSubview(view)
        }
        func label(_ text: String, _ size: CGFloat, bold: Bool = false) -> NSTextField {
            let field = NSTextField(labelWithString: text)
            field.font = .systemFont(ofSize: size, weight: bold ? .semibold : .regular)
            field.textColor = bold ? .labelColor : .secondaryLabelColor
            return field
        }
        add(label("落点分布", 17, bold: true), 24, 375, 148, 26)
        picker.target = self
        picker.action = #selector(selectRound)
        picker.setAccessibilityLabel("选择训练记录")
        add(picker, 320, 373, 272, 30)
        add(plot, 24, 86, 304, 272)
        legend.font = .systemFont(ofSize: 11)
        legend.textColor = .secondaryLabelColor
        add(legend, 24, 60, 326, 19)

        add(label("命中率", 13, bold: true), 356, 334, 90, 20)
        accuracy.font = .monospacedDigitSystemFont(ofSize: 46, weight: .medium)
        add(accuracy, 353, 271, 240, 62)
        fraction.textColor = .secondaryLabelColor
        add(fraction, 356, 250, 235, 21)
        let rule = NSBox()
        rule.boxType = .separator
        add(rule, 356, 236, 234, 1)
        for (index, pair) in [("得分", score), ("最高连击", streak), ("训练时长", duration)].enumerated() {
            let y = CGFloat(200 - 32 * index)
            let title = index == 0 ? scoreTitle : (index == 1 ? streakTitle : label(pair.0, 13))
            title.textColor = .secondaryLabelColor
            add(title, 356, y, 90, 21)
            pair.1.font = .monospacedDigitSystemFont(ofSize: 15, weight: .semibold)
            pair.1.alignment = .right
            add(pair.1, 448, y, 142, 22)
        }
        game.font = .systemFont(ofSize: 12)
        game.textColor = .secondaryLabelColor
        game.lineBreakMode = .byTruncatingTail
        add(game, 356, 87, 234, 20)
        add(label("最近 20 局 · 退出应用后清空", 12), 24, 22, 382, 20)
        start.bezelStyle = .rounded
        start.controlSize = .large
        start.target = self
        start.action = #selector(startRound)
        start.keyEquivalent = "\r"
        add(start, 458, 11, 137, 44)
    }

    required init?(coder: NSCoder) { nil }

    func present(_ history: TrainingHistory) {
        rounds = history.rounds
        picker.removeAllItems()
        for (index, result) in rounds.enumerated() {
            let time = result.finishedAt.formatted(date: .omitted, time: .shortened)
            let title = index == 0 ? "上一局" : "前 \(index + 1) 局"
            let mode = result.stats.mode == .micro ? "定心微调" : "三靶"
            let shape = result.targetPNG == nil ? "" : " · 头像"
            picker.addItem(withTitle: "\(title)    \(time)    ·    \(mode)\(shape)")
        }
        picker.isHidden = rounds.isEmpty
        start.title = rounds.isEmpty ? "开始训练" : "再练一局"
        selectRound()
        window?.center()
        window?.makeKeyAndOrderFront(nil)
    }

    @objc private func startRound() {
        let index = picker.indexOfSelectedItem
        onStart?(rounds.indices.contains(index) ? rounds[index].stats.mode : .classic)
    }

    @objc private func selectRound() {
        let index = picker.indexOfSelectedItem
        guard rounds.indices.contains(index) else {
            plot.target = nil
            plot.shots = []
            accuracy.stringValue = "—"
            fraction.stringValue = "开火后结束一局，即可查看落点。"
            legend.stringValue = "按 Esc、Q 或右键退出训练"
            for label in [score, streak, duration, game] { label.stringValue = "—" }
            return
        }
        let result = rounds[index]
        let board = result.stats.board
        let seconds = Int(result.elapsed)
        plot.target = result.targetPNG.flatMap { NSBitmapImageRep(data: $0)?.cgImage }
        plot.shots = result.stats.recentShots
        legend.stringValue = "最近 \(plot.shots.count) 枪 · 脱靶按最近靶心计算，远点贴边"
        accuracy.stringValue = String(format: "%.1f%%", board.accuracy * 100)
        fraction.stringValue = "命中 \(board.hits) / \(board.shots) 枪"
        if result.stats.mode == .micro {
            scoreTitle.stringValue = "首枪命中率"
            streakTitle.stringValue = "平均命中用时"
            if let seconds = result.stats.meanTimeToHit {
                streak.stringValue = seconds < 0.001 ? "<1 ms" : String(format: "%.0f ms", seconds * 1000)
            } else {
                streak.stringValue = "—"
            }
            score.stringValue = String(format: "%.1f%%", Double(result.stats.firstShotHits) * 100 / Double(result.stats.attemptedTargets))
            legend.stringValue = "最近 \(plot.shots.count) 枪 · 超出外圈的落点贴边显示"
        } else {
            scoreTitle.stringValue = "得分"
            streakTitle.stringValue = "最高连击"
            streak.stringValue = String(board.bestStreak)
            score.stringValue = String(board.score)
        }
        duration.stringValue = String(format: "%d:%02d", seconds / 60, seconds % 60)
        game.stringValue = result.sensitivity.profile.displayName + "  ·  " +
            result.sensitivity.value.formatted(.number.precision(.fractionLength(0...9)))
    }

    var probeLines: [String] {
        ["historyVisible=\(window?.isVisible ?? false)", "historyCount=\(rounds.count)",
         "historyAccuracy=\(accuracy.stringValue)", "historySamples=\(plot.shots.count)",
         "historyCustomTarget=\(plot.target != nil)"]
    }
}

@MainActor
private final class ShotPlot: NSView {
    var target: CGImage?
    var shots: [ShotOffset] = [] {
        didSet {
            needsDisplay = true
            setAccessibilityElement(true)
            setAccessibilityRole(.image)
            setAccessibilityLabel("最近 \(shots.count) 枪落点，命中 \(shots.filter(\.hit).count) 枪")
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        let mint = RangeArtwork.mint
        let coral = RangeArtwork.amber
        let center = CGPoint(x: bounds.midX, y: bounds.midY + 12)
        let radius: CGFloat = 76
        NSColor(srgbRed: 0.045, green: 0.084, blue: 0.11, alpha: 1).setFill()
        NSBezierPath(roundedRect: bounds, xRadius: 16, yRadius: 16).fill()
        ctx.saveGState()
        ctx.translateBy(x: center.x, y: center.y)
        func circle(_ r: CGFloat) -> CGRect { CGRect(x: -r, y: -r, width: r * 2, height: r * 2) }
        if let target {
            ctx.saveGState()
            ctx.setAlpha(0.38)
            ctx.draw(target, in: circle(radius))
            ctx.restoreGState()
        } else {
            ctx.setFillColor(mint.withAlphaComponent(0.055).cgColor)
            ctx.fillEllipse(in: circle(radius))
        }
        for r in target == nil ? [radius / 2, radius, radius * 1.4] : [radius * 1.4] {
            ctx.setStrokeColor((r == radius ? mint.withAlphaComponent(0.66) : .white.withAlphaComponent(0.16)).cgColor)
            ctx.strokeEllipse(in: circle(r))
        }
        ctx.setStrokeColor(NSColor.white.withAlphaComponent(0.22).cgColor)
        ctx.strokeLineSegments(between: [CGPoint(x: -118, y: 0), CGPoint(x: 118, y: 0),
                                         CGPoint(x: 0, y: -118), CGPoint(x: 0, y: 118)])
        ctx.saveGState()
        for tick in 0..<60 {
            let start: CGFloat = tick.isMultiple(of: 5) ? 101 : 104
            ctx.strokeLineSegments(between: [CGPoint(x: start, y: 0), CGPoint(x: 107, y: 0)])
            ctx.rotate(by: .pi / 30)
        }
        ctx.restoreGState()
        ctx.setLineCap(.round)
        for shot in shots {
            let scale = radius * min(1, 1.4 / max(0.001, hypot(shot.x, shot.y)))
            let x = shot.x * scale, y = shot.y * scale
            if shot.hit {
                ctx.setFillColor(mint.cgColor)
                ctx.fillEllipse(in: CGRect(x: x - 3.5, y: y - 3.5, width: 7, height: 7))
            } else {
                ctx.setStrokeColor(coral.cgColor)
                ctx.setLineWidth(2)
                ctx.strokeLineSegments(between: [CGPoint(x: x-3, y: y-3), CGPoint(x: x+3, y: y+3),
                                                 CGPoint(x: x-3, y: y+3), CGPoint(x: x+3, y: y-3)])
            }
        }
        ctx.restoreGState()
        for (text, color, x) in [("●  命中", mint, 88), ("×  脱靶", coral, 166)] {
            (text as NSString).draw(at: NSPoint(x: x, y: 10),
                                    withAttributes: [.foregroundColor: color, .font: NSFont.systemFont(ofSize: 12, weight: .medium)])
        }
    }
}

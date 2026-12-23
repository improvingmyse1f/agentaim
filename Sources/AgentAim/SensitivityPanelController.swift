import AgentAimCore
import AppKit
import UniformTypeIdentifiers

@MainActor
final class SensitivityPanelController: NSWindowController, NSTextFieldDelegate {
    private let profilePopup = NSPopUpButton(frame: .zero, pullsDown: false)
    private let displayModePopup = NSPopUpButton(frame: .zero, pullsDown: false)
    private let sensitivityField = NSTextField()
    private let dpiField = NSTextField()
    private let sight = NSSegmentedControl()
    private let color = NSSegmentedControl()
    private let surface = NSSegmentedControl()
    private let sample = NSImageView()
    private lazy var importTargetButton = NSButton(title: "导入头像", target: self, action: #selector(importTarget))
    private lazy var restoreTargetButton = NSButton(title: "恢复圆靶", target: self, action: #selector(restoreTarget))
    private var selectedTarget: CustomTarget?
    private let distanceLabel = NSTextField(labelWithString: "")
    private let autoStartCheckbox = NSButton(checkboxWithTitle: "Agent 工作时显示圆环", target: nil, action: nil)
    private let launchAtLoginCheckbox = NSButton(checkboxWithTitle: "登录时启动", target: nil, action: nil)
    private let equivalentLabel = NSTextField(labelWithString: "")
    private lazy var applyButton = NSButton(title: "应用", target: self, action: #selector(applySettings))
    private let validationLabel = NSTextField(labelWithString: "")
    private var displayedConfiguration = FPSSensitivity.defaultTactical
    private var csDisplayMode = FPSDisplayMode.widescreen16x9
    var onApply: ((FPSSensitivity, FPSDisplayMode, Bool, Bool) -> Bool)?

    init() {
        let panel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 510, height: 586),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        panel.title = "设置"
        panel.isReleasedWhenClosed = false
        super.init(window: panel)
        buildContent(in: panel)
    }

    required init?(coder: NSCoder) { nil }

    func present(
        configuration: FPSSensitivity,
        displayMode: FPSDisplayMode,
        autoStart: Bool,
        launchAtLogin: Bool
    ) {
        displayedConfiguration = configuration
        let style = RangeStyle.load()
        sight.selectedSegment = style.dot ? 1 : 0
        color.selectedSegment = style.cool ? 1 : 0
        surface.selectedSegment = style.solid ? 1 : 0
        selectedTarget = CustomTarget.load()
        refreshSample()
        csDisplayMode = displayMode
        profilePopup.selectItem(at: FPSGameProfile.allCases.firstIndex(of: configuration.profile) ?? 0)
        sensitivityField.stringValue = Self.format(configuration.value, maximumFractionDigits: 9)
        dpiField.stringValue = configuration.dpi.map {
            Self.format($0, maximumFractionDigits: 6)
        } ?? ""
        autoStartCheckbox.state = autoStart ? .on : .off
        launchAtLoginCheckbox.state = launchAtLogin ? .on : .off
        validationLabel.stringValue = "设置将在下一局生效"
        validationLabel.textColor = .secondaryLabelColor
        refreshDisplayModeControl(for: configuration.profile)
        refreshDistance()

        guard let window else { return }
        NSApplication.shared.activate(ignoringOtherApps: true)
        window.center()
        window.makeKeyAndOrderFront(nil)
        sensitivityField.selectText(nil)
    }

    var probeLines: [String] {
        [
            "settingsPanelVisible=\(window?.isVisible ?? false)",
            "settingsCustomTarget=\(selectedTarget != nil)",
            "settingsPanelTitle=\(window?.title ?? "nil")",
            "settingsPanelProfile=\(profilePopup.titleOfSelectedItem ?? "nil")",
            "settingsPanelDisplayMode=\(displayModePopup.titleOfSelectedItem ?? "nil")",
            "settingsPanelDisplayModeEnabled=\(displayModePopup.isEnabled)",
            "settingsPanelValue=\(sensitivityField.stringValue)",
            "settingsPanelDPI=\(dpiField.stringValue)",
            "settingsEquivalent=\(equivalentLabel.stringValue)",
            "settingsCanApply=\(applyButton.isEnabled)",
            "settingsPanelDistance=\(distanceLabel.stringValue)",
            "settingsPanelAutoStart=\(autoStartCheckbox.state == .on)",
            "settingsPanelLaunchAtLogin=\(launchAtLoginCheckbox.state == .on)"
        ]
    }

    func selectProfileForProbe(_ profile: FPSGameProfile) {
        guard let index = FPSGameProfile.allCases.firstIndex(of: profile) else { return }
        profilePopup.selectItem(at: index)
        profileChanged()
    }

    private func buildContent(in panel: NSPanel) {
        profilePopup.addItems(withTitles: FPSGameProfile.allCases.map(\.displayName))
        profilePopup.target = self
        profilePopup.action = #selector(profileChanged)

        displayModePopup.addItems(withTitles: FPSDisplayMode.allCases.map(\.displayName))
        displayModePopup.target = self
        displayModePopup.action = #selector(displayModeChanged)

        for field in [sensitivityField, dpiField] {
            field.alignment = .right
            field.delegate = self
            field.target = self
            field.action = #selector(valueChanged)
        }
        dpiField.placeholderString = "可选"
        validationLabel.font = .systemFont(ofSize: 12)
        applyButton.keyEquivalent = "\r"
        let cancelButton = NSButton(title: "取消", target: self, action: #selector(cancel))
        cancelButton.keyEquivalent = "\u{1b}"
        guard let content = panel.contentView else { return }
        func add(_ view: NSView, x: CGFloat, top: CGFloat, width: CGFloat, height: CGFloat = 24) {
            view.frame = NSRect(x: x, y: content.bounds.height - top - height, width: width, height: height)
            content.addSubview(view)
        }
        func label(_ text: String, x: CGFloat, top: CGFloat, width: CGFloat, heading: Bool = false) {
            let field = NSTextField(labelWithString: text)
            field.font = .systemFont(ofSize: heading ? 17 : 12, weight: heading ? .semibold : .regular)
            field.textColor = heading ? .labelColor : .secondaryLabelColor
            add(field, x: x, top: top, width: width)
        }
        label("瞄准手感", x: 24, top: 18, width: 190, heading: true)
        func input(_ title: String, _ view: NSView, x: CGFloat, top: CGFloat) {
            label(title, x: x, top: top, width: 215)
            view.setAccessibilityLabel(title)
            add(view, x: x, top: top + 21, width: 216, height: 26)
        }
        input("游戏", profilePopup, x: 24, top: 57)
        input("画面比例", displayModePopup, x: 268, top: 57)
        input("游戏内灵敏度", sensitivityField, x: 24, top: 117)
        input("鼠标 DPI", dpiField, x: 268, top: 117)

        let preview = NSBox()
        preview.boxType = .custom
        preview.borderWidth = 0
        preview.cornerRadius = 12
        preview.fillColor = .controlBackgroundColor
        add(preview, x: 24, top: 181, width: 462, height: 72)
        label("等效灵敏度", x: 38, top: 191, width: 212)
        label("转身距离", x: 278, top: 191, width: 196)
        for (i, field) in [equivalentLabel, distanceLabel].enumerated() {
            field.font = .monospacedDigitSystemFont(ofSize: 16, weight: .semibold)
            field.lineBreakMode = .byTruncatingTail
            add(field, x: i == 0 ? 38 : 278, top: 215, width: i == 0 ? 232 : 196)
        }
        sample.imageScaling = .scaleNone
        sample.wantsLayer = true
        sample.layer?.cornerRadius = 12
        sample.layer?.masksToBounds = true
        add(sample, x: 24, top: 273, width: 146, height: 79)
        importTargetButton.font = .systemFont(ofSize: 11)
        restoreTargetButton.font = .systemFont(ofSize: 11)
        add(importTargetButton, x: 22, top: 356, width: 76, height: 24)
        add(restoreTargetButton, x: 98, top: 356, width: 76, height: 24)
        let choices = [(sight, "准星  C", ["十字", "圆点"]), (color, "靶色  T", ["珊瑚红", "青蓝"]),
                       (surface, "背景  B", ["透明", "深色"])]
        for (index, option) in choices.enumerated() {
            let (control, name, labels) = option
            let top = CGFloat(273 + 38 * index)
            label(name, x: 192, top: top + 5, width: 80)
            control.segmentCount = labels.count
            control.trackingMode = .selectOne
            for (i, text) in labels.enumerated() {
                control.setLabel(text, forSegment: i)
                control.setWidth(100, forSegment: i)
            }
            control.setAccessibilityLabel(name)
            control.target = self
            control.action = #selector(refreshSample)
            add(control, x: 268, top: top, width: 216, height: 27)
        }
        label("启动与联动", x: 24, top: 398, width: 200, heading: true)
        add(autoStartCheckbox, x: 24, top: 432, width: 350)
        label("需接入 hooks，悬停 2 秒进入训练", x: 44, top: 457, width: 440)
        add(launchAtLoginCheckbox, x: 24, top: 482, width: 300)
        let separator = NSBox()
        separator.boxType = .separator
        add(separator, x: 24, top: 517, width: 462, height: 1)
        add(validationLabel, x: 24, top: 545, width: 276)
        add(cancelButton, x: 306, top: 534, width: 90, height: 36)
        add(applyButton, x: 398, top: 534, width: 94, height: 36)
    }

    private var style: RangeStyle {
        RangeStyle(dot: sight.selectedSegment == 1, cool: color.selectedSegment == 1,
                   solid: surface.selectedSegment == 1)
    }

    @objc private func refreshSample() {
        color.isEnabled = selectedTarget == nil
        restoreTargetButton.isEnabled = selectedTarget != nil
        let size = sample.bounds.size
        let selection = style
        let scale = window?.backingScaleFactor ?? 2
        guard let image = makeImage(pixelSize: size, scale: scale, draw: { ctx in
            if selection.solid {
                ctx.setFillColor(RangeArtwork.ground.cgColor)
                ctx.fill(CGRect(origin: .zero, size: size))
            } else {
                // Contrasting halves show how the same outline holds up over a light or dark desktop.
                ctx.setFillColor(NSColor(white: 0.98, alpha: 1).cgColor)
                ctx.fill(CGRect(origin: .zero, size: size))
                ctx.setFillColor(RangeArtwork.ground.cgColor)
                ctx.fill(CGRect(x: size.width / 2, y: 0, width: size.width / 2, height: size.height))
            }
            guard let target = selectedTarget?.image ?? RangeArtwork.target(scale: scale, cool: selection.cool),
                  let sight = RangeArtwork.sight(scale: scale, dot: selection.dot, size: 1) else { return }
            ctx.draw(target, in: CGRect(x: 17, y: 20, width: 38, height: 38))
            ctx.draw(target, in: CGRect(x: 91, y: 20, width: 38, height: 38))
            ctx.draw(sight, in: CGRect(x: 94, y: 23, width: 32, height: 32))
        }) else { return }
        sample.image = NSImage(cgImage: image, size: size)
    }

    @objc private func importTarget() {
        guard let window else { return }
        let picker = NSOpenPanel()
        picker.allowedContentTypes = [.image]
        picker.allowsMultipleSelection = false
        picker.canChooseDirectories = false
        picker.beginSheetModal(for: window) { [weak self] response in
            guard response == .OK, let self, let url = picker.url else { return }
            do {
                self.selectedTarget = try CustomTarget.read(from: url)
                self.refreshSample()
                self.refreshDistance()
            } catch {
                let alert = NSAlert()
                alert.messageText = "导入头像失败"
                alert.informativeText = error.localizedDescription
                alert.beginSheetModal(for: window)
            }
        }
    }

    @objc private func restoreTarget() {
        selectedTarget = nil
        refreshSample()
        refreshDistance()
    }

    @objc private func profileChanged() {
        guard profilePopup.indexOfSelectedItem >= 0 else { return }
        let newProfile = FPSGameProfile.allCases[profilePopup.indexOfSelectedItem]

        if displayedConfiguration.profile == .counterStrike2,
           displayModePopup.indexOfSelectedItem >= 0 {
            csDisplayMode = FPSDisplayMode.allCases[displayModePopup.indexOfSelectedItem]
        }

        // action 触发时下拉框已经切到新 profile，但输入框里的数字仍属于旧 profile。
        // 必须用上一次已知 profile 解释这个数字，再换算；否则 VALORANT 0.327 会被当成
        // CS2 0.327，表面切换了游戏，实际 cm/360 会偏 3.18 倍。
        guard let source = currentFields(profile: displayedConfiguration.profile) else {
            profilePopup.selectItem(at: FPSGameProfile.allCases.firstIndex(of: displayedConfiguration.profile) ?? 0)
            refreshDistance()
            return
        }
        let converted = source.converted(to: newProfile)
        displayedConfiguration = converted
        sensitivityField.stringValue = Self.format(converted.value, maximumFractionDigits: 9)
        dpiField.stringValue = converted.dpi.map {
            Self.format($0, maximumFractionDigits: 6)
        } ?? ""
        refreshDisplayModeControl(for: newProfile)
        refreshDistance()
    }

    @objc private func displayModeChanged() {
        guard displayedConfiguration.profile == .counterStrike2,
              displayModePopup.indexOfSelectedItem >= 0
        else { return }
        csDisplayMode = FPSDisplayMode.allCases[displayModePopup.indexOfSelectedItem]
    }

    private func refreshDisplayModeControl(for profile: FPSGameProfile) {
        let mode = profile == .valorant ? FPSDisplayMode.widescreen16x9 : csDisplayMode
        displayModePopup.selectItem(at: FPSDisplayMode.allCases.firstIndex(of: mode) ?? 0)
        displayModePopup.isEnabled = profile == .counterStrike2
    }

    @objc private func valueChanged() {
        if let configuration = currentFields() {
            displayedConfiguration = configuration
        }
        refreshDistance()
    }

    func controlTextDidChange(_ obj: Notification) {
        if let configuration = currentFields() {
            displayedConfiguration = configuration
        }
        refreshDistance()
    }

    private func refreshDistance() {
        guard let configuration = currentFields() else {
            distanceLabel.stringValue = "—"
            equivalentLabel.stringValue = "—"
            validationLabel.stringValue = "灵敏度和 DPI 须大于 0，DPI 可留空"
            validationLabel.textColor = .systemRed
            applyButton.isEnabled = false
            return
        }
        applyButton.isEnabled = true
        validationLabel.stringValue = "手感设置将在下一局生效"
        validationLabel.textColor = .secondaryLabelColor
        let other: FPSGameProfile = configuration.profile == .valorant ? .counterStrike2 : .valorant
        let name = other == .valorant ? "VALORANT" : "CS2"
        let value = configuration.converted(to: other).value
        equivalentLabel.stringValue = name + "  " + Self.format(value, maximumFractionDigits: 6)
        guard let distance = configuration.centimetersPer360 else {
            distanceLabel.stringValue = "填写 DPI 后显示"
            return
        }
        distanceLabel.stringValue = String(format: "%.1f cm/360", distance)
    }

    private func currentFields(profile explicitProfile: FPSGameProfile? = nil) -> FPSSensitivity? {
        let profile: FPSGameProfile
        if let explicitProfile {
            profile = explicitProfile
        } else {
            guard profilePopup.indexOfSelectedItem >= 0 else { return nil }
            profile = FPSGameProfile.allCases[profilePopup.indexOfSelectedItem]
        }
        let valueText = sensitivityField.stringValue.replacingOccurrences(of: ",", with: ".")
        let dpiText = dpiField.stringValue
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: ",", with: ".")
        guard let value = Double(valueText) else { return nil }
        let dpi: Double?
        if dpiText.isEmpty {
            dpi = nil
        } else if let parsedDPI = Double(dpiText) {
            dpi = parsedDPI
        } else {
            return nil
        }
        guard let configuration = FPSSensitivity(profile: profile, value: value, dpi: dpi),
              configuration.degreesPerCount > 0,
              (configuration.degreesPerCount / FPSGameProfile.counterStrike2.yawDegreesPerCount).isFinite,
              configuration.centimetersPer360?.isFinite != false else { return nil }
        return configuration
    }

    @objc private func applySettings() {
        guard let configuration = currentFields() else {
            validationLabel.stringValue = "灵敏度须大于 0；DPI 可留空，填写时也须大于 0"
            validationLabel.textColor = .systemRed
            NSSound.beep()
            return
        }
        displayedConfiguration = configuration
        guard onApply?(
            configuration,
            csDisplayMode,
            autoStartCheckbox.state == .on,
            launchAtLoginCheckbox.state == .on
        ) ?? true else {
            validationLabel.stringValue = "“登录时启动”设置失败，请稍后重试"
            validationLabel.textColor = .systemRed
            NSSound.beep()
            return
        }
        CustomTarget.store(selectedTarget?.pngData)
        style.save()
        window?.close()
    }

    @objc private func cancel() {
        window?.close()
    }

    private static func format(_ value: Double, maximumFractionDigits: Int) -> String {
        let formatter = NumberFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.numberStyle = .decimal
        formatter.usesGroupingSeparator = false
        formatter.minimumFractionDigits = 0
        formatter.maximumFractionDigits = maximumFractionDigits
        let formatted = formatter.string(from: NSNumber(value: value)) ?? String(value)
        return formatted == "0" && value != 0 ? String(value) : formatted
    }
}

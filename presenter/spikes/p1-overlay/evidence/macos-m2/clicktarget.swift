import AppKit
// A small window with one button under the screen centre; it records clicks and hover into files.
final class HoverButton: NSButton {
  override func updateTrackingAreas() {
    super.updateTrackingAreas()
    addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeAlways], owner: self, userInfo: nil))
  }
  override func mouseEntered(with e: NSEvent) { try? "entered".write(toFile: "/private/tmp/claude-501/gate/p1/hover.txt", atomically: true, encoding: .utf8) }
}
final class Target: NSObject, NSApplicationDelegate {
  var win: NSWindow!
  func applicationDidFinishLaunching(_ n: Notification) {
    let sc = NSScreen.main!.frame
    // Square E is the centre one, at about 74% x, 50% y of the control window on the capture; use the real screen centre.
    let w: CGFloat = 260, h: CGFloat = 120
    win = NSWindow(contentRect: NSRect(x: sc.midX - w/2, y: sc.midY - h/2, width: w, height: h), styleMask: [.titled], backing: .buffered, defer: false)
    win.title = "P1.2 target"
    win.level = .normal
    let b = HoverButton(title: "click me", target: self, action: #selector(hit))
    b.frame = NSRect(x: 20, y: 30, width: 220, height: 50)
    win.contentView!.addSubview(b)
    win.makeKeyAndOrderFront(nil)
    NSApp.activate(ignoringOtherApps: true)
    print("target window frame:", win.frame, "button centre on screen (top-left origin):", sc.midX, sc.height - win.frame.midY)
    fflush(stdout)
  }
  @objc func hit() { try? "clicked".write(toFile: "/private/tmp/claude-501/gate/p1/clicked.txt", atomically: true, encoding: .utf8) }
}
let app = NSApplication.shared
let d = Target(); app.delegate = d; app.setActivationPolicy(.regular); app.run()

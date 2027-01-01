// Reads the screen and uses the mouse and the keyboard, for try.sh.
//   photo FILE N          writes a magenta sample photo
//   expect SHOT TEXT      waits until TEXT is on the screen
//   colour SHOT           waits until a large magenta area is on the screen
//   click TEXT            clicks on TEXT
//   key K                 presses a key
import AppKit
import Vision

func fail(_ message: String) -> Never {
    print("::error title=macOS::\(message)")
    exit(1)
}

func capture(_ path: String) -> CGImage {
    let task = Process()
    task.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    task.arguments = ["-x", "-m", path]
    try! task.run()
    task.waitUntilExit()
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
        let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
    else { fail("The screen cannot be captured") }
    return image
}

func read(_ image: CGImage) -> [(text: String, box: CGRect)] {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = false
    try? VNImageRequestHandler(cgImage: image).perform([request])
    return (request.results ?? []).compactMap { found in
        found.topCandidates(1).first.map { ($0.string, found.boundingBox) }
    }
}

func magentaShare(_ image: CGImage) -> Double {
    let (w, h) = (320, 200)
    var pixels = [UInt8](repeating: 0, count: w * h * 4)
    let context = CGContext(
        data: &pixels, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
    let hits = stride(from: 0, to: pixels.count, by: 4).filter {
        pixels[$0] > 170 && pixels[$0 + 1] < 90 && pixels[$0 + 2] > 170
    }
    return Double(hits.count) / Double(w * h)
}

/// Repeats for up to 45 seconds. Starting the web view takes a while on a busy machine.
func wait(_ what: String, _ check: () -> Bool) {
    for _ in 0..<30 {
        if check() { return print("ok   \(what)") }
        Thread.sleep(forTimeInterval: 1.5)
    }
    let seen = read(capture("screens/failed.png")).map(\.text).joined(separator: " | ")
    fail("Not seen: \(what). On the screen: \(seen.prefix(1500))")
}

let arguments = Array(CommandLine.arguments.dropFirst())
switch arguments.first {
case "photo":
    let size = CGRect(x: 0, y: 0, width: 1500, height: 1000)
    let context = CGContext(
        data: nil, width: 1500, height: 1000, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    context.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 1, alpha: 1))
    context.fill(size)
    context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
    context.fill(CGRect(x: 200 * Int(arguments[2])!, y: 100, width: 80, height: 80))
    let file = URL(fileURLWithPath: arguments[1]) as CFURL
    let output = CGImageDestinationCreateWithURL(file, "public.jpeg" as CFString, 1, nil)!
    CGImageDestinationAddImage(output, context.makeImage()!, nil)
    if !CGImageDestinationFinalize(output) { fail("The sample photo cannot be written") }
case "expect":
    wait("text '\(arguments[2])'") {
        read(capture(arguments[1])).map(\.text).joined(separator: " ").contains(arguments[2])
    }
case "colour":
    wait("the photo itself") { magentaShare(capture(arguments[1])) > 0.05 }
case "click":
    let shot = NSTemporaryDirectory() + "click.png"
    guard let target = read(capture(shot)).first(where: { $0.text.contains(arguments[1]) }) else {
        fail("Nothing to click: \(arguments[1])")
    }
    let display = CGDisplayBounds(CGMainDisplayID())
    let point = CGPoint(x: target.box.midX * display.width, y: (1 - target.box.midY) * display.height)
    for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
        CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: .left)!
            .post(tap: .cghidEventTap)
        Thread.sleep(forTimeInterval: 0.2)
    }
case "key":
    let codes: [String: CGKeyCode] = ["k": 40]
    for down in [true, false] {
        CGEvent(keyboardEventSource: nil, virtualKey: codes[arguments[1]]!, keyDown: down)!
            .post(tap: .cghidEventTap)
        // Events of a program that ends right away can get lost
        Thread.sleep(forTimeInterval: 0.2)
    }
default:
    fail("Unknown command")
}

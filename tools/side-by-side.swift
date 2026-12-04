// swift side-by-side.swift <reference.pdf> <candidate.pdf> <output-prefix>
// Writes <output-prefix>-pN.png: page N of the reference (left) next to page N of the candidate (right).
import AppKit
import PDFKit

let arguments = CommandLine.arguments
guard arguments.count == 4,
      let reference = PDFDocument(url: URL(fileURLWithPath: arguments[1])),
      let candidate = PDFDocument(url: URL(fileURLWithPath: arguments[2])) else {
    FileHandle.standardError.write("usage: side-by-side <reference.pdf> <candidate.pdf> <output-prefix>\n".data(using: .utf8)!)
    exit(1)
}

let scale: CGFloat = 1.2
let gap: CGFloat = 24
let pageSize = CGSize(width: 595.28 * scale, height: 841.89 * scale)
print("pages: reference \(reference.pageCount), candidate \(candidate.pageCount)")

for index in 0..<max(reference.pageCount, candidate.pageCount) {
    let image = NSImage(size: NSSize(width: pageSize.width * 2 + gap, height: pageSize.height))
    image.lockFocus()
    NSColor.lightGray.setFill()
    NSRect(origin: .zero, size: image.size).fill()
    let context = NSGraphicsContext.current!.cgContext

    for (column, document) in [reference, candidate].enumerated() {
        let origin = CGPoint(x: CGFloat(column) * (pageSize.width + gap), y: 0)
        NSColor.white.setFill()
        NSRect(origin: origin, size: pageSize).fill()
        guard index < document.pageCount, let page = document.page(at: index) else { continue }
        context.saveGState()
        context.translateBy(x: origin.x, y: origin.y)
        context.scaleBy(x: scale, y: scale)
        page.draw(with: .mediaBox, to: context)
        context.restoreGState()
    }

    image.unlockFocus()
    let bitmap = NSBitmapImageRep(data: image.tiffRepresentation!)!
    try! bitmap.representation(using: .png, properties: [:])!
        .write(to: URL(fileURLWithPath: "\(arguments[3])-p\(index + 1).png"))
}

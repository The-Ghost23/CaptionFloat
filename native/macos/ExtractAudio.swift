import AVFoundation
import Foundation

@main
struct ExtractAudio {
    static func main() async {
        do {
            let arguments = CommandLine.arguments
            guard arguments.count == 3 else { throw ExtractionError.invalidArguments }
            let asset = AVURLAsset(url: URL(fileURLWithPath: arguments[1]))
            guard try await !asset.loadTracks(withMediaType: .audio).isEmpty else {
                throw ExtractionError.noAudio
            }
            guard let exporter = AVAssetExportSession(asset: asset, presetName: AVAssetExportPresetAppleM4A) else {
                throw ExtractionError.unsupported
            }
            try await exporter.export(to: URL(fileURLWithPath: arguments[2]), as: .m4a)
        } catch {
            FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
            exit(1)
        }
    }
}

enum ExtractionError: LocalizedError {
    case invalidArguments, noAudio, unsupported

    var errorDescription: String? {
        switch self {
        case .invalidArguments: "An input and output path are required."
        case .noAudio: "This video has no audio track."
        case .unsupported: "This video's audio could not be opened."
        }
    }
}

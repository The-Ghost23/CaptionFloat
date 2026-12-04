import AppKit
import AVFoundation
import CoreMedia
import ScreenCaptureKit

final class AudioMeter: NSObject, SCStreamOutput, @unchecked Sendable {
    private let lock = NSLock()
    private let live = CommandLine.arguments.contains("--live")
    private var pcm = Data()
    private var buffers = 0
    private var samples = 0

    func stream(_ stream: SCStream, didOutputSampleBuffer buffer: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .audio, buffer.isValid, buffer.numSamples > 0 else { return }
        lock.lock()
        buffers += 1
        samples += buffer.numSamples
        lock.unlock()
        if live { forward(buffer) }
    }

    private func forward(_ sample: CMSampleBuffer) {
        guard let description = sample.formatDescription,
              let format = AVAudioFormat(cmAudioFormatDescription: description) as AVAudioFormat?,
              format.sampleRate == 16_000, format.channelCount == 1,
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(sample.numSamples))
        else { return }
        buffer.frameLength = buffer.frameCapacity
        guard CMSampleBufferCopyPCMDataIntoAudioBufferList(
            sample, at: 0, frameCount: Int32(sample.numSamples), into: buffer.mutableAudioBufferList
        ) == noErr else { return }
        if let floats = buffer.floatChannelData?[0] {
            let values = (0..<sample.numSamples).map { index -> Int16 in
                let value = floats[index]
                guard value.isFinite else { return 0 }
                return Int16(max(-1, min(1, value)) * 32767).littleEndian
            }
            pcm.append(values.withUnsafeBytes { Data($0) })
        } else if let ints = buffer.int16ChannelData?[0] {
            pcm.append(Data(bytes: ints, count: 2 * sample.numSamples))
        } else {
            return
        }
        let chunkSize = 1_600 * 2
        while pcm.count >= chunkSize {
            let message = "audio\t" + pcm.prefix(chunkSize).base64EncodedString() + "\n"
            FileHandle.standardOutput.write(Data(message.utf8))
            pcm.removeFirst(chunkSize)
        }
    }

    func report() -> String {
        lock.lock()
        defer { lock.unlock() }
        return buffers == 0
            ? "No audio buffers arrived. Play something in the selected app and try again."
            : "Received \(buffers) audio buffers (\(samples) sample frames)."
    }
}

@MainActor
final class CaptureProbe: NSObject, SCContentSharingPickerObserver, SCStreamDelegate {
    private let picker = SCContentSharingPicker.shared
    private let meter = AudioMeter()
    private let live = CommandLine.arguments.contains("--live")
    private var stream: SCStream?
    private var selectionStarted = false

    func start() {
        let parent = getppid()
        Task { @MainActor in
            // End the probe if the desktop app closes with the picker open.
            while getppid() == parent {
                try? await Task.sleep(for: .seconds(1))
            }
            exit(EXIT_SUCCESS)
        }
        var pickerConfig = SCContentSharingPickerConfiguration()
        pickerConfig.allowedPickerModes = [.singleApplication]
        picker.defaultConfiguration = pickerConfig
        picker.add(self)
        picker.isActive = true
        picker.present()
    }

    nonisolated func contentSharingPicker(_ picker: SCContentSharingPicker, didCancelFor stream: SCStream?) {
        Task { @MainActor in
            if !selectionStarted { finish("Source selection canceled.") }
        }
    }

    nonisolated func contentSharingPickerStartDidFailWithError(_ error: Error) {
        Task { @MainActor in
            finish("Could not open the source picker. Check Screen & System Audio Recording permissions in System Settings. (\(error.localizedDescription))")
        }
    }

    nonisolated func contentSharingPicker(_ picker: SCContentSharingPicker, didUpdateWith filter: SCContentFilter, for stream: SCStream?) {
        Task { @MainActor in await capture(filter) }
    }

    nonisolated func stream(_ stream: SCStream, didStopWithError error: Error) {
        Task { @MainActor in finish("Audio capture ended: \(error.localizedDescription)") }
    }

    private func capture(_ filter: SCContentFilter) async {
        guard !selectionStarted else { return }
        selectionStarted = true
        let config = SCStreamConfiguration()
        config.capturesAudio = true
        config.excludesCurrentProcessAudio = true
        config.sampleRate = live ? 16_000 : 48_000
        config.channelCount = 1
        let stream = SCStream(filter: filter, configuration: config, delegate: self)
        self.stream = stream
        do {
            try stream.addStreamOutput(meter, type: .audio, sampleHandlerQueue: DispatchQueue(label: "app.captionfloat.audio"))
            try await stream.startCapture()
            if live {
                FileHandle.standardOutput.write(Data("ready\n".utf8))
                return
            }
            try await Task.sleep(for: .seconds(5))
            try await stream.stopCapture()
            finish(meter.report())
        } catch {
            finish("Could not capture audio. Check Screen & System Audio Recording permissions in System Settings. (\(error.localizedDescription))")
        }
    }

    private func finish(_ message: String) {
        picker.remove(self)
        picker.isActive = false
        let line = (live ? "end\t" : "") + message.replacingOccurrences(of: "\n", with: " ")
        FileHandle.standardOutput.write(Data((line + "\n").utf8))
        exit(EXIT_SUCCESS)
    }
}

@main
struct Main {
    @MainActor static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let probe = CaptureProbe()
        Task { @MainActor in probe.start() }
        app.run()
    }
}

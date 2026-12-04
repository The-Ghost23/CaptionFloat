"""Keep an in-process Whisper context warm for the live caption session."""
from ctypes import CDLL, POINTER, c_char_p, c_float, c_int, c_size_t, c_void_p
from ctypes import create_string_buffer
from os import fsencode

import numpy as np


class LocalWhisper:
    def __init__(self, library, model):
        self.library = CDLL(library)
        self.library.captionfloat_whisper_open.argtypes = [c_char_p, c_int]
        self.library.captionfloat_whisper_open.restype = c_void_p
        self.library.captionfloat_whisper_close.argtypes = [c_void_p]
        self.library.captionfloat_whisper_close.restype = None
        self.library.captionfloat_whisper_decode.argtypes = [
            c_void_p, POINTER(c_float), c_int, c_char_p, c_int, c_void_p, c_size_t
        ]
        self.library.captionfloat_whisper_decode.restype = c_int
        self.model = fsencode(model)
        self.gpu = True
        self.context = self.library.captionfloat_whisper_open(self.model, 1)
        if not self.context:
            self.use_cpu()

    def use_cpu(self):
        self.__exit__()
        self.gpu = False
        self.context = self.library.captionfloat_whisper_open(self.model, 0)
        if not self.context:
            raise RuntimeError("Could not load the offline Whisper model.")

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.context:
            self.library.captionfloat_whisper_close(self.context)
            self.context = None

    def transcribe(self, pcm, language, *, translate=False):
        if not pcm:
            return ""
        samples = np.frombuffer(pcm, dtype="<i2").astype(np.float32) / 32768
        output = create_string_buffer(16_384)
        args = (samples.ctypes.data_as(POINTER(c_float)), len(samples),
                language.encode("ascii"), int(translate), output, len(output))
        result = self.library.captionfloat_whisper_decode(self.context, *args)
        if result != 0 and self.gpu:
            self.use_cpu()
            result = self.library.captionfloat_whisper_decode(self.context, *args)
        if result != 0:
            raise RuntimeError("Whisper could not decode the current phrase.")
        return output.value.decode("utf-8").strip()

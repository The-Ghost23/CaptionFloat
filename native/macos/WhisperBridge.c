#include <stddef.h>
#include <string.h>
#include <whisper.h>
#include <ggml-backend.h>

struct whisper_context * captionfloat_whisper_open(const char * model, int gpu) {
    struct whisper_context_params config = whisper_context_default_params();
    if (ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU) == NULL) {
        ggml_backend_load_all_from_path("/opt/homebrew/opt/ggml/libexec");
    }
    if (ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU) == NULL) {
        return NULL;
    }
    config.use_gpu = gpu != 0;
    return whisper_init_from_file_with_params(model, config);
}

void captionfloat_whisper_close(struct whisper_context * context) {
    whisper_free(context);
}

int captionfloat_whisper_decode(
    struct whisper_context * context, const float * samples, int count,
    const char * language, int translate, char * text, size_t capacity
) {
    struct whisper_full_params config = whisper_full_default_params(
        translate ? WHISPER_SAMPLING_BEAM_SEARCH : WHISPER_SAMPLING_GREEDY
    );
    config.translate = translate != 0;
    config.beam_search.beam_size = 5;
    config.language = language;
    config.n_threads = 4;
    config.audio_ctx = translate ? 0 : 256;
    config.no_context = true;
    config.no_timestamps = true;
    config.print_progress = false;
    config.print_realtime = false;
    config.print_timestamps = false;
    if (!translate) {
        config.temperature_inc = 0.0f;
    }
    config.greedy.best_of = 1;

    int result = whisper_full(context, config, samples, count);
    if (result != 0) {
        return result;
    }

    size_t used = 0;
    for (int i = 0; i < whisper_full_n_segments(context); i++) {
        const char * segment = whisper_full_get_segment_text(context, i);
        size_t length = strlen(segment);
        if (length >= capacity - used) {
            return -1;
        }
        memcpy(text + used, segment, length);
        used += length;
    }
    text[used] = '\0';
    return 0;
}

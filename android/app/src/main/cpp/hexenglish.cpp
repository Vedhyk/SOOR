#include <jni.h>
#include <android/log.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <new>
#include <string>
#include <vector>

#include "transcribe.h"
#include "transcribe/vad.h"

// Faster English dictation (Labs): NVIDIA's Parakeet TDT-CTC 110M through transcribe.cpp, on the CPU only, from the
// file ModelStore verified. The library is loaded only while that switch is on.

// The dictation the person discarded (✕, or Home's Cancel), by MicCapture's job number, as in hexspeech.cpp.
// transcribe.cpp asks before each stretch of speech it decodes, so a discarded dictation ends there.
static std::atomic<jlong> abandoned{0};
// Why the last load failed (transcribe_status), so the app can tell running out of memory from an unusable file.
static std::atomic<int> failure{TRANSCRIBE_OK};

extern "C" JNIEXPORT jlong JNICALL
Java_ly_anoma_hex_speech_Parakeet_load(JNIEnv *env, jobject, jstring file, jint threads) {
    try {
        // Nothing transcribe.cpp logs reaches logcat: some of it names words it heard.
        static const bool quiet = [] { transcribe_log_set([](transcribe_log_level, const char *, void *) {}, nullptr); return true; }();
        (void) quiet;
        const char *path = env->GetStringUTFChars(file, nullptr);
        if (!path) { failure.store(TRANSCRIBE_ERR_OOM); return 0; }
        transcribe_model_load_params load;
        transcribe_model_load_params_init(&load);
        load.backend = TRANSCRIBE_BACKEND_CPU;
        transcribe_session_params options;
        transcribe_session_params_init(&options);
        options.n_threads = std::clamp<int>(threads, 1, 4);
        transcribe_session *session = nullptr;
        transcribe_status status = TRANSCRIBE_ERR_OOM;
        try {
            status = transcribe_open(path, &load, &options, &session);
        } catch (const std::bad_alloc &) {
            env->ReleaseStringUTFChars(file, path);
            failure.store(TRANSCRIBE_ERR_OOM);
            return 0;
        } catch (...) {
            env->ReleaseStringUTFChars(file, path);
            failure.store(-1);
            return 0;
        }
        env->ReleaseStringUTFChars(file, path);
        failure.store(status);
        return status == TRANSCRIBE_OK ? reinterpret_cast<jlong>(session) : 0;
    } catch (const std::bad_alloc &) {
        failure.store(TRANSCRIBE_ERR_OOM);
        return 0;
    } catch (...) {
        failure.store(-1);
        return 0;
    }
}

extern "C" JNIEXPORT jboolean JNICALL
Java_ly_anoma_hex_speech_Parakeet_outOfMemory(JNIEnv *, jobject) { return failure.load() == TRANSCRIBE_ERR_OOM; }

extern "C" JNIEXPORT void JNICALL
Java_ly_anoma_hex_speech_Parakeet_free(JNIEnv *, jobject, jlong handle) {
    try { transcribe_close(reinterpret_cast<transcribe_session *>(handle)); } catch (...) {}
}

extern "C" JNIEXPORT void JNICALL
Java_ly_anoma_hex_speech_Parakeet_abort(JNIEnv *, jobject, jlong job) { abandoned.store(job); }

extern "C" JNIEXPORT jbyteArray JNICALL
Java_ly_anoma_hex_speech_Parakeet_decode(JNIEnv *env, jobject, jlong handle, jshortArray samples, jint count,
                                          jobjectArray vocabulary, jlong job) {
    try {
    auto session = reinterpret_cast<transcribe_session *>(handle);
    if (!session || !samples || count < 1 || count > env->GetArrayLength(samples)) return nullptr;
    std::vector<float> pcm(count);
    jshort page[2048];
    for (int i = 0; i < count; i += 2048) {
        const int n = std::min(2048, count - i);
        env->GetShortArrayRegion(samples, i, n, page);
        if (env->ExceptionCheck()) return nullptr;
        for (int j = 0; j < n; ++j) pcm[i + j] = page[j] / 32768.0f;
    }
    // Custom vocabulary: transcribe.cpp rescores Parakeet's reading of these terms, in priority order.
    std::vector<std::string> terms;
    const jsize n = vocabulary ? env->GetArrayLength(vocabulary) : 0;
    for (jsize i = 0; i < n; ++i) {
        auto term = static_cast<jstring>(env->GetObjectArrayElement(vocabulary, i));
        if (!term) continue;
        const char *chars = env->GetStringUTFChars(term, nullptr);
        if (chars) { terms.emplace_back(chars); env->ReleaseStringUTFChars(term, chars); }
        env->DeleteLocalRef(term);
        if (env->ExceptionCheck()) return nullptr;
    }
    std::vector<const char *> words;
    for (const auto &term : terms) words.push_back(term.c_str());
    transcribe_run_params params;
    transcribe_run_params_init(&params);
    params.vocabulary = words.empty() ? nullptr : words.data();
    params.n_vocabulary = static_cast<int32_t>(words.size());
    // Each word's start and end, for SentenceEnds (Kotlin): the text is the same with or without them, and they cost
    // no measurable time.
    params.timestamps = TRANSCRIBE_TIMESTAMPS_WORD;
    struct AbortGuard {
        transcribe_session *s;
        ~AbortGuard() { transcribe_set_abort_callback(s, nullptr, nullptr); }
    } clear_abort{session};
    transcribe_set_abort_callback(session, [](void *mine) { return abandoned.load() == *static_cast<const jlong *>(mine); }, &job);
#ifndef NDEBUG
    const auto started = std::chrono::steady_clock::now();
#endif
    const transcribe_status status = transcribe_run(session, pcm.data(), count, &params);
#ifndef NDEBUG
    // As hexspeech.cpp's line: the engine and outcome only, never audio or words.
    const auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now() - started).count();
    __android_log_print(ANDROID_LOG_DEBUG, "HexSpeech", "english %s in %lld ms, %d samples, %d terms",
                        status == TRANSCRIBE_OK ? "complete" : status == TRANSCRIBE_ERR_ABORTED ? "abandoned" : "failed",
                        static_cast<long long>(ms), count, static_cast<int>(words.size()));
#endif
    if (status != TRANSCRIBE_OK) return nullptr;
    const char *text = transcribe_full_text(session);
    if (!text) return nullptr;
    // The text on the first line, then one "start\tend\tword" line (milliseconds) per word.
    std::string bytes(text);
    for (char &ch : bytes) if (ch == '\n') ch = ' ';
    const int n_words = transcribe_n_words(session);
    for (int i = 0; i < n_words; ++i) {
        transcribe_word word;
        transcribe_word_init(&word);
        if (transcribe_get_word(session, i, &word) != TRANSCRIBE_OK || !word.text) continue;
        bytes += '\n' + std::to_string(word.t0_ms) + '\t' + std::to_string(word.t1_ms) + '\t' + word.text;
    }
    // JNI's modified UTF-8 is not standard UTF-8 (notably for supplementary code points).
    auto result = env->NewByteArray(static_cast<jsize>(bytes.size()));
    if (result) env->SetByteArrayRegion(result, 0, static_cast<jsize>(bytes.size()), reinterpret_cast<const jbyte *>(bytes.data()));
    return result;
    } catch (...) {
        return nullptr;
    }
}

// Silero VAD v6.2 (pure ggml, MIT weights): optional streaming & offline voice activity detection
// sharing libhexenglish.so so no extra .so library or runtime dependency is added.
struct VadHandle {
    transcribe_model *model = nullptr;
    transcribe_vad_session *session = nullptr;
};

static void silence_transcribe_logs() {
    static const bool quiet = [] {
        transcribe_log_set([](transcribe_log_level, const char *, void *) {}, nullptr);
        return true;
    }();
    (void) quiet;
}

extern "C" JNIEXPORT jlong JNICALL
Java_ly_anoma_hex_speech_SileroVad_open(JNIEnv *env, jobject, jstring file, jint threads) {
    try {
        silence_transcribe_logs();
        const char *path = file ? env->GetStringUTFChars(file, nullptr) : nullptr;
        if (!path) return 0;

        transcribe_model_load_params load;
        transcribe_model_load_params_init(&load);
        load.backend = TRANSCRIBE_BACKEND_CPU;

        transcribe_model *model = nullptr;
        const transcribe_status mstatus = transcribe_model_load_file(path, &load, &model);
        env->ReleaseStringUTFChars(file, path);
        if (mstatus != TRANSCRIBE_OK || !model) {
            transcribe_model_free(model);
            return 0;
        }

        transcribe_vad_session_params sparams;
        transcribe_vad_session_params_init(&sparams);
        sparams.n_threads = std::clamp<int>(threads, 1, 2);

        transcribe_vad_session *session = nullptr;
        const transcribe_status sstatus = transcribe_vad_session_init(model, &sparams, &session);
        if (sstatus != TRANSCRIBE_OK || !session) {
            transcribe_vad_session_free(session);
            transcribe_model_free(model);
            return 0;
        }

        auto *handle = new VadHandle{model, session};
        return reinterpret_cast<jlong>(handle);
    } catch (...) {
        return 0;
    }
}

extern "C" JNIEXPORT void JNICALL
Java_ly_anoma_hex_speech_SileroVad_close(JNIEnv *, jobject, jlong handle) {
    try {
        auto *h = reinterpret_cast<VadHandle *>(handle);
        if (!h) return;
        transcribe_vad_session_free(h->session);
        transcribe_model_free(h->model);
        delete h;
    } catch (...) {}
}

extern "C" JNIEXPORT void JNICALL
Java_ly_anoma_hex_speech_SileroVad_reset(JNIEnv *, jobject, jlong handle) {
    try {
        auto *h = reinterpret_cast<VadHandle *>(handle);
        if (h && h->session) transcribe_vad_stream_reset(h->session);
    } catch (...) {}
}

extern "C" JNIEXPORT jfloat JNICALL
Java_ly_anoma_hex_speech_SileroVad_feed(JNIEnv *env, jobject, jlong handle,
                                        jshortArray samples, jint offset, jint count) {
    try {
        auto *h = reinterpret_cast<VadHandle *>(handle);
        if (!h || !h->session || !samples || offset < 0 || count <= 0) return -1.0f;
        const jsize len = env->GetArrayLength(samples);
        if (offset + count > len) return -1.0f;

        std::vector<float> pcm(count);
        jshort page[2048];
        for (int i = 0; i < count; i += 2048) {
            const int n = std::min(2048, count - i);
            env->GetShortArrayRegion(samples, offset + i, n, page);
            if (env->ExceptionCheck()) return -1.0f;
            for (int j = 0; j < n; ++j) pcm[i + j] = page[j] / 32768.0f;
        }

        if (transcribe_vad_stream_feed(h->session, pcm.data(), count) != TRANSCRIBE_OK) return -1.0f;
        transcribe_vad_result result;
        transcribe_vad_result_init(&result);
        if (transcribe_vad_get_result(h->session, &result) != TRANSCRIBE_OK || result.n_probs <= 0) return -1.0f;
        const float *probs = transcribe_vad_probs(h->session);
        if (!probs) return -1.0f;

        float best = 0.0f;
        for (int i = 0; i < result.n_probs; ++i) {
            if (probs[i] > best) best = probs[i];
        }
        return best;
    } catch (...) {
        return -1.0f;
    }
}

extern "C" JNIEXPORT jintArray JNICALL
Java_ly_anoma_hex_speech_SileroVad_speechSpan(JNIEnv *env, jobject, jlong handle,
                                              jshortArray samples, jint count,
                                              jdouble threshold, jint minSpeechMs,
                                              jint minSilenceMs, jint speechPadMs) {
    try {
        auto *h = reinterpret_cast<VadHandle *>(handle);
        if (!h || !h->session || !samples || count <= 0 || count > env->GetArrayLength(samples)) return nullptr;

        std::vector<float> pcm(count);
        jshort page[2048];
        for (int i = 0; i < count; i += 2048) {
            const int n = std::min(2048, count - i);
            env->GetShortArrayRegion(samples, i, n, page);
            if (env->ExceptionCheck()) return nullptr;
            for (int j = 0; j < n; ++j) pcm[i + j] = page[j] / 32768.0f;
        }

        transcribe_vad_params params;
        transcribe_vad_params_init(&params);
        params.threshold = std::clamp(static_cast<double>(threshold), 0.0, 1.0);
        params.min_speech_ms = std::max(0, static_cast<int>(minSpeechMs));
        params.min_silence_ms = std::max(0, static_cast<int>(minSilenceMs));
        params.speech_pad_ms = std::max(0, static_cast<int>(speechPadMs));

        if (transcribe_vad_run(h->session, pcm.data(), count, &params) != TRANSCRIBE_OK) return nullptr;
        transcribe_vad_result result;
        transcribe_vad_result_init(&result);
        if (transcribe_vad_get_result(h->session, &result) != TRANSCRIBE_OK) return nullptr;
        if (result.n_segments <= 0) return env->NewIntArray(0);

        transcribe_vad_segment first_seg, last_seg;
        transcribe_vad_segment_init(&first_seg);
        transcribe_vad_segment_init(&last_seg);
        if (transcribe_vad_get_segment(h->session, 0, &first_seg) != TRANSCRIBE_OK) return nullptr;
        if (transcribe_vad_get_segment(h->session, result.n_segments - 1, &last_seg) != TRANSCRIBE_OK) return nullptr;

        jint span[2] = {
            static_cast<jint>(std::clamp<int64_t>(first_seg.start_sample, 0, count)),
            static_cast<jint>(std::clamp<int64_t>(last_seg.end_sample, 0, count)),
        };
        jintArray out = env->NewIntArray(2);
        if (out) env->SetIntArrayRegion(out, 0, 2, span);
        return out;
    } catch (...) {
        return nullptr;
    }
}

// The JNI layer of the Android package: what `Native.kt` declares, on the core's C interface
// (src/capi/include/math_motif.h). scripts/build-android.sh compiles it with the NDK and links it
// with the core into libmath_motif.so.
//
// A parsed tree crosses in one array of bytes, and so does a layout: one call for a formula of any
// size. The core writes both, in src/capi/src/bytes.rs, which says what the bytes are, and `Tree.kt`
// and `LayoutBytes.kt` read them. A tree that an app builds crosses the other way an element at a
// time, into an `MMLTree` of the core's, which says of each element whether it has a use for it.
//
// Text is UTF-8 on the core's side and UTF-16 on Java's. JNI's own conversions read and write a
// variant of UTF-8 without characters past U+FFFF, which mathematics is full of, so the two here are
// this file's own.
//
// Java finds none of these functions by its name: `JNI_OnLoad`, at the end, registers each with the
// signature that `Native.kt` declares it with, and the package refuses a library that has one that
// `Native.kt` has not.
//
// The core goes on with a stack of its own where a thread has little left (`limits::with_stack`), and
// may call back from there. ART refuses a call into Java from a stack it does not know as the
// thread's, so such a call is handed to a thread of this file's and waited for (`call_java`).
//
// An exception that a callback throws cannot cross the core. The call from Java that led to it keeps
// it (`Entry`) and throws it once the core has returned.

#include <jni.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "math_motif.h"

static JavaVM *machine;
static jclass native_class;
static jclass string_class;
static jmethodID failure_method;
static jmethodID face_for_method;
static jmethodID face_named_method;
static jmethodID ink_method;
static jmethodID compose_method;
static jmethodID decode_method;

// The function that `JNI_OnLoad` could not register as `Native.kt` declares it, where there is one.
static const JNINativeMethod *not_registered;

// Its name and its signature, or NULL when every function is registered.
JNIEXPORT jstring JNICALL Java_com_vocaro_mathmotif_Native_unregistered(JNIEnv *env, jclass type) {
    (void)type;
    if (!not_registered) return NULL;
    char text[512];
    snprintf(text, sizeof text, "%s%s", not_registered->name, not_registered->signature);
    return (*env)->NewStringUTF(env, text);
}

// MARK: Calling Java

// Where the calling thread's own stack is: zero until `note_stack` has looked.
static __thread uintptr_t stack_low, stack_high;

// Finds the stack of the thread that calls. Every function Java calls begins with this, which is
// on that stack.
static void note_stack(void) {
    if (stack_high) return;
    pthread_attr_t attributes;
    void *base = NULL;
    size_t size = 0;
    if (pthread_getattr_np(pthread_self(), &attributes) == 0) {
        pthread_attr_getstack(&attributes, &base, &size);
        pthread_attr_destroy(&attributes);
    }
    // A stack that cannot be found is taken to be everywhere: its calls go straight to Java.
    stack_low = size ? (uintptr_t)base : 0;
    stack_high = size ? (uintptr_t)base + size : UINTPTR_MAX;
}

static JNIEnv *environment(void) {
    JNIEnv *env = NULL;
    jint status = (*machine)->GetEnv(machine, (void **)&env, JNI_VERSION_1_6);
    if (status == JNI_EDETACHED) status = (*machine)->AttachCurrentThreadAsDaemon(machine, &env, NULL);
    return status == JNI_OK ? env : NULL;
}

typedef void (*JavaCall)(JNIEnv *env, void *argument);

typedef struct {
    JavaCall call;
    void *argument;
    bool is_run;
    bool is_done;
} Job;

// One caller at a time has the helper.
static pthread_mutex_t helper_turn = PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t job_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t job_posted = PTHREAD_COND_INITIALIZER;
static pthread_cond_t job_done = PTHREAD_COND_INITIALIZER;
static Job *job;
static bool is_helper_started;

static void *help(void *unused) {
    (void)unused;
    JNIEnv *env = environment();
    pthread_mutex_lock(&job_lock);
    for (;;) {
        while (!job) pthread_cond_wait(&job_posted, &job_lock);
        Job *current = job;
        pthread_mutex_unlock(&job_lock);
        if (env) current->call(env, current->argument);
        current->is_run = env != NULL;
        pthread_mutex_lock(&job_lock);
        job = NULL;
        current->is_done = true;
        pthread_cond_broadcast(&job_done);
    }
    return NULL;
}

// Runs `call` where it may call Java: here, on the thread's own stack, and otherwise on the helper
// thread while this one waits. Where no thread can be had, `call` does not run, `argument` keeps the
// answer it came with, and this returns false. A call that runs an app's code, or makes local
// references, goes through `call_back`.
static bool call_java(JavaCall call, void *argument) {
    note_stack();
    uintptr_t here = (uintptr_t)__builtin_frame_address(0);
    if (here >= stack_low && here < stack_high) {
        JNIEnv *env = environment();
        if (env) call(env, argument);
        return env != NULL;
    }
    pthread_mutex_lock(&helper_turn);
    pthread_mutex_lock(&job_lock);
    if (!is_helper_started) {
        pthread_t thread;
        is_helper_started = pthread_create(&thread, NULL, help, NULL) == 0;
        if (is_helper_started) pthread_detach(thread);
    }
    Job posted = {call, argument, false, false};
    if (is_helper_started) {
        job = &posted;
        pthread_cond_signal(&job_posted);
        while (!posted.is_done) pthread_cond_wait(&job_done, &job_lock);
    }
    pthread_mutex_unlock(&job_lock);
    pthread_mutex_unlock(&helper_turn);
    return posted.is_run;
}

// Throws an `OutOfMemoryError` that says for what.
static void throw_out_of_memory(JNIEnv *env, const char *purpose) {
    jclass error = (*env)->FindClass(env, "java/lang/OutOfMemoryError");
    if (error) (*env)->ThrowNew(env, error, purpose);
}

// A call from Java into the core that may call back: what came of its callbacks. The thread's innermost
// is `entry`, since a callback may call this library. The core calls back on the thread that called
// it, whatever stack it is on by then, so that thread finds its own.
typedef struct Entry {
    struct Entry *outer;
    // The first exception that a callback threw, as a global reference.
    jthrowable failure;
    // Whether a callback did not run, for want of a thread.
    bool is_unserved;
} Entry;

static __thread Entry *entry;

static void enter(Entry *made) {
    note_stack();
    *made = (Entry){entry, NULL, false};
    entry = made;
}

// Ends what `enter` began, once the core has returned. Throws what a callback threw, and returns
// whether it did: the core's answer is then to be freed and not used.
static bool leave(JNIEnv *env, Entry *made) {
    entry = made->outer;
    if (made->failure) {
        (*env)->Throw(env, made->failure);
        (*env)->DeleteGlobalRef(env, made->failure);
    } else if (made->is_unserved) {
        throw_out_of_memory(env, "a thread for a callback");
    }
    return made->failure || made->is_unserved;
}

// A call in a frame of local references of its own, which are freed when it returns: a layout makes
// such calls by the thousand.
typedef struct {
    JavaCall call;
    void *argument;
    // What it threw, as a global reference.
    jthrowable failure;
} Framed;

static void framed(JNIEnv *env, void *argument) {
    Framed *inner = argument;
    bool is_framed = (*env)->PushLocalFrame(env, 16) == JNI_OK;
    if (is_framed) inner->call(env, inner->argument);
    jthrowable thrown = (*env)->ExceptionOccurred(env);
    if (thrown) {
        (*env)->ExceptionClear(env);
        inner->failure = (*env)->NewGlobalRef(env, thrown);
        (*env)->DeleteLocalRef(env, thrown);
    }
    if (is_framed) (*env)->PopLocalFrame(env, NULL);
}

static void describe(JNIEnv *env, void *failure) {
    (*env)->Throw(env, failure);
    (*env)->ExceptionDescribe(env);
    (*env)->ExceptionClear(env);
}

static void drop_reference(JNIEnv *env, void *reference) {
    (*env)->DeleteGlobalRef(env, reference);
}

// Gives up a global reference, from any thread and any stack.
static void release_reference(void *reference) {
    if (reference) call_java(drop_reference, reference);
}

static void drop_weak_reference(JNIEnv *env, void *reference) {
    (*env)->DeleteWeakGlobalRef(env, reference);
}

static void release_weak_reference(void *reference) {
    if (reference) call_java(drop_weak_reference, reference);
}

// Runs a callback of the core's, which returns to it in every case. The thread's `entry` keeps the first
// exception for its caller. Without an entry, the log has it.
static void call_back(JavaCall call, void *argument) {
    Framed inner = {call, argument, NULL};
    bool is_run = call_java(framed, &inner);
    if (entry && !is_run) entry->is_unserved = true;
    if (!inner.failure) return;
    if (entry && !entry->failure) {
        entry->failure = inner.failure;
        return;
    }
    if (!entry) call_java(describe, inner.failure);
    release_reference(inner.failure);
}

// A pointer of the core's as Java has it, with zeros above it where a pointer has 32 bits: `bytes.rs` writes
// the address of a face so, and `Fonts.kt` finds the face by that number.
static jlong java_pointer(const void *pointer) {
    return (jlong)(uintptr_t)pointer;
}

// MARK: Text

// UTF-16 for `text`, in `units`, which has room for one unit for each of its bytes. What is not
// UTF-8 reads as U+FFFD. Returns how many units there are.
static jsize utf16(MMLString text, jchar *units) {
    const uint8_t *bytes = (const uint8_t *)text.data;
    size_t place = 0;
    jsize count = 0;
    while (place < text.length) {
        uint32_t character = bytes[place];
        size_t more;
        uint32_t least;
        if (character < 0x80) {
            units[count++] = (jchar)character;
            place++;
            continue;
        } else if (character >= 0xC2 && character < 0xE0) {
            more = 1, least = 0x80, character &= 0x1F;
        } else if (character >= 0xE0 && character < 0xF0) {
            more = 2, least = 0x800, character &= 0x0F;
        } else if (character >= 0xF0 && character < 0xF5) {
            more = 3, least = 0x10000, character &= 0x07;
        } else {
            units[count++] = 0xFFFD;
            place++;
            continue;
        }
        size_t read = 0;
        while (read < more && place + 1 + read < text.length && (bytes[place + 1 + read] & 0xC0) == 0x80) {
            character = character << 6 | (bytes[place + 1 + read] & 0x3F);
            read++;
        }
        if (read < more || character < least || character > 0x10FFFF || (character >= 0xD800 && character < 0xE000)) {
            units[count++] = 0xFFFD;
            place++;
        } else if (character < 0x10000) {
            units[count++] = (jchar)character;
            place += more + 1;
        } else {
            units[count++] = (jchar)(0xD800 + ((character - 0x10000) >> 10));
            units[count++] = (jchar)(0xDC00 + ((character - 0x10000) & 0x3FF));
            place += more + 1;
        }
    }
    return count;
}

// A Java string of `text`, or NULL, with an `OutOfMemoryError` thrown, when memory runs out.
static jstring string_from(JNIEnv *env, MMLString text) {
    jchar few[256];
    jchar *units = text.length <= 256 ? few : malloc(text.length * sizeof(jchar));
    if (!units) {
        throw_out_of_memory(env, "text of the core's");
        return NULL;
    }
    jstring string = (*env)->NewString(env, units, utf16(text, units));
    if (units != few) free(units);
    return string;
}

// `string` as UTF-8, in memory at `*owned` for the caller to free. An unpaired surrogate becomes
// U+FFFD. Empty for NULL, and when memory runs out.
static MMLString utf8_from(JNIEnv *env, jstring string, char **owned) {
    *owned = NULL;
    MMLString none = {NULL, 0};
    if (!string) return none;
    jsize count = (*env)->GetStringLength(env, string);
    char *bytes = malloc((size_t)count * 3 + 1);
    if (!bytes) return none;
    const jchar *units = (*env)->GetStringCritical(env, string, NULL);
    if (!units) {
        free(bytes);
        return none;
    }
    size_t length = 0;
    for (jsize index = 0; index < count; index++) {
        uint32_t character = units[index];
        if (character >= 0xD800 && character < 0xDC00 && index + 1 < count && units[index + 1] >= 0xDC00 && units[index + 1] < 0xE000) {
            character = 0x10000 + ((character - 0xD800) << 10) + (units[++index] - 0xDC00);
        } else if (character >= 0xD800 && character < 0xE000) {
            character = 0xFFFD;
        }
        if (character < 0x80) {
            bytes[length++] = (char)character;
        } else if (character < 0x800) {
            bytes[length++] = (char)(0xC0 | character >> 6);
            bytes[length++] = (char)(0x80 | (character & 0x3F));
        } else if (character < 0x10000) {
            bytes[length++] = (char)(0xE0 | character >> 12);
            bytes[length++] = (char)(0x80 | (character >> 6 & 0x3F));
            bytes[length++] = (char)(0x80 | (character & 0x3F));
        } else {
            bytes[length++] = (char)(0xF0 | character >> 18);
            bytes[length++] = (char)(0x80 | (character >> 12 & 0x3F));
            bytes[length++] = (char)(0x80 | (character >> 6 & 0x3F));
            bytes[length++] = (char)(0x80 | (character & 0x3F));
        }
    }
    (*env)->ReleaseStringCritical(env, string, units);
    *owned = bytes;
    MMLString text = {bytes, length};
    return text;
}

static jobjectArray strings_of(JNIEnv *env, jsize count) {
    return (*env)->NewObjectArray(env, count, string_class, NULL);
}

// Throws what `Native.failure` makes of `status` and `detail`, and frees `detail`.
static void fail(JNIEnv *env, MMLStatus status, MMLText *detail) {
    jstring reason = string_from(env, mml_text_string(detail));
    mml_text_free(detail);
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
        reason = NULL;
    }
    jthrowable failure = (*env)->CallStaticObjectMethod(env, native_class, failure_method, (jint)status, reason);
    if (failure && !(*env)->ExceptionCheck(env)) (*env)->Throw(env, failure);
}

// MARK: Bytes to Java

// What the core writes for Java, in src/capi/src/bytes.rs: functions of the Android library alone,
// which no header declares. Each calls `take` once with the bytes, which last until it returns, and
// returns false, without a call, where there is nothing to write or more than a Java array holds.
typedef void (*TakeBytes)(void *context, const uint8_t *bytes, size_t length);
extern bool mml_tree_bytes(const MMLNode *node, void *context, TakeBytes take);
extern bool mml_layout_bytes(const MMLLayout *layout, void *context, TakeBytes take);

typedef struct {
    JNIEnv *env;
    jbyteArray array;
} Taken;

static void take_bytes(void *context, const uint8_t *bytes, size_t length) {
    Taken *taken = context;
    JNIEnv *env = taken->env;
    taken->array = (*env)->NewByteArray(env, (jsize)length);
    if (taken->array) (*env)->SetByteArrayRegion(env, taken->array, 0, (jsize)length, (const jbyte *)bytes);
}

// The array that `is_written` says `taken` has. Throws `internal` for bytes that were not written, which
// are more than an array can have and past every bound on a formula, and leaves what Java threw where it could not make the array.
static jbyteArray array_from(JNIEnv *env, bool is_written, const Taken *taken) {
    if (!is_written) fail(env, MML_STATUS_INTERNAL, NULL);
    return taken->array;
}

// MARK: Trees

// `string` as `utf8_from` gives it. Where memory runs out this throws an `OutOfMemoryError`, since a
// tree without some of its text is another formula. Returns whether it did not.
static bool tree_text(JNIEnv *env, jstring string, char **owned, MMLString *text) {
    *text = utf8_from(env, string, owned);
    if (!string || *owned) return true;
    if (!(*env)->ExceptionCheck(env)) throw_out_of_memory(env, "the text of a formula");
    return false;
}

// An `MMLTree`, for `Tree.kt` to hand a tree of the app's over to.
JNIEXPORT jlong JNICALL Java_com_vocaro_mathmotif_Native_treeNew(JNIEnv *env, jclass type) {
    (void)env, (void)type;
    note_stack();
    return java_pointer(mml_tree_new());
}

JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_treeFree(JNIEnv *env, jclass type, jlong tree) {
    (void)env, (void)type;
    note_stack();
    mml_tree_free((MMLTree *)(intptr_t)tree);
}

// Offers the tree the next element, and returns whether it is now open: `mml_tree_open`.
JNIEXPORT jboolean JNICALL Java_com_vocaro_mathmotif_Native_treeOpen(JNIEnv *env, jclass type, jlong tree, jstring name) {
    (void)type;
    note_stack();
    char *owned;
    MMLString text;
    if (!tree_text(env, name, &owned, &text)) return JNI_FALSE;
    bool is_open = mml_tree_open((MMLTree *)(intptr_t)tree, text);
    free(owned);
    return is_open ? JNI_TRUE : JNI_FALSE;
}

// Gives the element that is open its attributes, a name and then its value for each, and its text.
JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_treeFill(JNIEnv *env, jclass type, jlong tree, jobjectArray attributes, jstring text) {
    (void)type;
    note_stack();
    MMLTree *open = (MMLTree *)(intptr_t)tree;
    jsize count = attributes ? (*env)->GetArrayLength(env, attributes) : 0;
    for (jsize index = 0; index + 1 < count; index += 2) {
        jstring name = (*env)->GetObjectArrayElement(env, attributes, index);
        jstring value = (*env)->GetObjectArrayElement(env, attributes, index + 1);
        char *owned_name = NULL, *owned_value = NULL;
        MMLString name_text, value_text;
        bool is_read = tree_text(env, name, &owned_name, &name_text) && tree_text(env, value, &owned_value, &value_text);
        if (is_read) mml_tree_set_attribute(open, name_text, value_text);
        free(owned_name);
        free(owned_value);
        if (!is_read) return;
        (*env)->DeleteLocalRef(env, name);
        (*env)->DeleteLocalRef(env, value);
    }
    char *owned;
    MMLString content;
    if (!tree_text(env, text, &owned, &content)) return;
    if (content.length) mml_tree_set_text(open, content);
    free(owned);
}

// Places the element that is open, an `malignmark`, in its token's text, in UTF-16 units.
JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_treeSetTokenTextOffset(JNIEnv *env, jclass type, jlong tree, jlong offset) {
    (void)env, (void)type;
    note_stack();
    mml_tree_set_token_text_offset_utf16((MMLTree *)(intptr_t)tree, offset);
}

// Has the elements keep their places in the app's tree: before the first is offered.
JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_treeKeepPlaces(JNIEnv *env, jclass type, jlong tree) {
    (void)env, (void)type;
    note_stack();
    mml_tree_keep_places((MMLTree *)(intptr_t)tree);
}

// Counts elements that are not offered. False when the rest need not be counted.
JNIEXPORT jboolean JNICALL Java_com_vocaro_mathmotif_Native_treePassOver(JNIEnv *env, jclass type, jlong tree, jint count) {
    (void)env, (void)type;
    note_stack();
    return count >= 0 && mml_tree_pass_over((MMLTree *)(intptr_t)tree, (size_t)count) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL Java_com_vocaro_mathmotif_Native_treeWantsChild(JNIEnv *env, jclass type, jlong tree) {
    (void)env, (void)type;
    note_stack();
    return mml_tree_wants_child((MMLTree *)(intptr_t)tree) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_treeClose(JNIEnv *env, jclass type, jlong tree) {
    (void)env, (void)type;
    note_stack();
    mml_tree_close((MMLTree *)(intptr_t)tree);
}

JNIEXPORT jstring JNICALL Java_com_vocaro_mathmotif_Native_treeExceeded(JNIEnv *env, jclass type, jlong tree) {
    (void)type;
    note_stack();
    return string_from(env, mml_tree_exceeded((const MMLTree *)(intptr_t)tree));
}

// The `src`s of the tree's `mglyph`s, each once, in the markup's order.
JNIEXPORT jobjectArray JNICALL Java_com_vocaro_mathmotif_Native_treeSources(JNIEnv *env, jclass type, jlong tree) {
    (void)type;
    note_stack();
    const MMLTree *made = (const MMLTree *)(intptr_t)tree;
    size_t count = mml_tree_source_count(made);
    if (count > INT32_MAX) count = 0;
    jobjectArray sources = strings_of(env, (jsize)count);
    for (size_t index = 0; sources && index < count; index++) {
        jstring source = string_from(env, mml_tree_source(made, index));
        if (!source) return NULL;
        (*env)->SetObjectArrayElement(env, sources, (jsize)index, source);
        (*env)->DeleteLocalRef(env, source);
    }
    return sources;
}

// A document for `Native.decode`, and what came of it.
typedef struct {
    MMLString encoding;
    const uint8_t *data;
    size_t length;
    MMLText *decoded;
    bool is_decoded;
} DecodeCall;

static void call_decode(JNIEnv *env, void *argument) {
    DecodeCall *call = argument;
    jstring name = string_from(env, call->encoding);
    if ((*env)->ExceptionCheck(env) || !name) return;
    jbyteArray document = (*env)->NewByteArray(env, (jsize)call->length);
    if ((*env)->ExceptionCheck(env) || !document) return;
    (*env)->SetByteArrayRegion(env, document, 0, (jsize)call->length, (const jbyte *)call->data);
    jbyteArray text = (*env)->CallStaticObjectMethod(env, native_class, decode_method, name, document);
    if ((*env)->ExceptionCheck(env) || !text) return;
    jbyte *bytes = (*env)->GetByteArrayElements(env, text, NULL);
    if (!bytes) return;
    MMLString decoded = {(const char *)bytes, (size_t)(*env)->GetArrayLength(env, text)};
    mml_text_append(call->decoded, decoded);
    (*env)->ReleaseByteArrayElements(env, text, bytes, JNI_ABORT);
    call->is_decoded = true;
}

// The `decode` of every document that is parsed: Android has the tables of the legacy encodings.
static bool decode_markup(void *context, MMLString encoding, const uint8_t *data, size_t length, MMLText *decoded) {
    (void)context;
    if (length > INT32_MAX) return false;
    DecodeCall call = {encoding, data, length, decoded, false};
    call_back(call_decode, &call);
    return call.is_decoded;
}

// The tree as `Tree.decode` reads it. With `places` it also gives that a source, for `sourceFree`, and the
// place of a fault.
static jbyteArray parse_formula(JNIEnv *env, jbyteArray data, bool latex, jlongArray places) {
    jsize length = (*env)->GetArrayLength(env, data);
    jbyte *bytes = (*env)->GetByteArrayElements(env, data, NULL);
    if (!bytes) return NULL;
    MMLNode *node = NULL;
    MMLText *detail = NULL;
    Entry made;
    enter(&made);
    const uint8_t *markup = (const uint8_t *)bytes;
    MMLSource *source = NULL;
    int64_t offset = -1;
    MMLStatus status;
    if (places) {
        status = latex ? mml_node_parse_latex_with_source(markup, (size_t)length, true, &node, &source, &offset, &detail)
            : mml_node_parse_with_source(markup, (size_t)length, NULL, decode_markup, true, &node, &source, &offset, &detail);
    } else {
        status = latex ? mml_node_parse_latex(markup, (size_t)length, &node, &detail)
            : mml_node_parse_with_decoder(markup, (size_t)length, NULL, decode_markup, &node, &detail);
    }
    bool has_failed = leave(env, &made);
    (*env)->ReleaseByteArrayElements(env, data, bytes, JNI_ABORT);
    if (has_failed) {
        mml_node_free(node);
        mml_source_free(source);
        mml_text_free(detail);
        return NULL;
    }
    if (!node) {
        jlong fault = offset;
        if (places) (*env)->SetLongArrayRegion(env, places, 1, 1, &fault);
        fail(env, status, detail);
        return NULL;
    }
    Taken taken = {env, NULL};
    bool is_written = mml_tree_bytes(node, &taken, take_bytes);
    mml_node_free(node);
    jbyteArray tree = array_from(env, is_written, &taken);
    if (!tree) {
        mml_source_free(source);
        return NULL;
    }
    jlong made_source = (jlong)(intptr_t)source;
    if (places) (*env)->SetLongArrayRegion(env, places, 0, 1, &made_source);
    return tree;
}

JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_sourceFree(JNIEnv *env, jclass type, jlong source) {
    (void)env, (void)type;
    note_stack();
    mml_source_free((MMLSource *)(intptr_t)source);
}

// A start and an end, or NULL for none.
static jlongArray range_from(JNIEnv *env, bool is_found, MMLRange range) {
    if (!is_found) return NULL;
    jlongArray places = (*env)->NewLongArray(env, 2);
    if (!places) return NULL;
    jlong numbers[2] = {(jlong)range.start, (jlong)range.end};
    (*env)->SetLongArrayRegion(env, places, 0, 2, numbers);
    return places;
}

JNIEXPORT jlongArray JNICALL Java_com_vocaro_mathmotif_Native_sourceElement(JNIEnv *env, jclass type, jlong source, jint element) {
    (void)type;
    note_stack();
    MMLRange range = {0, 0};
    bool is_found = element >= 0 && mml_source_element((const MMLSource *)(intptr_t)source, (size_t)element, &range);
    return range_from(env, is_found, range);
}

JNIEXPORT jlongArray JNICALL Java_com_vocaro_mathmotif_Native_sourceText(JNIEnv *env, jclass type, jlong source, jint element, jint start, jint end) {
    (void)type;
    note_stack();
    MMLRange range = {0, 0};
    bool is_found = element >= 0 && start >= 0 && end >= start
        && mml_source_text((const MMLSource *)(intptr_t)source, (size_t)element, (size_t)start, (size_t)end, &range);
    return range_from(env, is_found, range);
}

JNIEXPORT jint JNICALL Java_com_vocaro_mathmotif_Native_abiVersion(JNIEnv *env, jclass type) {
    (void)env;
    (void)type;
    return (jint)mml_abi_version();
}

// How many words and phrases the library has, which `Native.kt` holds its own to.
JNIEXPORT jint JNICALL Java_com_vocaro_mathmotif_Native_wordCount(JNIEnv *env, jclass type) {
    (void)env, (void)type;
    size_t count = mml_word_count();
    return count > INT32_MAX ? -1 : (jint)count;
}

JNIEXPORT jint JNICALL Java_com_vocaro_mathmotif_Native_phraseCount(JNIEnv *env, jclass type) {
    (void)env, (void)type;
    size_t count = mml_phrase_count();
    return count > INT32_MAX ? -1 : (jint)count;
}

// The core's bounds on untrusted input that `MathLimits` has.
JNIEXPORT jint JNICALL Java_com_vocaro_mathmotif_Native_limitDepth(JNIEnv *env, jclass type) {
    (void)env, (void)type;
    return MML_LIMIT_DEPTH;
}

JNIEXPORT jint JNICALL Java_com_vocaro_mathmotif_Native_limitNodes(JNIEnv *env, jclass type) {
    (void)env, (void)type;
    return MML_LIMIT_NODES;
}

JNIEXPORT jint JNICALL Java_com_vocaro_mathmotif_Native_limitMarkupBytes(JNIEnv *env, jclass type) {
    (void)env, (void)type;
    return MML_LIMIT_MARKUP_BYTES;
}

JNIEXPORT jbyteArray JNICALL Java_com_vocaro_mathmotif_Native_parse(JNIEnv *env, jclass type, jbyteArray data) {
    (void)type;
    return parse_formula(env, data, false, NULL);
}

JNIEXPORT jbyteArray JNICALL Java_com_vocaro_mathmotif_Native_parseLatex(JNIEnv *env, jclass type, jbyteArray data) {
    (void)type;
    return parse_formula(env, data, true, NULL);
}

JNIEXPORT jbyteArray JNICALL Java_com_vocaro_mathmotif_Native_parseWithSource(JNIEnv *env, jclass type, jbyteArray data, jboolean is_latex, jlongArray places) {
    (void)type;
    return parse_formula(env, data, is_latex, places);
}

// MARK: Fonts

// What a face keeps of Java's: the buffer its bytes are in, and what measures its glyphs.
typedef struct {
    jobject buffer;
    jobject measurer;
} FaceKeep;

static void drop_face_keep(JNIEnv *env, void *context) {
    FaceKeep *keep = context;
    if (keep->buffer) (*env)->DeleteGlobalRef(env, keep->buffer);
    if (keep->measurer) (*env)->DeleteGlobalRef(env, keep->measurer);
}

static void release_face_keep(void *context) {
    call_java(drop_face_keep, context);
    free(context);
}

typedef struct {
    jobject measurer;
    uint16_t glyph;
    MMLRect *ink;
    bool is_found;
} InkCall;

static void call_ink(JNIEnv *env, void *argument) {
    InkCall *call = argument;
    jfloatArray result = (*env)->CallStaticObjectMethod(env, native_class, ink_method, call->measurer, (jint)call->glyph);
    if ((*env)->ExceptionCheck(env) || !result || (*env)->GetArrayLength(env, result) < 4) return;
    jfloat values[4];
    (*env)->GetFloatArrayRegion(env, result, 0, 4, values);
    call->ink->x = values[0];
    call->ink->y = values[1];
    call->ink->width = values[2];
    call->ink->height = values[3];
    call->is_found = true;
}

static bool measure_ink(void *context, uint16_t glyph, MMLRect *ink) {
    InkCall call = {((FaceKeep *)context)->measurer, glyph, ink, false};
    call_back(call_ink, &call);
    return call.is_found;
}

JNIEXPORT jint JNICALL Java_com_vocaro_mathmotif_Native_fontIndexNamed(JNIEnv *env, jclass type, jobject buffer, jstring name) {
    (void)type;
    note_stack();
    const uint8_t *bytes = buffer ? (*env)->GetDirectBufferAddress(env, buffer) : NULL;
    jlong length = bytes ? (*env)->GetDirectBufferCapacity(env, buffer) : 0;
    if (length <= 0) return -1;
    char *owned;
    int64_t index = mml_font_index_named(bytes, (size_t)length, utf8_from(env, name, &owned));
    free(owned);
    return index > INT32_MAX ? -1 : (jint)index;
}

// A face of the font in `buffer`, which is direct, with a reference for the caller to release.
// `measurer` is NULL for glyphs that the core measures by their outlines.
JNIEXPORT jlong JNICALL Java_com_vocaro_mathmotif_Native_faceNew(JNIEnv *env, jclass type, jobject buffer, jint index, jintArray tags,
                                                                   jdoubleArray values, jobject measurer) {
    (void)type;
    note_stack();
    const uint8_t *bytes = buffer ? (*env)->GetDirectBufferAddress(env, buffer) : NULL;
    jlong length = bytes ? (*env)->GetDirectBufferCapacity(env, buffer) : 0;
    if (length <= 0 || index < 0) return 0;

    enum { MOST = MML_LIMIT_VARIATIONS };
    jint axis_tags[MOST];
    jdouble axis_values[MOST];
    MMLVariation variations[MOST];
    jsize count = tags && values ? (*env)->GetArrayLength(env, tags) : 0;
    if (count > 0 && (*env)->GetArrayLength(env, values) < count) count = (*env)->GetArrayLength(env, values);
    if (count > MOST) count = MOST;
    if (count > 0) {
        (*env)->GetIntArrayRegion(env, tags, 0, count, axis_tags);
        (*env)->GetDoubleArrayRegion(env, values, 0, count, axis_values);
    }
    for (jsize axis = 0; axis < count; axis++) {
        variations[axis].tag = (uint32_t)axis_tags[axis];
        variations[axis].value = axis_values[axis];
    }

    FaceKeep *keep = calloc(1, sizeof *keep);
    if (!keep) return 0;
    keep->buffer = (*env)->NewGlobalRef(env, buffer);
    keep->measurer = measurer ? (*env)->NewGlobalRef(env, measurer) : NULL;
    if (!keep->buffer || (measurer && !keep->measurer)) {
        release_face_keep(keep);
        return 0;
    }
    MMLFontData data = {
        .bytes = bytes,
        .length = (size_t)length,
        .release = release_face_keep,
        .ink = measurer ? measure_ink : NULL,
        .context = keep,
        .outline = NULL,
    };
    return java_pointer(mml_face_new(data, (uint32_t)index, variations, (size_t)count));
}

JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_faceRelease(JNIEnv *env, jclass type, jlong face) {
    (void)env, (void)type;
    note_stack();
    mml_face_release((const MMLFace *)(intptr_t)face);
}

typedef struct {
    jobject source;
    uint32_t character;
    MMLString name;
    bool is_bold;
    bool is_italic;
    const MMLFace *face;
} FaceCall;

static void call_face_for(JNIEnv *env, void *argument) {
    FaceCall *call = argument;
    jlong face = (*env)->CallStaticLongMethod(env, native_class, face_for_method, call->source, (jint)call->character);
    if (!(*env)->ExceptionCheck(env)) call->face = (const MMLFace *)(intptr_t)face;
}

static void call_face_named(JNIEnv *env, void *argument) {
    FaceCall *call = argument;
    jstring name = string_from(env, call->name);
    if ((*env)->ExceptionCheck(env) || !name) return;
    jlong face = (*env)->CallStaticLongMethod(env, native_class, face_named_method, call->source, name, (jboolean)call->is_bold,
                                              (jboolean)call->is_italic);
    if (!(*env)->ExceptionCheck(env)) call->face = (const MMLFace *)(intptr_t)face;
}

// Java keeps its own reference to each face it answers with, so layout's is added here.
static const MMLFace *fallback_face_for(void *context, uint32_t character) {
    FaceCall call = {context, character, {NULL, 0}, false, false, NULL};
    call_back(call_face_for, &call);
    return mml_face_retain(call.face);
}

static const MMLFace *fallback_face_named(void *context, MMLString name, bool is_bold, bool is_italic) {
    FaceCall call = {context, 0, name, is_bold, is_italic, NULL};
    call_back(call_face_named, &call);
    return mml_face_retain(call.face);
}

// Fonts whose math font is `face`, which look past it by asking `fallback`: see `Native.faceFor`.
JNIEXPORT jlong JNICALL Java_com_vocaro_mathmotif_Native_fontsNew(JNIEnv *env, jclass type, jlong face, jobject fallback) {
    (void)type;
    note_stack();
    jobject source = (*env)->NewGlobalRef(env, fallback);
    if (!source) return 0;
    MMLFallback host = {
        .context = source,
        .face_for = fallback_face_for,
        .face_named = fallback_face_named,
        .release = release_reference,
    };
    const MMLFace *faces[1] = {(const MMLFace *)(intptr_t)face};
    return java_pointer(mml_fonts_new(faces, 1, &host));
}

JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_fontsFree(JNIEnv *env, jclass type, jlong fonts) {
    (void)env, (void)type;
    note_stack();
    mml_fonts_free((MMLFonts *)(intptr_t)fonts);
}

// MARK: Layout

// Lays the `MMLTree` at `tree` out. `sources` names the images that `mglyph`s have, and `images` has five
// numbers for each: its width, its height, an `MMLStretch`, and its italic correction and its
// accent's place, NaN for none. `color` is Android's: alpha, red, green and blue, a byte each. `locale`
// may be NULL. `boxes` gets the layout's `MMLElementBoxes`, for `elementBoxesFree`, once nothing can fail
// any more.
JNIEXPORT jbyteArray JNICALL Java_com_vocaro_mathmotif_Native_layout(JNIEnv *env, jclass type, jlong tree, jlong fonts, jdouble font_size,
                                                                       jint color, jboolean is_display, jboolean has_script_forms,
                                                                       jdouble device_scale, jobjectArray sources, jdoubleArray images,
                                                                       jdouble maximum_width, jdouble first_row_maximum_width, jint links, jstring locale,
                                                                       jlongArray boxes) {
    (void)type;
    note_stack();
    enum { NUMBERS = 5 };
    jsize image_count = sources ? (*env)->GetArrayLength(env, sources) : 0;
    if (!images || (*env)->GetArrayLength(env, images) < image_count * NUMBERS) image_count = 0;
    MMLImage *placed = image_count ? calloc((size_t)image_count, sizeof *placed) : NULL;
    char **names = image_count ? calloc((size_t)image_count, sizeof *names) : NULL;
    const MMLNode *node = mml_tree_node((const MMLTree *)(intptr_t)tree);
    if (!node || (image_count && (!placed || !names))) {
        free(placed);
        free(names);
        if (node) throw_out_of_memory(env, "the images of a formula");
        else fail(env, MML_STATUS_INTERNAL, NULL);
        return NULL;
    }
    for (jsize index = 0; index < image_count; index++) {
        jdouble numbers[NUMBERS];
        (*env)->GetDoubleArrayRegion(env, images, index * NUMBERS, NUMBERS, numbers);
        jstring source = (*env)->GetObjectArrayElement(env, sources, index);
        placed[index] = mml_image(utf8_from(env, source, &names[index]), numbers[0], numbers[1]);
        (*env)->DeleteLocalRef(env, source);
        placed[index].stretch = (uint32_t)numbers[2];
        placed[index].italic_correction = numbers[3];
        placed[index].top_accent_attachment = numbers[4];
    }

    MMLStyle style = mml_style(font_size);
    uint32_t argb = (uint32_t)color;
    style.color.alpha = (argb >> 24) / 255.0;
    style.color.red = (argb >> 16 & 0xFF) / 255.0;
    style.color.green = (argb >> 8 & 0xFF) / 255.0;
    style.color.blue = (argb & 0xFF) / 255.0;
    style.display = is_display;
    style.script_forms = has_script_forms;
    style.device_scale = device_scale;
    style.images = placed;
    style.image_count = (size_t)image_count;
    style.links = (uint32_t)links;
    style.links_are_utf16 = true;
    char *owned_locale;
    style.locale = utf8_from(env, locale, &owned_locale);

    MMLLayout *layout = NULL;
    MMLText *detail = NULL;
    Entry made;
    enter(&made);
    MMLStatus status = mml_layout_new(node, (const MMLFonts *)(intptr_t)fonts, &style, maximum_width, first_row_maximum_width, &layout, &detail);
    bool has_failed = leave(env, &made);
    for (jsize index = 0; index < image_count; index++) free(names[index]);
    free(names);
    free(placed);
    free(owned_locale);
    if (has_failed) {
        mml_layout_free(layout);
        mml_text_free(detail);
        return NULL;
    }
    if (!layout) {
        fail(env, status, detail);
        return NULL;
    }
    Taken taken = {env, NULL};
    bool is_written = mml_layout_bytes(layout, &taken, take_bytes);
    jlong places = 0;
    jbyteArray result = array_from(env, is_written, &taken);
    if (result && boxes) {
        places = (jlong)(intptr_t)mml_layout_element_boxes(layout);
        (*env)->SetLongArrayRegion(env, boxes, 0, 1, &places);
    }
    mml_layout_free(layout);
    return result;
}

JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_elementBoxesFree(JNIEnv *env, jclass type, jlong boxes) {
    (void)env, (void)type;
    note_stack();
    mml_element_boxes_free((MMLElementBoxes *)(intptr_t)boxes);
}

JNIEXPORT jint JNICALL Java_com_vocaro_mathmotif_Native_nearestCaret(JNIEnv *env, jclass type, jlong boxes, jdouble x, jdouble y, jboolean right) {
    (void)env;
    (void)type;
    note_stack();
    size_t index = mml_nearest_caret((const MMLElementBoxes *)(intptr_t)boxes, (MMLPoint){x, y}, right != 0);
    return index == SIZE_MAX ? -1 : (jint)index;
}

JNIEXPORT jdoubleArray JNICALL Java_com_vocaro_mathmotif_Native_carets(JNIEnv *env, jclass type, jlong pointer) {
    (void)type;
    note_stack();
    const MMLElementBoxes *boxes = (const MMLElementBoxes *)(intptr_t)pointer;
    size_t count = mml_carets(boxes, NULL, 0);
    if (!count) return (*env)->NewDoubleArray(env, 0);
    MMLCaret *stops = count <= INT32_MAX / 6 && count <= SIZE_MAX / sizeof *stops ? malloc(count * sizeof *stops) : NULL;
    if (!stops) {
        throw_out_of_memory(env, "caret positions");
        return NULL;
    }
    size_t written = mml_carets(boxes, stops, count);
    jdoubleArray result = (*env)->NewDoubleArray(env, (jsize)(6 * written));
    for (size_t i = 0; result && i < written; i++) {
        MMLRect line = stops[i].line;
        jdouble values[] = {(double)stops[i].element, (double)stops[i].offset, (double)stops[i].row, line.x, -line.y - line.height, -line.y};
        (*env)->SetDoubleArrayRegion(env, result, (jsize)(6 * i), 6, values);
    }
    free(stops);
    return result;
}

JNIEXPORT jdoubleArray JNICALL Java_com_vocaro_mathmotif_Native_selectionRects(JNIEnv *env, jclass type, jlong pointer, jint anchor, jint focus) {
    (void)type;
    note_stack();
    const MMLElementBoxes *boxes = (const MMLElementBoxes *)(intptr_t)pointer;
    size_t count = mml_selection_rects(boxes, (size_t)anchor, (size_t)focus, NULL, 0);
    if (!count) return (*env)->NewDoubleArray(env, 0);
    MMLRect *rects = count <= INT32_MAX / 4 && count <= SIZE_MAX / sizeof *rects ? malloc(count * sizeof *rects) : NULL;
    if (!rects) {
        throw_out_of_memory(env, "selection rectangles");
        return NULL;
    }
    size_t written = mml_selection_rects(boxes, (size_t)anchor, (size_t)focus, rects, count);
    jdoubleArray result = (*env)->NewDoubleArray(env, (jsize)(4 * written));
    for (size_t i = 0; result && i < written; i++) {
        MMLRect r = rects[i];
        jdouble values[] = {r.x, -r.y - r.height, r.x + r.width, -r.y};
        (*env)->SetDoubleArrayRegion(env, result, (jsize)(4 * i), 4, values);
    }
    free(rects);
    return result;
}

// Three numbers for each element that is found: its row, its place in the row and its distance.
JNIEXPORT jdoubleArray JNICALL Java_com_vocaro_mathmotif_Native_elementsAt(JNIEnv *env, jclass type, jlong boxes, jdouble x, jdouble y,
                                                                           jdouble distance, jint count) {
    (void)type;
    note_stack();
    if (count <= 0) return NULL;
    MMLFoundElement *found = malloc((size_t)count * sizeof *found);
    if (!found) {
        throw_out_of_memory(env, "the elements at a point");
        return NULL;
    }
    size_t length = mml_element_boxes_at((const MMLElementBoxes *)(intptr_t)boxes, (MMLPoint){x, y}, distance, found, (size_t)count);
    if (length > (size_t)count) length = (size_t)count;
    jdoubleArray result = (*env)->NewDoubleArray(env, (jsize)(3 * length));
    for (size_t index = 0; result && index < length; index++) {
        jdouble numbers[3] = {(jdouble)found[index].row, (jdouble)found[index].place, found[index].distance};
        (*env)->SetDoubleArrayRegion(env, result, (jsize)(3 * index), 3, numbers);
    }
    free(found);
    return result;
}

// MARK: Speech

typedef struct {
    // Weak: `MathVocabularyCatalog` holds its vocabularies while it is read with.
    jweak vocabulary;
    MMLPhrase phrase;
    const MMLString *parts;
    size_t part_count;
    int64_t number;
    bool flag;
    MMLText *result;
} ComposeCall;

static void call_compose(JNIEnv *env, void *argument) {
    ComposeCall *call = argument;
    if (call->part_count > INT32_MAX) return;
    jobjectArray parts = (*env)->NewObjectArray(env, (jsize)call->part_count, string_class, NULL);
    if ((*env)->ExceptionCheck(env) || !parts) return;
    for (size_t index = 0; index < call->part_count; index++) {
        jstring part = string_from(env, call->parts[index]);
        if ((*env)->ExceptionCheck(env) || !part) return;
        (*env)->SetObjectArrayElement(env, parts, (jsize)index, part);
        (*env)->DeleteLocalRef(env, part);
    }
    // NULL for one that is gone, which `Native.compose` refuses with an exception.
    jobject vocabulary = (*env)->NewLocalRef(env, call->vocabulary);
    jstring phrase = (*env)->CallStaticObjectMethod(env, native_class, compose_method, vocabulary, (jint)call->phrase, parts,
                                                    (jlong)call->number, (jboolean)call->flag);
    if ((*env)->ExceptionCheck(env) || !phrase) return;
    char *owned;
    MMLString text;
    if (tree_text(env, phrase, &owned, &text)) mml_text_append(call->result, text);
    free(owned);
}

static void compose(void *context, MMLPhrase phrase, const MMLString *parts, size_t part_count, int64_t number, bool flag, MMLText *result) {
    // The reading ends in the exception of an earlier phrase.
    if (entry && entry->failure) return;
    ComposeCall call = {context, phrase, parts, part_count, number, flag, result};
    call_back(call_compose, &call);
}

// A catalog of the host's `vocabularies`, each called through `Native.compose`. It has weak references to
// them, so the caller must hold them while the catalog is read with: a vocabulary that refers to its
// own catalog would otherwise never be collected. `languages` has each one's tag, `words` its
// `MML_WORD_COUNT` words after the one before's, `accents_before` its accents that are said first, and
// `ordinals` its indices and their names in turn. Zero when something is missing.
JNIEXPORT jlong JNICALL Java_com_vocaro_mathmotif_Native_catalogNew(JNIEnv *env, jclass type, jobjectArray vocabularies, jobjectArray languages,
                                                                      jobjectArray words, jintArray accents_before, jobjectArray ordinals) {
    (void)type;
    note_stack();
    jsize count = (*env)->GetArrayLength(env, vocabularies);
    if (count <= 0 || (*env)->GetArrayLength(env, languages) < count || (*env)->GetArrayLength(env, words) < count * MML_WORD_COUNT ||
        (*env)->GetArrayLength(env, accents_before) < count || (*env)->GetArrayLength(env, ordinals) < count) {
        return 0;
    }
    // Every string, for the time of the call: the core copies them.
    size_t strings = (size_t)count * (1 + MML_WORD_COUNT);
    for (jsize index = 0; index < count; index++) {
        jobjectArray pairs = (*env)->GetObjectArrayElement(env, ordinals, index);
        strings += pairs ? (size_t)(*env)->GetArrayLength(env, pairs) : 0;
        (*env)->DeleteLocalRef(env, pairs);
    }
    char **owned = calloc(strings, sizeof *owned);
    MMLString *texts = calloc(strings, sizeof *texts);
    MMLOrdinal *names = calloc(strings, sizeof *names);
    MMLVocabulary *made = calloc((size_t)count, sizeof *made);
    jint *before = calloc((size_t)count, sizeof *before);
    MMLCatalog *catalog = NULL;
    if (owned && texts && names && made && before) {
        (*env)->GetIntArrayRegion(env, accents_before, 0, count, before);
        size_t next = 0, next_name = 0;
        for (jsize index = 0; index < count; index++) {
            jstring language = (*env)->GetObjectArrayElement(env, languages, index);
            made[index].language = utf8_from(env, language, &owned[next]);
            (*env)->DeleteLocalRef(env, language);
            next++;
            made[index].words = &texts[next];
            for (jsize word = 0; word < MML_WORD_COUNT; word++, next++) {
                jstring text = (*env)->GetObjectArrayElement(env, words, index * MML_WORD_COUNT + word);
                texts[next] = utf8_from(env, text, &owned[next]);
                (*env)->DeleteLocalRef(env, text);
            }
            made[index].accents_before = (uint32_t)before[index];
            jobjectArray pairs = (*env)->GetObjectArrayElement(env, ordinals, index);
            jsize pair_count = pairs ? (*env)->GetArrayLength(env, pairs) / 2 : 0;
            made[index].ordinals = &names[next_name];
            made[index].ordinal_count = (size_t)pair_count;
            for (jsize pair = 0; pair < pair_count; pair++, next_name++) {
                jstring ordinal_index = (*env)->GetObjectArrayElement(env, pairs, 2 * pair);
                jstring ordinal_name = (*env)->GetObjectArrayElement(env, pairs, 2 * pair + 1);
                names[next_name].index = utf8_from(env, ordinal_index, &owned[next++]);
                names[next_name].name = utf8_from(env, ordinal_name, &owned[next++]);
                (*env)->DeleteLocalRef(env, ordinal_index);
                (*env)->DeleteLocalRef(env, ordinal_name);
            }
            (*env)->DeleteLocalRef(env, pairs);
            jobject vocabulary = (*env)->GetObjectArrayElement(env, vocabularies, index);
            made[index].context = vocabulary ? (*env)->NewWeakGlobalRef(env, vocabulary) : NULL;
            (*env)->DeleteLocalRef(env, vocabulary);
            // Without its object a vocabulary has no `compose`, and the core leaves it out.
            made[index].compose = made[index].context ? compose : NULL;
            made[index].release = release_weak_reference;
        }
        catalog = mml_catalog_new(made, (size_t)count);
    }
    for (size_t index = 0; owned && index < strings; index++) free(owned[index]);
    free(owned);
    free(texts);
    free(names);
    free(made);
    free(before);
    return java_pointer(catalog);
}

JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_Native_catalogFree(JNIEnv *env, jclass type, jlong catalog) {
    (void)env, (void)type;
    note_stack();
    mml_catalog_free((MMLCatalog *)(intptr_t)catalog);
}

JNIEXPORT jobjectArray JNICALL Java_com_vocaro_mathmotif_Native_builtinVocabulary(JNIEnv *env, jclass type, jstring language) {
    (void)type;
    note_stack();
    char *owned;
    MMLString tag = utf8_from(env, language, &owned);
    MMLString words[MML_WORD_COUNT];
    uint32_t before = 0;
    if (!mml_builtin_words(tag, words, &before)) {
        free(owned);
        return NULL;
    }
    size_t ordinals = 0;
    while (mml_builtin_ordinal(tag, ordinals).index.length) ordinals++;
    jobjectArray result = strings_of(env, MML_WORD_COUNT + 1 + (jsize)(2 * ordinals));
    char mask[16];
    snprintf(mask, sizeof mask, "%u", before);
    for (size_t index = 0; result && index < MML_WORD_COUNT + 1 + 2 * ordinals; index++) {
        MMLString value;
        if (index < MML_WORD_COUNT) value = words[index];
        else if (index == MML_WORD_COUNT) value = (MMLString){mask, strlen(mask)};
        else {
            size_t item = index - MML_WORD_COUNT - 1;
            MMLOrdinal ordinal = mml_builtin_ordinal(tag, item / 2);
            value = item % 2 ? ordinal.name : ordinal.index;
        }
        jstring text = string_from(env, value);
        if (!text) { result = NULL; break; }
        (*env)->SetObjectArrayElement(env, result, (jsize)index, text);
        (*env)->DeleteLocalRef(env, text);
    }
    free(owned);
    return result;
}

JNIEXPORT jstring JNICALL Java_com_vocaro_mathmotif_Native_builtinCompose(JNIEnv *env, jclass type, jstring language, jint phrase,
                                                                        jobjectArray parts, jlong number, jboolean flag) {
    (void)type;
    note_stack();
    jsize count = (*env)->GetArrayLength(env, parts);
    char *owned_tag;
    MMLString tag = utf8_from(env, language, &owned_tag);
    MMLString *texts = calloc((size_t)count + 1, sizeof *texts);
    char **owned = calloc((size_t)count + 1, sizeof *owned);
    MMLText *composed = NULL;
    if (texts && owned && phrase >= MML_PHRASE_JOIN && phrase <= MML_PHRASE_WITH_BELOW) {
        for (jsize index = 0; index < count; index++) {
            jstring text = (*env)->GetObjectArrayElement(env, parts, index);
            texts[index] = utf8_from(env, text, &owned[index]);
            (*env)->DeleteLocalRef(env, text);
        }
        composed = mml_builtin_compose(tag, (uint32_t)phrase, texts, (size_t)count, number, flag);
    }
    jstring result = string_from(env, mml_text_string(composed));
    mml_text_free(composed);
    for (jsize index = 0; owned && index < count; index++) free(owned[index]);
    free(texts);
    free(owned);
    free(owned_tag);
    return result;
}

// The tags of a catalog's vocabularies, the host's first; zero is the built-in ones.
JNIEXPORT jobjectArray JNICALL Java_com_vocaro_mathmotif_Native_languages(JNIEnv *env, jclass type, jlong catalog) {
    (void)type;
    note_stack();
    const MMLCatalog *known = (const MMLCatalog *)(intptr_t)catalog;
    size_t count = mml_catalog_language_count(known);
    if (count > INT32_MAX) count = 0;
    jobjectArray tags = strings_of(env, (jsize)count);
    for (size_t index = 0; tags && index < count; index++) {
        jstring tag = string_from(env, mml_catalog_language(known, index));
        if (!tag) return NULL;
        (*env)->SetObjectArrayElement(env, tags, (jsize)index, tag);
        (*env)->DeleteLocalRef(env, tag);
    }
    return tags;
}

// Reads the `MMLTree` at `tree` aloud: the reading, the tag of the vocabulary it is in, and the name of the
// bound that the tree or the reading leaves something out for, empty for none. `blanks` has the `id` of each
// blank with words of the app's and the words, in turn.
JNIEXPORT jobjectArray JNICALL Java_com_vocaro_mathmotif_Native_read(JNIEnv *env, jclass type, jlong tree, jstring locale, jlong catalog, jobjectArray blanks) {
    (void)type;
    note_stack();
    const MMLTree *handed = (const MMLTree *)(intptr_t)tree;
    const MMLNode *node = mml_tree_node(handed);
    // Every string of the blanks, for the time of the call.
    jsize count = (*env)->GetArrayLength(env, blanks) / 2;
    char **texts = calloc(2 * (size_t)count + 1, sizeof *texts);
    MMLBlank *words = calloc((size_t)count + 1, sizeof *words);
    bool is_taken = texts && words;
    if (!is_taken) throw_out_of_memory(env, "the words for blanks");
    for (jsize index = 0; is_taken && index < 2 * count; index++) {
        jstring text = (*env)->GetObjectArrayElement(env, blanks, index);
        MMLBlank *blank = &words[index / 2];
        is_taken = tree_text(env, text, &texts[index], index % 2 ? &blank->words : &blank->id);
        (*env)->DeleteLocalRef(env, text);
    }
    if (!is_taken) {
        for (jsize index = 0; texts && index < 2 * count; index++) free(texts[index]);
        free(texts);
        free(words);
        return NULL;
    }
    char *owned;
    MMLString tag = utf8_from(env, locale, &owned);
    MMLText *language = NULL;
    MMLString exceeded = {NULL, 0};
    Entry made;
    enter(&made);
    MMLText *text = mml_node_read_with_blanks(node, tag, (const MMLCatalog *)(intptr_t)catalog, words, (size_t)count, &language, &exceeded);
    if (mml_tree_exceeded(handed).length) exceeded = mml_tree_exceeded(handed);
    bool has_failed = leave(env, &made);
    free(owned);
    for (jsize index = 0; index < 2 * count; index++) free(texts[index]);
    free(texts);
    free(words);
    jobjectArray reading = has_failed ? NULL : strings_of(env, 3);
    jstring said = reading ? string_from(env, mml_text_string(text)) : NULL;
    jstring spoken = said ? string_from(env, mml_text_string(language)) : NULL;
    jstring limit = spoken ? string_from(env, exceeded) : NULL;
    mml_text_free(text);
    mml_text_free(language);
    if (!limit) return NULL;
    (*env)->SetObjectArrayElement(env, reading, 0, said);
    (*env)->SetObjectArrayElement(env, reading, 1, spoken);
    (*env)->SetObjectArrayElement(env, reading, 2, limit);
    return reading;
}

// MARK: Loading

// Each function above, by the name and the signature that `Native.kt` declares it with.
// scripts/tests/test_header_mirrors.py compares the two files.
#define NATIVE(name, signature) {#name, signature, (void *)Java_com_vocaro_mathmotif_Native_##name}

static const JNINativeMethod natives[] = {
    NATIVE(unregistered, "()Ljava/lang/String;"),
    NATIVE(abiVersion, "()I"),
    NATIVE(wordCount, "()I"),
    NATIVE(phraseCount, "()I"),
    NATIVE(limitDepth, "()I"),
    NATIVE(limitNodes, "()I"),
    NATIVE(limitMarkupBytes, "()I"),
    NATIVE(parse, "([B)[B"),
    NATIVE(parseLatex, "([B)[B"),
    NATIVE(parseWithSource, "([BZ[J)[B"),
    NATIVE(sourceFree, "(J)V"),
    NATIVE(sourceElement, "(JI)[J"),
    NATIVE(sourceText, "(JIII)[J"),
    NATIVE(treeNew, "()J"),
    NATIVE(treeFree, "(J)V"),
    NATIVE(treeKeepPlaces, "(J)V"),
    NATIVE(treePassOver, "(JI)Z"),
    NATIVE(treeOpen, "(JLjava/lang/String;)Z"),
    NATIVE(treeFill, "(J[Ljava/lang/String;Ljava/lang/String;)V"),
    NATIVE(treeSetTokenTextOffset, "(JJ)V"),
    NATIVE(treeWantsChild, "(J)Z"),
    NATIVE(treeClose, "(J)V"),
    NATIVE(treeExceeded, "(J)Ljava/lang/String;"),
    NATIVE(treeSources, "(J)[Ljava/lang/String;"),
    NATIVE(fontIndexNamed, "(Ljava/nio/ByteBuffer;Ljava/lang/String;)I"),
    NATIVE(faceNew, "(Ljava/nio/ByteBuffer;I[I[DLjava/lang/Object;)J"),
    NATIVE(faceRelease, "(J)V"),
    NATIVE(fontsNew, "(JLjava/lang/Object;)J"),
    NATIVE(fontsFree, "(J)V"),
    NATIVE(layout, "(JJDIZZD[Ljava/lang/String;[DDDILjava/lang/String;[J)[B"),
    NATIVE(elementBoxesFree, "(J)V"),
    NATIVE(carets, "(J)[D"),
    NATIVE(nearestCaret, "(JDDZ)I"),
    NATIVE(selectionRects, "(JII)[D"),
    NATIVE(elementsAt, "(JDDDI)[D"),
    NATIVE(catalogNew, "([Ljava/lang/Object;[Ljava/lang/String;[Ljava/lang/String;[I[[Ljava/lang/String;)J"),
    NATIVE(catalogFree, "(J)V"),
    NATIVE(builtinVocabulary, "(Ljava/lang/String;)[Ljava/lang/String;"),
    NATIVE(builtinCompose, "(Ljava/lang/String;I[Ljava/lang/String;JZ)Ljava/lang/String;"),
    NATIVE(languages, "(J)[Ljava/lang/String;"),
    NATIVE(read, "(JLjava/lang/String;J[Ljava/lang/String;)[Ljava/lang/String;"),
};

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *loaded, void *reserved) {
    (void)reserved;
    machine = loaded;
    JNIEnv *env;
    if ((*loaded)->GetEnv(loaded, (void **)&env, JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
    jclass native = (*env)->FindClass(env, "com/vocaro/mathmotif/Native");
    jclass string = (*env)->FindClass(env, "java/lang/String");
    if (!native || !string) return JNI_ERR;
    native_class = (*env)->NewGlobalRef(env, native);
    string_class = (*env)->NewGlobalRef(env, string);
    failure_method = (*env)->GetStaticMethodID(env, native, "failure", "(ILjava/lang/String;)Ljava/lang/Throwable;");
    face_for_method = (*env)->GetStaticMethodID(env, native, "faceFor", "(Ljava/lang/Object;I)J");
    face_named_method = (*env)->GetStaticMethodID(env, native, "faceNamed", "(Ljava/lang/Object;Ljava/lang/String;ZZ)J");
    ink_method = (*env)->GetStaticMethodID(env, native, "ink", "(Ljava/lang/Object;I)[F");
    compose_method = (*env)->GetStaticMethodID(env, native, "compose", "(Ljava/lang/Object;I[Ljava/lang/String;JZ)Ljava/lang/String;");
    decode_method = (*env)->GetStaticMethodID(env, native, "decode", "(Ljava/lang/String;[B)[B");
    if (!native_class || !string_class || !failure_method || !face_for_method || !face_named_method || !ink_method || !compose_method || !decode_method) return JNI_ERR;
    // One at a time, to know which one `Native.kt` does not declare so. An error that is returned from
    // here does not say, so the library loads, and `Native.kt` asks `unregistered` before anything else.
    for (size_t index = 0; index < sizeof natives / sizeof *natives && !not_registered; index++) {
        if ((*env)->RegisterNatives(env, native, &natives[index], 1) == JNI_OK) continue;
        (*env)->ExceptionClear(env);
        // Without the first there is nothing to ask.
        if (index == 0) return JNI_ERR;
        not_registered = &natives[index];
    }
    return JNI_VERSION_1_6;
}

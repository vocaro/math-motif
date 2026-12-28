// The way of `PanicTests.kt` to the hook that makes the library panic (src/capi/src/hooks.rs). Only the library
// that scripts/build-panic-tests.sh builds for the host's JVM has this file.
#include <jni.h>
#include <stdbool.h>

void math_motif_test_panic(bool is_after_work);

JNIEXPORT void JNICALL Java_com_vocaro_mathmotif_PanicTests_panicNext(JNIEnv *env, jobject test, jboolean is_after_work) {
    (void)env;
    (void)test;
    math_motif_test_panic(is_after_work);
}

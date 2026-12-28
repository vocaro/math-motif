// What the package's JNI layer needs of Android's C library that macOS lacks, for the build that
// scripts/build-panic-tests.sh makes for the host's JVM.
#include <pthread.h>

// Fails, for which the layer has an answer: it takes the thread's stack to be everywhere, and calls Java at once.
static inline int pthread_getattr_np(pthread_t thread, pthread_attr_t *attributes) {
    (void)thread;
    (void)attributes;
    return -1;
}

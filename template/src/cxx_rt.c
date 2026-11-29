/* SPDX-License-Identifier: MIT */
/* The few C++ runtime functions OpenH264 needs when it is built without libstdc++ (the static
 * musl build, and the Windows release build): OpenH264 is then compiled with -fno-exceptions
 * -fno-rtti and uses no C++ library. Compiled only when CXXSTDLIB_<target> is set to "" (build.rs). */
#include <stdlib.h>

void *_Znwm(size_t n) { void *p = malloc(n ? n : 1); if (!p) abort(); return p; } /* operator new */
void *_Znam(size_t n) { return _Znwm(n); }                                          /* operator new[] */
void _ZdlPv(void *p) { free(p); }                                                   /* operator delete */
void _ZdaPv(void *p) { free(p); }                                                   /* operator delete[] */
void _ZdlPvm(void *p, size_t n) { (void)n; free(p); }                               /* sized delete */
void _ZdaPvm(void *p, size_t n) { (void)n; free(p); }                               /* sized delete[] */
#ifdef _WIN64 /* size_t is unsigned long long there, which mangles differently */
void *_Znwy(size_t n) { return _Znwm(n); }
void *_Znay(size_t n) { return _Znwm(n); }
void _ZdlPvy(void *p, size_t n) { (void)n; free(p); }
void _ZdaPvy(void *p, size_t n) { (void)n; free(p); }
#endif
void __cxa_pure_virtual(void) { abort(); }

/* Thread-safe initialization of function-local statics (one global recursive lock is plenty:
 * OpenH264 has a handful of them, each initialized once). */
#include <pthread.h>
#include <stdint.h>
static pthread_mutex_t guard_lock;
static pthread_once_t guard_once = PTHREAD_ONCE_INIT;
static void guard_init(void) {
    pthread_mutexattr_t a;
    pthread_mutexattr_init(&a);
    pthread_mutexattr_settype(&a, PTHREAD_MUTEX_RECURSIVE);
    pthread_mutex_init(&guard_lock, &a);
}
int __cxa_guard_acquire(uint64_t *g) {
    if (__atomic_load_n((char *)g, __ATOMIC_ACQUIRE)) return 0;
    pthread_once(&guard_once, guard_init);
    pthread_mutex_lock(&guard_lock);
    if (*(char *)g) { pthread_mutex_unlock(&guard_lock); return 0; }
    return 1; /* caller runs the initializer, then calls __cxa_guard_release */
}
void __cxa_guard_release(uint64_t *g) {
    __atomic_store_n((char *)g, 1, __ATOMIC_RELEASE);
    pthread_mutex_unlock(&guard_lock);
}
void __cxa_guard_abort(uint64_t *g) { (void)g; pthread_mutex_unlock(&guard_lock); }

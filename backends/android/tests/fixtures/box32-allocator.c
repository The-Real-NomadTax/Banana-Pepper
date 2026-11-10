/* Exercise Box32's native allocation wrappers, including the small-alignment
 * requests used by Rust guests before native Mesa/LLVM initialization. */
#include <malloc.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    const size_t aligns[] = {4, 8, 16, 64, 4096};
    const size_t sizes[] = {129, 193, 257, 513, 4097, 131073};
    void *held[30];
    size_t lengths[30];
    size_t count = 0;
    for (size_t a = 0; a < sizeof(aligns)/sizeof(*aligns); ++a) {
        for (size_t s = 0; s < sizeof(sizes)/sizeof(*sizes); ++s) {
            void *p = memalign(aligns[a], sizes[s]);
            if (!p || (uintptr_t)p % aligns[a]) return 1;
            memset(p, (int)(count + 1), sizes[s]);
            held[count] = p;
            lengths[count++] = sizes[s];
            /* A later allocation used to walk a corrupt free-block header. */
            void *next = calloc(1, 272);
            if (!next) return 2;
            memset(next, 0x5a, 272);
            free(next);
        }
    }
    for (size_t i = 0; i < count; ++i) {
        unsigned char *p = held[i];
        for (size_t n = 0; n < lengths[i]; ++n)
            if (p[n] != (unsigned char)(i + 1)) return 3;
        free(p);
    }
    puts("BOX32_ALIGNED_ALLOCATOR_OK");
    return 0;
}

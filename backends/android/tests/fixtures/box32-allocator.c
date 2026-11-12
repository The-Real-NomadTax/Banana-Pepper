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
    /* Fragment and resize blocks by non-rounded lengths, as native compiler
     * vectors do. Every live byte must survive realloc and allocations must
     * retain malloc's fundamental alignment. */
    void *slots[64] = {0};
    size_t lens[64] = {0};
    uint32_t random = 0x9e3779b9;
    for (size_t step = 0; step < 30000; ++step) {
        random ^= random << 13; random ^= random >> 17; random ^= random << 5;
        size_t index = random % 64;
        unsigned char pattern = (unsigned char)(index + 17);
        unsigned char *old = slots[index];
        for (size_t n = 0; n < lens[index]; ++n)
            if (old[n] != pattern) { fprintf(stderr, "corrupt slot %zu step %zu byte %zu\n", index, step, n); return 4; }
        size_t length = 129 + ((random >> 8) % 16384);
        unsigned char *next = realloc(old, length);
        if (!next) return 5;
        if ((uintptr_t)next % 16) { fprintf(stderr, "unaligned realloc %p step %zu\n", next, step); return 6; }
        for (size_t n = 0; n < (lens[index] < length ? lens[index] : length); ++n)
            if (next[n] != pattern) return 7;
        memset(next, pattern, length);
        slots[index] = next; lens[index] = length;
        if ((random & 7) == 0) { free(next); slots[index] = NULL; lens[index] = 0; }
    }
    for (size_t i = 0; i < 64; ++i) free(slots[i]);
    puts("BOX32_ALIGNED_ALLOCATOR_OK");
    return 0;
}

/* Calls the adapters of a Ken library in one activation, as a consumer's stub
   does. The table of exports and the limits of the store are put before this text.

   Each argument of the program is one call: `<export> <carrier>...`, where a
   carrier is `s<signed 64-bit>`, `b<sign>,<hex limb>,...` (least significant limb
   first) or `r<word0>,<word1>`. A `=` before the export gives the first argument's
   carrier for the result. All calls run before any answer is read. */
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct Carrier { uint64_t word0, word1; };
struct Entry { uint64_t hash, slot, sign, len, limbs[]; };
struct Arena { struct Entry **table; uint64_t next_slot, final[6], capacity; };

extern long long ken_boundary_store_v1_open(const void *profile, void **store, void **failure);
extern long long ken_boundary_store_v1_destroy(void *store);
extern long long ken_activation_v1_begin(void *store, void **activation, void **failure);
extern long long ken_activation_v1_services(const void *activation, const void **services);
extern long long ken_activation_v1_take_selected_call_failure(void *activation, void **failure);
extern long long ken_activation_v1_write_starter_selected_call_failure(void *failure);
extern long long ken_activation_v1_destroy(void *activation);

static struct Carrier read_carrier(struct Arena *arena, const char *text) {
    struct Carrier carrier = {0, 0};
    char *end;
    if (text[0] == 's') {
        carrier.word1 = (uint64_t)strtoll(text + 1, NULL, 10);
    } else if (text[0] == 'r') {
        carrier.word0 = strtoull(text + 1, &end, 10);
        carrier.word1 = strtoull(end + 1, NULL, 10);
    } else {
        struct Entry *entry = malloc(sizeof *entry + 16 * sizeof(uint64_t));
        entry->sign = strtoull(text + 1, &end, 10);
        entry->len = 0;
        while (*end == ',') entry->limbs[entry->len++] = strtoull(end + 1, &end, 16);
        /* An entry without a bucket is found by its slot. An equal integer that the
           library makes gets a slot of its own, until the table grows. */
        if (arena->capacity == 0) {
            arena->capacity = 1024;
            arena->table = calloc(3 * arena->capacity, sizeof *arena->table);
        }
        if (arena->next_slot == arena->capacity) exit(95);
        entry->slot = ++arena->next_slot; /* Slot 0 names no entry. */
        entry->hash = entry->slot;
        arena->table[entry->slot - 1] = entry;
        carrier.word0 = 1;
        carrier.word1 = entry->slot;
    }
    return carrier;
}

int main(int argc, char **argv) {
    void *store = NULL, *activation = NULL, *failure = NULL;
    const void *services = NULL;
    if (ken_boundary_store_v1_open(PROFILE, &store, &failure) != 0) return 90;
    if (ken_activation_v1_begin(store, &activation, &failure) != 0) return 91;
    if (ken_activation_v1_services(activation, &services) != 0) return 92;
    struct Arena *arena = *(struct Arena *const *)services;
    struct { uint64_t status; struct Carrier carriers[9]; struct Carrier *result; int answers_int; } calls[64];
    for (int at = 1; at < argc; at++) {
        char *word = strtok(argv[at], " ");
        int same = word[0] == '=', count = 0;
        const char *name = word + same;
        while ((word = strtok(NULL, " "))) calls[at].carriers[count++] = read_carrier(arena, word);
        /* A word that no adapter writes. */
        calls[at].carriers[8] = (struct Carrier){77, 77};
        calls[at].result = &calls[at].carriers[same ? 0 : 8];
        for (size_t export = 0; export < sizeof EXPORTS / sizeof *EXPORTS; export++)
            if (strcmp(EXPORTS[export].name, name) == 0) {
                calls[at].answers_int = EXPORTS[export].answers_int;
                calls[at].status = EXPORTS[export].call(services, calls[at].carriers, calls[at].result);
            }
    }
    for (int at = 1; at < argc; at++) {
        const struct Carrier *result = calls[at].result;
        if (calls[at].status != 0) { puts("trap"); continue; }
        printf("%" PRIu64 " %" PRId64, result->word0, (int64_t)result->word1);
        if (calls[at].answers_int && result->word0 == 1) {
            if (result->word1 < 1 || result->word1 > arena->next_slot) return 93;
            const struct Entry *entry = arena->table[result->word1 - 1];
            printf(" %" PRIu64, entry->sign);
            for (uint64_t limb = 0; limb < entry->len; limb++) printf(" %016" PRIx64, entry->limbs[limb]);
        }
        puts("");
    }
    if (ken_activation_v1_take_selected_call_failure(activation, &failure) != 0
        && ken_activation_v1_write_starter_selected_call_failure(failure) != 0) return 94;
    ken_activation_v1_destroy(activation);
    ken_boundary_store_v1_destroy(store);
    return 0;
}

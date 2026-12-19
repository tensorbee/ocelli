/* RBSP bit reader for the Linux VA-API VLD parsers.
 *
 * The reader consumes a NAL payload with emulation prevention bytes removed
 * (an RBSP). Bit positions are RBSP bit positions, which is what the VA-API
 * slice descriptor fields are defined against.
 */
#ifndef OCELLI_VA_BITREADER_H
#define OCELLI_VA_BITREADER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct {
    const uint8_t *data;
    size_t size;
    size_t bitpos;
    bool error;
} BitReader;

static inline void br_init(BitReader *br, const uint8_t *data, size_t size)
{
    br->data = data;
    br->size = size;
    br->bitpos = 0;
    br->error = false;
}

static inline bool br_ok(const BitReader *br)
{
    return !br->error;
}

static inline size_t br_bits_read(const BitReader *br)
{
    return br->bitpos;
}

static inline size_t br_bits_left(const BitReader *br)
{
    const size_t total = br->size * 8u;
    return br->bitpos < total ? total - br->bitpos : 0;
}

static inline uint32_t br_u(BitReader *br, unsigned n)
{
    if (n > 32u) {
        br->error = true;
        return 0;
    }
    uint32_t value = 0;
    for (unsigned i = 0; i < n; ++i) {
        if (br->bitpos >= br->size * 8u) {
            br->error = true;
            return 0;
        }
        const size_t byte = br->bitpos >> 3;
        const unsigned shift = 7u - (unsigned)(br->bitpos & 7u);
        value = (value << 1) | ((br->data[byte] >> shift) & 1u);
        ++br->bitpos;
    }
    return value;
}

static inline uint32_t br_ue(BitReader *br)
{
    unsigned zeros = 0;
    while (zeros < 32u) {
        if (br->bitpos >= br->size * 8u) {
            br->error = true;
            return 0;
        }
        const size_t byte = br->bitpos >> 3;
        const unsigned shift = 7u - (unsigned)(br->bitpos & 7u);
        if (((br->data[byte] >> shift) & 1u) != 0)
            break;
        ++zeros;
        ++br->bitpos;
    }
    if (zeros >= 32u) {
        br->error = true;
        return 0;
    }
    ++br->bitpos; /* the terminating one bit */
    uint32_t value = (1u << zeros) - 1u;
    if (zeros != 0)
        value += br_u(br, zeros);
    return value;
}

static inline int32_t br_se(BitReader *br)
{
    const uint32_t value = br_ue(br);
    if (br->error)
        return 0;
    return (value & 1u) ? (int32_t)((value + 1u) / 2u) : -(int32_t)(value / 2u);
}

static inline void br_skip(BitReader *br, size_t n)
{
    while (n > 0) {
        const unsigned chunk = n > 31u ? 31u : (unsigned)n;
        (void)br_u(br, chunk);
        n -= chunk;
    }
}

/* byte_alignment(): skip zero bits to the next byte boundary. The caller has
 * already consumed the alignment one bit when the syntax has one. */
static inline void br_byte_align(BitReader *br)
{
    while ((br->bitpos & 7u) != 0)
        (void)br_u(br, 1);
}

/* more_rbsp_data(): true when bits remain before the rbsp_stop_one_bit. */
static inline bool br_more_rbsp_data(const BitReader *br)
{
    const size_t total = br->size * 8u;
    if (br->bitpos >= total)
        return false;
    size_t last_one = 0;
    bool found = false;
    for (size_t bit = total; bit > 0; --bit) {
        const size_t pos = bit - 1u;
        const size_t byte = pos >> 3;
        const unsigned shift = 7u - (unsigned)(pos & 7u);
        if (((br->data[byte] >> shift) & 1u) != 0) {
            last_one = pos;
            found = true;
            break;
        }
    }
    return found && br->bitpos < last_one;
}

/* Remove emulation prevention bytes from a NAL payload. The destination must
 * be at least as large as the source. Returns the RBSP length, or 0 when the
 * destination is too small. */
static inline size_t rbsp_filter(const uint8_t *source, size_t length,
                                 uint8_t *destination, size_t capacity)
{
    size_t out = 0;
    unsigned zeros = 0;
    for (size_t i = 0; i < length; ++i) {
        const uint8_t byte = source[i];
        if (zeros >= 2u && byte == 0x03u) {
            zeros = 0;
            continue;
        }
        if (out >= capacity)
            return 0;
        destination[out++] = byte;
        if (byte == 0)
            ++zeros;
        else
            zeros = 0;
    }
    return out;
}

#endif /* OCELLI_VA_BITREADER_H */

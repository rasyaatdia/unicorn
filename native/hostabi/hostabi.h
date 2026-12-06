#ifndef VIEUNICORN_HOSTABI_H
#define VIEUNICORN_HOSTABI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define VU_HOST_ABI_MAJOR 3u
#define VU_HOST_ABI_MINOR 0u
#define VU_HOST_RESULT_CONTRACT "HostCallResult-1"
#define VU_HOST_TEXT_CAPACITY 65536u
#define VU_HOST_MESSAGE_CAPACITY 256u
#define VU_HOST_OPERATION_CAPACITY 64u
#define VU_HOST_CAPABILITY_CAPACITY 32u

#define VU_CAP_CONSOLE_WRITE 1u
#define VU_CAP_CONSOLE_READ 2u
#define VU_CAP_FS_READ 4u
#define VU_CAP_FS_WRITE 8u
#define VU_CAP_FS_METADATA 16u
#define VU_CAP_PROCESS_ARGS 32u
#define VU_CAP_CLOCK_READ 64u
#define VU_CAP_ALL 127u

typedef enum vu_host_value_type {
    VU_VALUE_EMPTY = 0,
    VU_VALUE_INTEGER = 1,
    VU_VALUE_TEXT = 2,
    VU_VALUE_BOOLEAN = 3
} vu_host_value_type;

typedef struct vu_host_value {
    uint32_t type;
    int64_t integer;
    int32_t boolean;
    const char *text;
    size_t text_len;
} vu_host_value;

typedef struct vu_host_context {
    uint32_t capability_mask;
    int argc;
    const char *const *argv;
    int stdin_fd;
    int stdout_fd;
    int stderr_fd;
} vu_host_context;

/*
 * C representation of HostCallResult-1.
 * For VU_VALUE_TEXT, value.text points into this result's value_text buffer.
 * Do not retain that pointer after the result object is reused or destroyed.
 */
typedef struct vu_host_result {
    int32_t ok;
    int32_t code;
    char code_name[32];
    char message[VU_HOST_MESSAGE_CAPACITY];
    char operation[VU_HOST_OPERATION_CAPACITY];
    char capability[VU_HOST_CAPABILITY_CAPACITY];
    vu_host_value value;
    char value_text[VU_HOST_TEXT_CAPACITY];
} vu_host_result;

/*
 * Execute one canonical Host ABI v3 operation.
 * Returns 1 when the result envelope was produced (including host errors),
 * and 0 only when the caller passed an invalid API pointer.
 */
int vu_host_call(
    const vu_host_context *context,
    const char *operation,
    size_t argument_count,
    const vu_host_value *arguments,
    vu_host_result *result
);

const char *vu_host_abi_version(void);
const char *vu_host_result_contract(void);

#ifdef __cplusplus
}
#endif

#endif /* VIEUNICORN_HOSTABI_H */

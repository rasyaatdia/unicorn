#ifndef VIE_RUNTIME_H
#define VIE_RUNTIME_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
enum { VIE_OK=0, VIE_EOF=1, VIE_NOT_FOUND=2, VIE_IO_ERROR=-1, VIE_INVALID_UTF8=-2, VIE_INVALID_ARGUMENT=-3, VIE_ALLOCATION_ERROR=-4 };
typedef struct { uint8_t *data; size_t length; size_t capacity; int32_t status; } VieRuntimeString;
void vie_runtime_abort(void);
uint8_t *vie_runtime_alloc(size_t size, size_t alignment);
void vie_runtime_dealloc(uint8_t *ptr, size_t size, size_t alignment);
VieRuntimeString vie_runtime_read_line(void);
VieRuntimeString vie_runtime_file_read(const uint8_t *path, size_t path_length);
int32_t vie_runtime_file_write(const uint8_t *path, size_t path_length, const uint8_t *data, size_t data_length, uint8_t append);
int32_t vie_runtime_stdout(const uint8_t *data, size_t length);
int32_t vie_runtime_stderr(const uint8_t *data, size_t length);
VieRuntimeString vie_runtime_env_get(const uint8_t *key, size_t length);
int32_t vie_runtime_path_exists(const uint8_t *path, size_t length);
void vie_runtime_string_free(VieRuntimeString *value);
#ifdef __cplusplus
}
#endif
#endif

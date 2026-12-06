#ifndef VIEUNICORN_CFIR_JSON_H
#define VIEUNICORN_CFIR_JSON_H

#include <stddef.h>
#include <stdint.h>

typedef enum vu_json_type {
    VU_JSON_OBJECT = 1,
    VU_JSON_ARRAY = 2,
    VU_JSON_STRING = 3,
    VU_JSON_PRIMITIVE = 4
} vu_json_type;

typedef struct vu_json_token {
    vu_json_type type;
    size_t start;
    size_t end;
    size_t next;
    size_t children;
} vu_json_token;

typedef struct vu_json_doc {
    const char *source;
    size_t source_length;
    vu_json_token *tokens;
    size_t token_count;
    size_t token_capacity;
    char error[192];
} vu_json_doc;

int vu_json_parse(vu_json_doc *doc, const char *source, size_t length);
void vu_json_destroy(vu_json_doc *doc);
size_t vu_json_object_get(const vu_json_doc *doc, size_t object_token, const char *key);
size_t vu_json_array_get(const vu_json_doc *doc, size_t array_token, size_t index);
int vu_json_decode_string(const vu_json_doc *doc, size_t token, char **output, size_t *output_length);
int vu_json_token_i64(const vu_json_doc *doc, size_t token, int64_t *value);
int vu_json_token_string_equals(const vu_json_doc *doc, size_t token, const char *text);

#endif

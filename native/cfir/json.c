#include "json.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define VU_JSON_MAX_DEPTH 128u

static void set_error(vu_json_doc *doc, const char *message) {
    if (doc->error[0] == '\0') (void)snprintf(doc->error, sizeof(doc->error), "%s", message);
}

static void skip_ws(const char *source, size_t length, size_t *position) {
    while (*position < length) {
        char c = source[*position];
        if (c != ' ' && c != '\n' && c != '\r' && c != '\t') break;
        ++*position;
    }
}

static size_t add_token(vu_json_doc *doc, vu_json_type type, size_t start) {
    vu_json_token *grown;
    size_t capacity;
    if (doc->token_count == doc->token_capacity) {
        capacity = doc->token_capacity == 0u ? 256u : doc->token_capacity * 2u;
        if (capacity < doc->token_capacity || capacity > 4000000u) {
            set_error(doc, "jumlah token JSON melewati batas");
            return SIZE_MAX;
        }
        grown = (vu_json_token *)realloc(doc->tokens, capacity * sizeof(*grown));
        if (grown == NULL) {
            set_error(doc, "memori token JSON habis");
            return SIZE_MAX;
        }
        doc->tokens = grown;
        doc->token_capacity = capacity;
    }
    {
        size_t index = doc->token_count++;
        doc->tokens[index].type = type;
        doc->tokens[index].start = start;
        doc->tokens[index].end = start;
        doc->tokens[index].next = index + 1u;
        doc->tokens[index].children = 0u;
        return index;
    }
}

static int parse_string_token(vu_json_doc *doc, size_t *position, size_t *token_out) {
    size_t start;
    size_t token;
    const char *s = doc->source;
    if (*position >= doc->source_length || s[*position] != '"') return 0;
    start = ++*position;
    while (*position < doc->source_length) {
        unsigned char c = (unsigned char)s[*position];
        if (c == '"') {
            token = add_token(doc, VU_JSON_STRING, start);
            if (token == SIZE_MAX) return 0;
            doc->tokens[token].end = *position;
            doc->tokens[token].next = doc->token_count;
            ++*position;
            *token_out = token;
            return 1;
        }
        if (c < 0x20u) {
            set_error(doc, "karakter kontrol mentah di string JSON");
            return 0;
        }
        if (c == '\\') {
            ++*position;
            if (*position >= doc->source_length) break;
            c = (unsigned char)s[*position];
            if (c == 'u') {
                size_t j;
                for (j = 1u; j <= 4u; ++j) {
                    if (*position + j >= doc->source_length) {
                        set_error(doc, "escape Unicode JSON terpotong");
                        return 0;
                    }
                    {
                        char h = s[*position + j];
                        if (!((h >= '0' && h <= '9') || (h >= 'a' && h <= 'f') || (h >= 'A' && h <= 'F'))) {
                            set_error(doc, "digit escape Unicode JSON tidak sah");
                            return 0;
                        }
                    }
                }
                *position += 4u;
            } else if (c != '"' && c != '\\' && c != '/' && c != 'b' && c != 'f' && c != 'n' && c != 'r' && c != 't') {
                set_error(doc, "escape string JSON tidak sah");
                return 0;
            }
        }
        ++*position;
    }
    set_error(doc, "string JSON tidak ditutup");
    return 0;
}

static int parse_value(vu_json_doc *doc, size_t *position, size_t depth, size_t *token_out) {
    const char *s = doc->source;
    size_t start;
    size_t token;
    if (depth > VU_JSON_MAX_DEPTH) {
        set_error(doc, "kedalaman JSON melewati batas");
        return 0;
    }
    skip_ws(s, doc->source_length, position);
    if (*position >= doc->source_length) {
        set_error(doc, "nilai JSON terpotong");
        return 0;
    }
    start = *position;
    if (s[*position] == '"') return parse_string_token(doc, position, token_out);
    if (s[*position] == '{' || s[*position] == '[') {
        char closing = s[*position] == '{' ? '}' : ']';
        vu_json_type type = s[*position] == '{' ? VU_JSON_OBJECT : VU_JSON_ARRAY;
        ++*position;
        token = add_token(doc, type, start);
        if (token == SIZE_MAX) return 0;
        skip_ws(s, doc->source_length, position);
        if (*position < doc->source_length && s[*position] == closing) {
            ++*position;
        } else {
            for (;;) {
                size_t child;
                if (type == VU_JSON_OBJECT) {
                    if (!parse_string_token(doc, position, &child)) {
                        set_error(doc, "kunci objek JSON harus berupa string");
                        return 0;
                    }
                    skip_ws(s, doc->source_length, position);
                    if (*position >= doc->source_length || s[*position] != ':') {
                        set_error(doc, "pemisah ':' objek JSON tidak ditemukan");
                        return 0;
                    }
                    ++*position;
                    if (!parse_value(doc, position, depth + 1u, &child)) return 0;
                    doc->tokens[token].children += 2u;
                } else {
                    if (!parse_value(doc, position, depth + 1u, &child)) return 0;
                    doc->tokens[token].children += 1u;
                }
                skip_ws(s, doc->source_length, position);
                if (*position >= doc->source_length) {
                    set_error(doc, "array/objek JSON tidak ditutup");
                    return 0;
                }
                if (s[*position] == closing) {
                    ++*position;
                    break;
                }
                if (s[*position] != ',') {
                    set_error(doc, "pemisah ',' JSON tidak ditemukan");
                    return 0;
                }
                ++*position;
                skip_ws(s, doc->source_length, position);
            }
        }
        doc->tokens[token].end = *position;
        doc->tokens[token].next = doc->token_count;
        *token_out = token;
        return 1;
    }
    token = add_token(doc, VU_JSON_PRIMITIVE, start);
    if (token == SIZE_MAX) return 0;
    while (*position < doc->source_length) {
        char c = s[*position];
        if (c == ',' || c == ']' || c == '}' || c == ' ' || c == '\n' || c == '\r' || c == '\t') break;
        ++*position;
    }
    if (*position == start) {
        set_error(doc, "primitive JSON kosong");
        return 0;
    }
    doc->tokens[token].end = *position;
    doc->tokens[token].next = doc->token_count;
    *token_out = token;
    return 1;
}

int vu_json_parse(vu_json_doc *doc, const char *source, size_t length) {
    size_t position = 0u;
    size_t root;
    if (doc == NULL || source == NULL) return 0;
    memset(doc, 0, sizeof(*doc));
    doc->source = source;
    doc->source_length = length;
    if (!parse_value(doc, &position, 0u, &root)) return 0;
    skip_ws(source, length, &position);
    if (position != length || root != 0u) {
        set_error(doc, "data tambahan setelah root JSON");
        return 0;
    }
    return 1;
}

void vu_json_destroy(vu_json_doc *doc) {
    if (doc == NULL) return;
    free(doc->tokens);
    memset(doc, 0, sizeof(*doc));
}

int vu_json_decode_string(const vu_json_doc *doc, size_t token, char **output, size_t *output_length) {
    const char *s;
    size_t i, out = 0u, cap;
    char *buffer;
    if (doc == NULL || output == NULL || output_length == NULL || token >= doc->token_count || doc->tokens[token].type != VU_JSON_STRING) return 0;
    s = doc->source;
    cap = (doc->tokens[token].end - doc->tokens[token].start) * 4u + 1u;
    buffer = (char *)malloc(cap);
    if (buffer == NULL) return 0;
    i = doc->tokens[token].start;
    while (i < doc->tokens[token].end) {
        unsigned char c = (unsigned char)s[i++];
        if (c == '\\') {
            char e = s[i++];
            switch (e) {
            case '"': buffer[out++] = '"'; break;
            case '\\': buffer[out++] = '\\'; break;
            case '/': buffer[out++] = '/'; break;
            case 'b': buffer[out++] = '\b'; break;
            case 'f': buffer[out++] = '\f'; break;
            case 'n': buffer[out++] = '\n'; break;
            case 'r': buffer[out++] = '\r'; break;
            case 't': buffer[out++] = '\t'; break;
            case 'u': {
                uint32_t cp = 0u;
                size_t j;
                for (j = 0u; j < 4u; ++j) {
                    char h = s[i++];
                    cp <<= 4;
                    if (h >= '0' && h <= '9') cp |= (uint32_t)(h - '0');
                    else if (h >= 'a' && h <= 'f') cp |= (uint32_t)(h - 'a' + 10);
                    else cp |= (uint32_t)(h - 'A' + 10);
                }
                if (cp >= 0xD800u && cp <= 0xDBFFu) {
                    uint32_t low = 0u;
                    if (!(i + 5u < doc->tokens[token].end && s[i] == '\\' && s[i + 1u] == 'u')) { free(buffer); return 0; }
                    i += 2u;
                    for (j = 0u; j < 4u; ++j) {
                        char h = s[i++];
                        low <<= 4;
                        if (h >= '0' && h <= '9') low |= (uint32_t)(h - '0');
                        else if (h >= 'a' && h <= 'f') low |= (uint32_t)(h - 'a' + 10);
                        else low |= (uint32_t)(h - 'A' + 10);
                    }
                    if (low < 0xDC00u || low > 0xDFFFu) { free(buffer); return 0; }
                    cp = 0x10000u + ((cp - 0xD800u) << 10) + (low - 0xDC00u);
                } else if (cp >= 0xDC00u && cp <= 0xDFFFu) {
                    free(buffer);
                    return 0;
                }
                if (cp == 0u) { free(buffer); return 0; }
                if (cp <= 0x7Fu) buffer[out++] = (char)cp;
                else if (cp <= 0x7FFu) {
                    buffer[out++] = (char)(0xC0u | (cp >> 6));
                    buffer[out++] = (char)(0x80u | (cp & 0x3Fu));
                } else if (cp <= 0xFFFFu) {
                    buffer[out++] = (char)(0xE0u | (cp >> 12));
                    buffer[out++] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
                    buffer[out++] = (char)(0x80u | (cp & 0x3Fu));
                } else {
                    buffer[out++] = (char)(0xF0u | (cp >> 18));
                    buffer[out++] = (char)(0x80u | ((cp >> 12) & 0x3Fu));
                    buffer[out++] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
                    buffer[out++] = (char)(0x80u | (cp & 0x3Fu));
                }
                break;
            }
            default: free(buffer); return 0;
            }
        } else {
            buffer[out++] = (char)c;
        }
    }
    buffer[out] = '\0';
    *output = buffer;
    *output_length = out;
    return 1;
}

int vu_json_token_i64(const vu_json_doc *doc, size_t token, int64_t *value) {
    char *end;
    char buffer[64];
    size_t length;
    long long parsed;
    if (doc == NULL || value == NULL || token >= doc->token_count || doc->tokens[token].type != VU_JSON_PRIMITIVE) return 0;
    length = doc->tokens[token].end - doc->tokens[token].start;
    if (length == 0u || length >= sizeof(buffer)) return 0;
    memcpy(buffer, doc->source + doc->tokens[token].start, length);
    buffer[length] = '\0';
    errno = 0;
    parsed = strtoll(buffer, &end, 10);
    if (errno != 0 || *end != '\0') return 0;
    *value = (int64_t)parsed;
    return 1;
}

int vu_json_token_string_equals(const vu_json_doc *doc, size_t token, const char *text) {
    char *decoded = NULL;
    size_t length = 0u;
    int equal;
    if (!vu_json_decode_string(doc, token, &decoded, &length)) return 0;
    equal = strlen(text) == length && memcmp(decoded, text, length) == 0;
    free(decoded);
    return equal;
}

size_t vu_json_object_get(const vu_json_doc *doc, size_t object_token, const char *key) {
    size_t i;
    if (doc == NULL || object_token >= doc->token_count || doc->tokens[object_token].type != VU_JSON_OBJECT) return SIZE_MAX;
    i = object_token + 1u;
    while (i < doc->tokens[object_token].next) {
        size_t value_token;
        if (doc->tokens[i].type != VU_JSON_STRING) return SIZE_MAX;
        value_token = i + 1u;
        if (value_token >= doc->token_count) return SIZE_MAX;
        if (vu_json_token_string_equals(doc, i, key)) return value_token;
        i = doc->tokens[value_token].next;
    }
    return SIZE_MAX;
}

size_t vu_json_array_get(const vu_json_doc *doc, size_t array_token, size_t index) {
    size_t i;
    if (doc == NULL || array_token >= doc->token_count || doc->tokens[array_token].type != VU_JSON_ARRAY) return SIZE_MAX;
    i = array_token + 1u;
    while (index > 0u && i < doc->tokens[array_token].next) {
        i = doc->tokens[i].next;
        --index;
    }
    if (i >= doc->tokens[array_token].next) return SIZE_MAX;
    return i;
}

#define _POSIX_C_SOURCE 200809L
#include "hostabi.h"

#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#ifndef O_CLOEXEC
#define O_CLOEXEC 0
#endif

static const char *error_name(int32_t code) {
    switch (code) {
    case 0: return "OK";
    case 1: return "HOST_E_OPERATION";
    case 2: return "HOST_E_ARITY";
    case 3: return "HOST_E_STACK";
    case 4: return "HOST_E_TYPE";
    case 5: return "HOST_E_CAPABILITY";
    case 6: return "HOST_E_IO";
    case 7: return "HOST_E_VALUE";
    default: return "HOST_E_INTERNAL";
    }
}

static const char *capability_name(const char *operation) {
    if (strcmp(operation, "io.print_line") == 0 ||
        strcmp(operation, "io.write") == 0 ||
        strcmp(operation, "io.newline") == 0) return "console.write";
    if (strcmp(operation, "io.read_text") == 0) return "console.read";
    if (strcmp(operation, "fs.read_text") == 0) return "fs.read";
    if (strcmp(operation, "fs.write_text") == 0 ||
        strcmp(operation, "fs.append_text") == 0 ||
        strcmp(operation, "fs.remove_file") == 0) return "fs.write";
    if (strcmp(operation, "fs.file_size") == 0 ||
        strcmp(operation, "fs.absolute_path") == 0) return "fs.metadata";
    if (strcmp(operation, "process.arg_count") == 0 ||
        strcmp(operation, "process.arg_at") == 0) return "process.args";
    if (strcmp(operation, "time.unix_seconds") == 0) return "clock.read";
    return "core";
}

static uint32_t capability_bit(const char *capability) {
    if (strcmp(capability, "console.write") == 0) return VU_CAP_CONSOLE_WRITE;
    if (strcmp(capability, "console.read") == 0) return VU_CAP_CONSOLE_READ;
    if (strcmp(capability, "fs.read") == 0) return VU_CAP_FS_READ;
    if (strcmp(capability, "fs.write") == 0) return VU_CAP_FS_WRITE;
    if (strcmp(capability, "fs.metadata") == 0) return VU_CAP_FS_METADATA;
    if (strcmp(capability, "process.args") == 0) return VU_CAP_PROCESS_ARGS;
    if (strcmp(capability, "clock.read") == 0) return VU_CAP_CLOCK_READ;
    return 0u;
}

static void set_error(vu_host_result *result, int32_t code, const char *message) {
    result->ok = 0;
    result->code = code;
    (void)snprintf(result->code_name, sizeof(result->code_name), "%s", error_name(code));
    (void)snprintf(result->message, sizeof(result->message), "%s", message ? message : "host call failed");
    result->value.type = VU_VALUE_EMPTY;
    result->value.integer = 0;
    result->value.boolean = 0;
    result->value.text = NULL;
    result->value.text_len = 0;
}

static void set_errno_error(vu_host_result *result, const char *action) {
    char message[VU_HOST_MESSAGE_CAPACITY];
    (void)snprintf(message, sizeof(message), "%s: %s", action, strerror(errno));
    set_error(result, 6, message);
}

static void set_integer(vu_host_result *result, int64_t value) {
    result->value.type = VU_VALUE_INTEGER;
    result->value.integer = value;
    result->value.boolean = 0;
    result->value.text = NULL;
    result->value.text_len = 0;
}

static int set_text(vu_host_result *result, const char *text, size_t length) {
    if (length >= sizeof(result->value_text)) {
        set_error(result, 7, "hasil teks melebihi kapasitas Host ABI native");
        return 0;
    }
    if (length != 0) memcpy(result->value_text, text, length);
    result->value_text[length] = '\0';
    result->value.type = VU_VALUE_TEXT;
    result->value.integer = 0;
    result->value.boolean = 0;
    result->value.text = result->value_text;
    result->value.text_len = length;
    return 1;
}

static int argument_text(
    const vu_host_value *arguments,
    size_t index,
    const char **text,
    size_t *length,
    vu_host_result *result
) {
    if (arguments[index].type != VU_VALUE_TEXT || arguments[index].text == NULL) {
        char message[96];
        (void)snprintf(message, sizeof(message), "argumen %zu harus bertipe teks", index + 1u);
        set_error(result, 4, message);
        return 0;
    }
    *text = arguments[index].text;
    *length = arguments[index].text_len;
    return 1;
}

static int argument_path(
    const vu_host_value *arguments,
    size_t index,
    char *path,
    size_t capacity,
    vu_host_result *result
) {
    const char *text;
    size_t length;
    if (!argument_text(arguments, index, &text, &length, result)) return 0;
    if (length == 0u || length >= capacity || memchr(text, '\0', length) != NULL) {
        set_error(result, 7, "jalur kosong, terlalu panjang, atau mengandung NUL");
        return 0;
    }
    memcpy(path, text, length);
    path[length] = '\0';
    return 1;
}

static int argument_integer(
    const vu_host_value *arguments,
    size_t index,
    int64_t *value,
    vu_host_result *result
) {
    if (arguments[index].type != VU_VALUE_INTEGER) {
        char message[96];
        (void)snprintf(message, sizeof(message), "argumen %zu harus bertipe angka", index + 1u);
        set_error(result, 4, message);
        return 0;
    }
    *value = arguments[index].integer;
    return 1;
}

static int write_all(int fd, const char *data, size_t length) {
    size_t offset = 0;
    while (offset < length) {
        ssize_t written = write(fd, data + offset, length - offset);
        if (written < 0) {
            if (errno == EINTR) continue;
            return 0;
        }
        if (written == 0) {
            errno = EIO;
            return 0;
        }
        offset += (size_t)written;
    }
    return 1;
}

static int value_to_text(const vu_host_value *value, char *buffer, size_t capacity, const char **text, size_t *length) {
    int written;
    switch (value->type) {
    case VU_VALUE_TEXT:
        if (value->text == NULL) return 0;
        *text = value->text;
        *length = value->text_len;
        return 1;
    case VU_VALUE_INTEGER:
        written = snprintf(buffer, capacity, "%" PRId64, value->integer);
        break;
    case VU_VALUE_BOOLEAN:
        written = snprintf(buffer, capacity, "%s", value->boolean ? "benar" : "salah");
        break;
    default:
        return 0;
    }
    if (written < 0 || (size_t)written >= capacity) return 0;
    *text = buffer;
    *length = (size_t)written;
    return 1;
}

static int check_arity(const char *operation, size_t count) {
    if (strcmp(operation, "io.print_line") == 0 ||
        strcmp(operation, "io.write") == 0 ||
        strcmp(operation, "fs.read_text") == 0 ||
        strcmp(operation, "fs.file_size") == 0 ||
        strcmp(operation, "fs.remove_file") == 0 ||
        strcmp(operation, "fs.absolute_path") == 0 ||
        strcmp(operation, "process.arg_at") == 0 ||
        strcmp(operation, "text.from_number") == 0 ||
        strcmp(operation, "text.to_integer") == 0 ||
        strcmp(operation, "text.normalize_newlines") == 0 ||
        strcmp(operation, "text.quote") == 0 ||
        strcmp(operation, "unicode.from_codepoint") == 0 ||
        strcmp(operation, "unicode.codepoint") == 0 ||
        strcmp(operation, "hash.djb2") == 0 ||
        strcmp(operation, "hash.fnv64") == 0) return count == 1;
    if (strcmp(operation, "io.newline") == 0 ||
        strcmp(operation, "io.read_text") == 0 ||
        strcmp(operation, "process.arg_count") == 0 ||
        strcmp(operation, "time.unix_seconds") == 0) return count == 0;
    if (strcmp(operation, "fs.write_text") == 0 ||
        strcmp(operation, "fs.append_text") == 0 ||
        strcmp(operation, "text.equal") == 0 ||
        strcmp(operation, "text.find") == 0) return count == 2;
    if (strcmp(operation, "text.slice") == 0) return count == 3;
    return 0;
}

static int operation_known(const char *operation) {
    static const char *const operations[] = {
        "io.print_line", "io.write", "io.newline", "io.read_text",
        "fs.read_text", "fs.write_text", "fs.append_text", "fs.file_size",
        "fs.remove_file", "fs.absolute_path", "process.arg_count",
        "process.arg_at", "time.unix_seconds", "text.equal", "text.slice",
        "text.find", "text.from_number", "text.to_integer",
        "text.normalize_newlines", "text.quote", "unicode.from_codepoint",
        "unicode.codepoint", "hash.djb2", "hash.fnv64"
    };
    size_t index;
    for (index = 0; index < sizeof(operations) / sizeof(operations[0]); ++index) {
        if (strcmp(operation, operations[index]) == 0) return 1;
    }
    return 0;
}

static int read_line(int fd, vu_host_result *result) {
    size_t length = 0;
    for (;;) {
        char byte;
        ssize_t count = read(fd, &byte, 1);
        if (count < 0) {
            if (errno == EINTR) continue;
            set_errno_error(result, "gagal membaca stdin");
            return 0;
        }
        if (count == 0 || byte == '\n') break;
        if (length + 1u >= sizeof(result->value_text)) {
            set_error(result, 7, "baris stdin melebihi kapasitas Host ABI native");
            return 0;
        }
        result->value_text[length++] = byte;
    }
    if (length > 0 && result->value_text[length - 1u] == '\r') --length;
    result->value_text[length] = '\0';
    result->value.type = VU_VALUE_TEXT;
    result->value.integer = 0;
    result->value.boolean = 0;
    result->value.text = result->value_text;
    result->value.text_len = length;
    return 1;
}

static int make_absolute_path(const char *path, size_t path_length, vu_host_result *result) {
    char joined[VU_HOST_TEXT_CAPACITY];
    char cwd[4096];
    size_t joined_length;
    size_t index = 0;
    size_t output_length = 1;

    if (path_length == 0) {
        set_error(result, 7, "jalur kosong tidak dapat diubah menjadi jalur absolut");
        return 0;
    }
    if (path[0] == '/') {
        if (path_length >= sizeof(joined)) {
            set_error(result, 7, "jalur terlalu panjang");
            return 0;
        }
        memcpy(joined, path, path_length);
        joined[path_length] = '\0';
        joined_length = path_length;
    } else {
        if (getcwd(cwd, sizeof(cwd)) == NULL) {
            set_errno_error(result, "gagal mengambil direktori kerja");
            return 0;
        }
        {
            size_t cwd_length = strlen(cwd);
            if (cwd_length + 1u + path_length >= sizeof(joined)) {
                set_error(result, 7, "jalur absolut terlalu panjang");
                return 0;
            }
            memcpy(joined, cwd, cwd_length);
            joined[cwd_length] = '/';
            memcpy(joined + cwd_length + 1u, path, path_length);
            joined_length = cwd_length + 1u + path_length;
            joined[joined_length] = '\0';
        }
    }

    result->value_text[0] = '/';
    while (index < joined_length) {
        size_t start;
        size_t component_length;
        while (index < joined_length && joined[index] == '/') ++index;
        start = index;
        while (index < joined_length && joined[index] != '/') ++index;
        component_length = index - start;
        if (component_length == 0) continue;
        if (component_length == 1u && joined[start] == '.') continue;
        if (component_length == 2u && joined[start] == '.' && joined[start + 1u] == '.') {
            if (output_length > 1u) {
                while (output_length > 1u && result->value_text[output_length - 1u] != '/') --output_length;
                if (output_length > 1u) --output_length;
            }
            continue;
        }
        if (output_length > 1u) {
            if (output_length + 1u >= sizeof(result->value_text)) {
                set_error(result, 7, "hasil jalur absolut terlalu panjang");
                return 0;
            }
            result->value_text[output_length++] = '/';
        }
        if (output_length + component_length >= sizeof(result->value_text)) {
            set_error(result, 7, "hasil jalur absolut terlalu panjang");
            return 0;
        }
        memcpy(result->value_text + output_length, joined + start, component_length);
        output_length += component_length;
    }
    result->value_text[output_length] = '\0';
    result->value.type = VU_VALUE_TEXT;
    result->value.integer = 0;
    result->value.boolean = 0;
    result->value.text = result->value_text;
    result->value.text_len = output_length;
    return 1;
}

static int do_file_read(const char *path, vu_host_result *result) {
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    size_t length = 0;
    if (fd < 0) {
        set_errno_error(result, "gagal membuka berkas untuk dibaca");
        return 0;
    }
    for (;;) {
        ssize_t count = read(fd, result->value_text + length, sizeof(result->value_text) - 1u - length);
        if (count < 0) {
            if (errno == EINTR) continue;
            set_errno_error(result, "gagal membaca berkas");
            (void)close(fd);
            return 0;
        }
        if (count == 0) break;
        length += (size_t)count;
        if (length == sizeof(result->value_text) - 1u) {
            char extra;
            ssize_t more = read(fd, &extra, 1);
            if (more > 0) {
                set_error(result, 7, "berkas melebihi kapasitas teks Host ABI native");
                (void)close(fd);
                return 0;
            }
            if (more < 0 && errno != EINTR) {
                set_errno_error(result, "gagal membaca akhir berkas");
                (void)close(fd);
                return 0;
            }
            if (more < 0) {
                set_error(result, 6, "gagal membaca akhir berkas setelah interupsi");
                (void)close(fd);
                return 0;
            }
        }
    }
    if (close(fd) != 0) {
        set_errno_error(result, "gagal menutup berkas setelah dibaca");
        return 0;
    }
    result->value_text[length] = '\0';
    result->value.type = VU_VALUE_TEXT;
    result->value.integer = 0;
    result->value.boolean = 0;
    result->value.text = result->value_text;
    result->value.text_len = length;
    return 1;
}

static int do_file_write(const char *path, const char *text, size_t length, int append, vu_host_result *result) {
    int flags = O_WRONLY | O_CREAT | O_CLOEXEC | (append ? O_APPEND : O_TRUNC);
    int fd = open(path, flags, 0644);
    if (fd < 0) {
        set_errno_error(result, "gagal membuka berkas untuk ditulis");
        return 0;
    }
    if (!write_all(fd, text, length)) {
        set_errno_error(result, "gagal menulis berkas");
        (void)close(fd);
        return 0;
    }
    if (close(fd) != 0) {
        set_errno_error(result, "gagal menutup berkas setelah ditulis");
        return 0;
    }
    set_integer(result, 1);
    return 1;
}

static int utf8_decode_one(const unsigned char *s, size_t length, uint32_t *codepoint, size_t *width) {
    uint32_t cp;
    size_t need;
    size_t i;
    if (length == 0u) return 0;
    if (s[0] < 0x80u) { cp = s[0]; need = 1u; }
    else if (s[0] >= 0xC2u && s[0] <= 0xDFu) { cp = s[0] & 0x1Fu; need = 2u; }
    else if (s[0] >= 0xE0u && s[0] <= 0xEFu) { cp = s[0] & 0x0Fu; need = 3u; }
    else if (s[0] >= 0xF0u && s[0] <= 0xF4u) { cp = s[0] & 0x07u; need = 4u; }
    else return 0;
    if (length < need) return 0;
    for (i = 1u; i < need; ++i) {
        if ((s[i] & 0xC0u) != 0x80u) return 0;
        cp = (cp << 6) | (uint32_t)(s[i] & 0x3Fu);
    }
    if ((need == 2u && cp < 0x80u) ||
        (need == 3u && cp < 0x800u) ||
        (need == 4u && cp < 0x10000u) ||
        cp > 0x10FFFFu || (cp >= 0xD800u && cp <= 0xDFFFu)) return 0;
    *codepoint = cp;
    *width = need;
    return 1;
}

static size_t utf8_encode_one(uint32_t cp, char out[4]) {
    if (cp <= 0x7Fu) { out[0] = (char)cp; return 1u; }
    if (cp <= 0x7FFu) {
        out[0] = (char)(0xC0u | (cp >> 6));
        out[1] = (char)(0x80u | (cp & 0x3Fu));
        return 2u;
    }
    if (cp <= 0xFFFFu && !(cp >= 0xD800u && cp <= 0xDFFFu)) {
        out[0] = (char)(0xE0u | (cp >> 12));
        out[1] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
        out[2] = (char)(0x80u | (cp & 0x3Fu));
        return 3u;
    }
    if (cp <= 0x10FFFFu) {
        out[0] = (char)(0xF0u | (cp >> 18));
        out[1] = (char)(0x80u | ((cp >> 12) & 0x3Fu));
        out[2] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
        out[3] = (char)(0x80u | (cp & 0x3Fu));
        return 4u;
    }
    return 0u;
}

static int find_bytes(const char *haystack, size_t haystack_length,
                      const char *needle, size_t needle_length, size_t *position) {
    size_t i;
    if (needle_length == 0u) { *position = 0u; return 1; }
    if (needle_length > haystack_length) return 0;
    for (i = 0u; i <= haystack_length - needle_length; ++i) {
        if (memcmp(haystack + i, needle, needle_length) == 0) { *position = i; return 1; }
    }
    return 0;
}

static int quote_text(const char *text, size_t length, vu_host_result *result) {
    static const char hex[] = "0123456789abcdef";
    size_t i;
    size_t out = 0u;
#define APPEND_BYTE(ch) do { if (out + 1u >= sizeof(result->value_text)) goto too_long; result->value_text[out++] = (char)(ch); } while (0)
    APPEND_BYTE('"');
    for (i = 0u; i < length; ++i) {
        unsigned char c = (unsigned char)text[i];
        const char *escape = NULL;
        switch (c) {
            case '\a': escape = "\\a"; break;
            case '\b': escape = "\\b"; break;
            case '\f': escape = "\\f"; break;
            case '\n': escape = "\\n"; break;
            case '\r': escape = "\\r"; break;
            case '\t': escape = "\\t"; break;
            case '\v': escape = "\\v"; break;
            case '\\': escape = "\\\\"; break;
            case '"': escape = "\\\""; break;
            default: break;
        }
        if (escape != NULL) {
            size_t n = strlen(escape);
            size_t j;
            for (j = 0u; j < n; ++j) APPEND_BYTE(escape[j]);
        } else if (c >= 0x20u && c <= 0x7Eu) {
            APPEND_BYTE(c);
        } else if (c >= 0x80u) {
            uint32_t cp;
            size_t width;
            if (utf8_decode_one((const unsigned char *)text + i, length - i, &cp, &width)) {
                size_t j;
                for (j = 0u; j < width; ++j) APPEND_BYTE((unsigned char)text[i + j]);
                i += width - 1u;
            } else {
                APPEND_BYTE('\\'); APPEND_BYTE('x');
                APPEND_BYTE(hex[(c >> 4) & 0x0Fu]); APPEND_BYTE(hex[c & 0x0Fu]);
            }
        } else {
            APPEND_BYTE('\\'); APPEND_BYTE('x');
            APPEND_BYTE(hex[(c >> 4) & 0x0Fu]); APPEND_BYTE(hex[c & 0x0Fu]);
        }
    }
    APPEND_BYTE('"');
    result->value_text[out] = '\0';
    result->value.type = VU_VALUE_TEXT;
    result->value.integer = 0;
    result->value.boolean = 0;
    result->value.text = result->value_text;
    result->value.text_len = out;
#undef APPEND_BYTE
    return 1;
too_long:
#undef APPEND_BYTE
    set_error(result, 7, "hasil kutip melebihi kapasitas Host ABI native");
    return 0;
}

static int execute_operation(
    const vu_host_context *context,
    const char *operation,
    size_t count,
    const vu_host_value *arguments,
    vu_host_result *result
) {
    const char *first;
    const char *second;
    size_t first_length;
    size_t second_length;
    char conversion[128];
    (void)count;

    if (strcmp(operation, "io.print_line") == 0 || strcmp(operation, "io.write") == 0) {
        const char *output;
        size_t output_length;
        if (!value_to_text(&arguments[0], conversion, sizeof(conversion), &output, &output_length)) {
            set_error(result, 4, "nilai tidak dapat diformat untuk output");
            return 0;
        }
        if (!write_all(context->stdout_fd, output, output_length)) {
            set_errno_error(result, "gagal menulis stdout");
            return 0;
        }
        if (strcmp(operation, "io.print_line") == 0 && !write_all(context->stdout_fd, "\n", 1u)) {
            set_errno_error(result, "gagal menulis newline stdout");
            return 0;
        }
        if (arguments[0].type == VU_VALUE_TEXT) {
            if (!set_text(result, output, output_length)) return 0;
        } else if (arguments[0].type == VU_VALUE_INTEGER) {
            set_integer(result, arguments[0].integer);
        } else {
            result->value.type = VU_VALUE_BOOLEAN;
            result->value.boolean = arguments[0].boolean != 0;
            result->value.integer = 0;
            result->value.text = NULL;
            result->value.text_len = 0;
        }
        return 1;
    }
    if (strcmp(operation, "io.newline") == 0) {
        if (!write_all(context->stdout_fd, "\n", 1u)) {
            set_errno_error(result, "gagal menulis newline stdout");
            return 0;
        }
        set_integer(result, 0);
        return 1;
    }
    if (strcmp(operation, "io.read_text") == 0) return read_line(context->stdin_fd, result);

    if (strcmp(operation, "fs.read_text") == 0) {
        char path[VU_HOST_TEXT_CAPACITY];
        if (!argument_path(arguments, 0, path, sizeof(path), result)) return 0;
        return do_file_read(path, result);
    }
    if (strcmp(operation, "fs.write_text") == 0 || strcmp(operation, "fs.append_text") == 0) {
        char path[VU_HOST_TEXT_CAPACITY];
        if (!argument_path(arguments, 0, path, sizeof(path), result) ||
            !argument_text(arguments, 1, &second, &second_length, result)) return 0;
        return do_file_write(path, second, second_length, strcmp(operation, "fs.append_text") == 0, result);
    }
    if (strcmp(operation, "fs.file_size") == 0) {
        char path[VU_HOST_TEXT_CAPACITY];
        struct stat metadata;
        if (!argument_path(arguments, 0, path, sizeof(path), result)) return 0;
        if (stat(path, &metadata) != 0) {
            set_errno_error(result, "gagal mengambil metadata berkas");
            return 0;
        }
        set_integer(result, (int64_t)metadata.st_size);
        return 1;
    }
    if (strcmp(operation, "fs.remove_file") == 0) {
        char path[VU_HOST_TEXT_CAPACITY];
        if (!argument_path(arguments, 0, path, sizeof(path), result)) return 0;
        if (unlink(path) != 0) {
            set_errno_error(result, "gagal menghapus berkas");
            return 0;
        }
        set_integer(result, 1);
        return 1;
    }
    if (strcmp(operation, "fs.absolute_path") == 0) {
        if (!argument_text(arguments, 0, &first, &first_length, result)) return 0;
        if (memchr(first, '\0', first_length) != NULL) {
            set_error(result, 7, "jalur mengandung NUL");
            return 0;
        }
        return make_absolute_path(first, first_length, result);
    }
    if (strcmp(operation, "process.arg_count") == 0) {
        set_integer(result, (int64_t)context->argc);
        return 1;
    }
    if (strcmp(operation, "process.arg_at") == 0) {
        int64_t index;
        if (!argument_integer(arguments, 0, &index, result)) return 0;
        if (index < 0 || index >= context->argc || context->argv == NULL || context->argv[index] == NULL) {
            return set_text(result, "", 0);
        }
        return set_text(result, context->argv[index], strlen(context->argv[index]));
    }
    if (strcmp(operation, "text.equal") == 0) {
        char left_buffer[128], right_buffer[128];
        const char *left, *right;
        size_t left_length, right_length;
        if (!value_to_text(&arguments[0], left_buffer, sizeof(left_buffer), &left, &left_length) ||
            !value_to_text(&arguments[1], right_buffer, sizeof(right_buffer), &right, &right_length)) {
            set_error(result, 4, "text.equal menerima nilai yang tidak dapat diformat");
            return 0;
        }
        result->value.type = VU_VALUE_BOOLEAN;
        result->value.boolean = left_length == right_length && memcmp(left, right, left_length) == 0;
        result->value.integer = 0;
        result->value.text = NULL;
        result->value.text_len = 0u;
        return 1;
    }
    if (strcmp(operation, "text.slice") == 0) {
        const char *text;
        size_t text_length;
        int64_t start, count;
        size_t begin, amount;
        if (!argument_text(arguments, 0u, &text, &text_length, result) ||
            !argument_integer(arguments, 1u, &start, result) ||
            !argument_integer(arguments, 2u, &count, result)) return 0;
        if (start < 0) start = 0;
        if ((uint64_t)start > text_length) start = (int64_t)text_length;
        if (count < 0) count = 0;
        begin = (size_t)start;
        amount = (uint64_t)count > text_length - begin ? text_length - begin : (size_t)count;
        return set_text(result, text + begin, amount);
    }
    if (strcmp(operation, "text.find") == 0) {
        const char *text, *needle;
        size_t text_length, needle_length, position = 0u;
        if (!argument_text(arguments, 0u, &text, &text_length, result) ||
            !argument_text(arguments, 1u, &needle, &needle_length, result)) return 0;
        if (!find_bytes(text, text_length, needle, needle_length, &position)) set_integer(result, -1);
        else set_integer(result, (int64_t)position);
        return 1;
    }
    if (strcmp(operation, "text.from_number") == 0) {
        const char *text;
        size_t length;
        if (!value_to_text(&arguments[0], conversion, sizeof(conversion), &text, &length)) {
            set_error(result, 4, "text.from_number menerima nilai yang tidak dapat diformat");
            return 0;
        }
        return set_text(result, text, length);
    }
    if (strcmp(operation, "text.to_integer") == 0) {
        const char *text;
        size_t length;
        char buffer[VU_HOST_TEXT_CAPACITY];
        char *begin, *end;
        long long value;
        if (!argument_text(arguments, 0u, &text, &length, result)) return 0;
        if (length >= sizeof(buffer)) { set_integer(result, 0); return 1; }
        memcpy(buffer, text, length); buffer[length] = '\0';
        begin = buffer;
        while (*begin == ' ' || *begin == '\t' || *begin == '\n' || *begin == '\r' || *begin == '\f' || *begin == '\v') ++begin;
        errno = 0;
        value = strtoll(begin, &end, 10);
        while (*end == ' ' || *end == '\t' || *end == '\n' || *end == '\r' || *end == '\f' || *end == '\v') ++end;
        if (begin == end || *end != '\0' || errno == ERANGE) value = 0;
        set_integer(result, (int64_t)value);
        return 1;
    }
    if (strcmp(operation, "text.normalize_newlines") == 0) {
        const char *text;
        size_t length, i, out = 0u;
        if (!argument_text(arguments, 0u, &text, &length, result)) return 0;
        for (i = 0u; i < length; ++i) {
            if (text[i] == '\r') {
                if (i + 1u < length && text[i + 1u] == '\n') ++i;
                if (out + 1u >= sizeof(result->value_text)) { set_error(result, 7, "hasil normalisasi newline terlalu panjang"); return 0; }
                result->value_text[out++] = '\n';
            } else {
                if (out + 1u >= sizeof(result->value_text)) { set_error(result, 7, "hasil normalisasi newline terlalu panjang"); return 0; }
                result->value_text[out++] = text[i];
            }
        }
        result->value_text[out] = '\0';
        result->value.type = VU_VALUE_TEXT;
        result->value.integer = 0;
        result->value.boolean = 0;
        result->value.text = result->value_text;
        result->value.text_len = out;
        return 1;
    }
    if (strcmp(operation, "text.quote") == 0) {
        const char *text;
        size_t length;
        if (!argument_text(arguments, 0u, &text, &length, result)) return 0;
        return quote_text(text, length, result);
    }
    if (strcmp(operation, "unicode.from_codepoint") == 0) {
        int64_t codepoint;
        char encoded[4];
        size_t length;
        if (!argument_integer(arguments, 0u, &codepoint, result)) return 0;
        if (codepoint < 0 || codepoint > 0x10FFFF || (codepoint >= 0xD800 && codepoint <= 0xDFFF)) {
            set_error(result, 7, "kode Unicode bukan nilai skalar yang sah");
            return 0;
        }
        length = utf8_encode_one((uint32_t)codepoint, encoded);
        return set_text(result, encoded, length);
    }
    if (strcmp(operation, "unicode.codepoint") == 0) {
        const char *text;
        size_t length, width;
        uint32_t codepoint;
        if (!argument_text(arguments, 0u, &text, &length, result)) return 0;
        if (!utf8_decode_one((const unsigned char *)text, length, &codepoint, &width) || width != length) {
            set_integer(result, -1);
        } else {
            set_integer(result, (int64_t)codepoint);
        }
        return 1;
    }
    if (strcmp(operation, "hash.djb2") == 0 || strcmp(operation, "hash.fnv64") == 0) {
        const char *text;
        size_t length, i;
        uint64_t hash;
        if (!argument_text(arguments, 0u, &text, &length, result)) return 0;
        if (strcmp(operation, "hash.djb2") == 0) {
            hash = 5381u;
            for (i = 0u; i < length; ++i) hash = ((hash << 5) + hash) + (unsigned char)text[i];
        } else {
            hash = UINT64_C(14695981039346656037);
            for (i = 0u; i < length; ++i) { hash ^= (unsigned char)text[i]; hash *= UINT64_C(1099511628211); }
        }
        set_integer(result, (int64_t)hash);
        return 1;
    }
    if (strcmp(operation, "time.unix_seconds") == 0) {
        time_t now = time(NULL);
        if (now == (time_t)-1) {
            set_errno_error(result, "gagal membaca waktu sistem");
            return 0;
        }
        set_integer(result, (int64_t)now);
        return 1;
    }

    set_error(result, 1, "operation ID tidak didukung oleh Native Host Runtime v1");
    return 0;
}

int vu_host_call(
    const vu_host_context *context,
    const char *operation,
    size_t argument_count,
    const vu_host_value *arguments,
    vu_host_result *result
) {
    const char *capability;
    uint32_t required;

    if (context == NULL || operation == NULL || result == NULL ||
        (argument_count != 0u && arguments == NULL)) return 0;

    memset(result, 0, sizeof(*result));
    (void)snprintf(result->operation, sizeof(result->operation), "%s", operation);
    capability = capability_name(operation);
    (void)snprintf(result->capability, sizeof(result->capability), "%s", capability);
    result->code = 0;
    (void)snprintf(result->code_name, sizeof(result->code_name), "%s", "OK");

    if ((context->capability_mask & ~VU_CAP_ALL) != 0u) {
        set_error(result, 4, "capability mask berisi bit yang tidak dikenal");
        return 1;
    }
    if (!operation_known(operation)) {
        set_error(result, 1, "operation ID tidak didukung oleh Native Host Runtime v1");
        return 1;
    }
    if (!check_arity(operation, argument_count)) {
        set_error(result, 2, "jumlah argumen tidak sesuai dengan signature Host ABI v3");
        return 1;
    }
    required = capability_bit(capability);
    if (required != 0u && (context->capability_mask & required) == 0u) {
        char message[VU_HOST_MESSAGE_CAPACITY];
        (void)snprintf(message, sizeof(message), "kapabilitas host ditolak: %s", capability);
        set_error(result, 5, message);
        return 1;
    }

    if (!execute_operation(context, operation, argument_count, arguments, result)) {
        if (result->code == 0) set_error(result, 8, "Native Host Runtime gagal tanpa kode error");
        return 1;
    }
    result->ok = 1;
    result->code = 0;
    (void)snprintf(result->code_name, sizeof(result->code_name), "%s", "OK");
    result->message[0] = '\0';
    return 1;
}

const char *vu_host_abi_version(void) {
    return "3.0";
}

const char *vu_host_result_contract(void) {
    return VU_HOST_RESULT_CONTRACT;
}

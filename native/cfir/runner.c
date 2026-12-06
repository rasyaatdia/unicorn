#define _POSIX_C_SOURCE 200809L
#include "json.h"
#include "hostabi.h"

#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define VU_CFIR_MAX_FILE (32u * 1024u * 1024u)
#define VU_CFIR_MAX_INSTRUCTIONS 1000000u
#define VU_CFIR_STEP_LIMIT 10000000u
#define VU_CFIR_MAX_CALL_DEPTH 128u
#define VU_CFIR_MAX_VARIABLES 2000000u
#define VU_CFIR_MAX_ARRAYS 2048u
#define VU_CFIR_MAX_ARRAY_LENGTH 8192u
#define VU_CFIR_MAX_ARRAY_ELEMENTS 65536u
#define VU_CFIR_MAX_OBJECTS 2048u
#define VU_CFIR_MAX_OBJECT_PROPERTIES 32u
#define VU_CFIR_MAX_OBJECT_BUILDER_DEPTH 64u

typedef enum value_type {
    VALUE_EMPTY = 0,
    VALUE_INTEGER = 1,
    VALUE_TEXT = 2,
    VALUE_BOOLEAN = 3,
    VALUE_OBJECT = 4,
    VALUE_ARRAY = 5,
    VALUE_DECIMAL = 6
} value_type;

typedef struct value {
    value_type type;
    int64_t integer;
    double decimal;
    int boolean;
    char *text;
    size_t text_length;
    struct array_object *array;
    struct object_instance *object;
} value;

typedef struct array_object {
    size_t length;
    value_type element_type;
    value *items;
} array_object;

typedef struct array_budget {
    size_t count;
    size_t elements;
} array_budget;

typedef struct object_property {
    char *name;
    value data;
} object_property;

typedef struct object_instance {
    char *name;
    size_t property_count;
    object_property properties[VU_CFIR_MAX_OBJECT_PROPERTIES];
} object_instance;

typedef struct object_budget {
    size_t count;
} object_budget;

typedef struct object_builder_frame {
    object_instance *object;
    size_t expected_properties;
} object_builder_frame;

typedef struct object_runtime {
    object_budget budget;
    object_builder_frame builders[VU_CFIR_MAX_OBJECT_BUILDER_DEPTH];
    size_t builder_depth;
} object_runtime;

typedef struct instruction {
    char *opcode;
    char *operand;
    int64_t immediate;
    int64_t target;
    int64_t stack_height_after;
} instruction;

typedef struct variable {
    char *name;
    value data;
    value_type declared_type;
    int is_constant;
} variable;

typedef struct function_descriptor {
    char *name;
    size_t entry;
    size_t end;
    size_t arity;
    char *parameters[8];
} function_descriptor;

typedef struct call_frame {
    size_t function_index;
    size_t return_pc;
    size_t stack_base;
    size_t variable_base;
    size_t previous_scope_base;
} call_frame;

typedef struct allocation_list {
    char **items;
    size_t count;
    size_t capacity;
} allocation_list;

typedef struct program {
    char *source;
    size_t source_length;
    vu_json_doc json;
    instruction *instructions;
    size_t instruction_count;
    size_t main_instruction_count;
    function_descriptor *functions;
    size_t function_count;
    size_t *function_slots;
    size_t function_slot_count;
    uint32_t required_capabilities;
    allocation_list allocations;
} program;

static void fail(const char *message) {
    fprintf(stderr, "Native CFIR Runner: %s\n", message);
}

static int keep_allocation(allocation_list *list, char *pointer) {
    char **grown;
    size_t capacity;
    if (pointer == NULL) return 0;
    if (list->count == list->capacity) {
        capacity = list->capacity == 0u ? 32u : list->capacity * 2u;
        if (capacity < list->capacity) return 0;
        grown = (char **)realloc(list->items, capacity * sizeof(*grown));
        if (grown == NULL) return 0;
        list->items = grown;
        list->capacity = capacity;
    }
    list->items[list->count++] = pointer;
    return 1;
}

static char *copy_text(program *p, const char *text, size_t length) {
    char *copy;
    if (length == SIZE_MAX) return NULL;
    copy = (char *)malloc(length + 1u);
    if (copy == NULL) return NULL;
    if (length != 0u) memcpy(copy, text, length);
    copy[length] = '\0';
    if (!keep_allocation(&p->allocations, copy)) {
        free(copy);
        return NULL;
    }
    return copy;
}

static void *tracked_calloc(program *p, size_t count, size_t size) {
    void *memory;
    if (size != 0u && count > SIZE_MAX / size) return NULL;
    memory = calloc(count == 0u ? 1u : count, size == 0u ? 1u : size);
    if (memory == NULL) return NULL;
    if (!keep_allocation(&p->allocations, (char *)memory)) {
        free(memory);
        return NULL;
    }
    return memory;
}

static array_object *array_create(program *p, array_budget *budget, size_t length,
                                  const value *initial_items, int initialize_zero,
                                  value_type zero_type) {
    array_object *array;
    size_t i;
    if (budget->count >= VU_CFIR_MAX_ARRAYS || length > VU_CFIR_MAX_ARRAY_LENGTH ||
        length > VU_CFIR_MAX_ARRAY_ELEMENTS - budget->elements) return NULL;
    array = (array_object *)tracked_calloc(p, 1u, sizeof(*array));
    if (array == NULL) return NULL;
    if (length != 0u) {
        array->items = (value *)tracked_calloc(p, length, sizeof(*array->items));
        if (array->items == NULL) return NULL;
        if (initial_items != NULL) {
            memcpy(array->items, initial_items, length * sizeof(*array->items));
        } else if (initialize_zero) {
            for (i = 0u; i < length; ++i) {
                array->items[i].type = zero_type;
                if (zero_type == VALUE_DECIMAL) array->items[i].decimal = 0.0;
                else array->items[i].integer = 0;
            }
        }
    }
    array->length = length;
    array->element_type = zero_type;
    ++budget->count;
    budget->elements += length;
    return array;
}

static object_instance *object_create(program *p, object_budget *budget,
                                      const char *name) {
    object_instance *object;
    if (budget->count >= VU_CFIR_MAX_OBJECTS || name == NULL || name[0] == '\0') return NULL;
    object = (object_instance *)tracked_calloc(p, 1u, sizeof(*object));
    if (object == NULL) return NULL;
    object->name = copy_text(p, name, strlen(name));
    if (object->name == NULL) return NULL;
    ++budget->count;
    return object;
}

static size_t object_find_property(const object_instance *object, const char *name) {
    size_t i;
    if (object == NULL || name == NULL) return SIZE_MAX;
    for (i = 0u; i < object->property_count; ++i) {
        if (strcmp(object->properties[i].name, name) == 0) return i;
    }
    return SIZE_MAX;
}

static int object_set_property(program *p, object_instance *object,
                               const char *name, value data) {
    size_t index;
    char *owned_name;
    if (object == NULL || name == NULL || name[0] == '\0') return 0;
    index = object_find_property(object, name);
    if (index != SIZE_MAX) {
        object->properties[index].data = data;
        return 1;
    }
    if (object->property_count >= VU_CFIR_MAX_OBJECT_PROPERTIES) return 0;
    owned_name = copy_text(p, name, strlen(name));
    if (owned_name == NULL) return 0;
    index = object->property_count++;
    object->properties[index].name = owned_name;
    object->properties[index].data = data;
    return 1;
}

static int object_get_property(const object_instance *object, const char *name,
                               value *out) {
    size_t index = object_find_property(object, name);
    if (index == SIZE_MAX) return 0;
    *out = object->properties[index].data;
    return 1;
}

static int token_string(program *p, size_t token, char **text, size_t *length) {
    char *decoded = NULL;
    size_t decoded_length = 0u;
    if (!vu_json_decode_string(&p->json, token, &decoded, &decoded_length)) return 0;
    if (!keep_allocation(&p->allocations, decoded)) {
        free(decoded);
        return 0;
    }
    *text = decoded;
    *length = decoded_length;
    return 1;
}

static int token_number(program *p, size_t token, int64_t *number) {
    return vu_json_token_i64(&p->json, token, number);
}

static size_t field(program *p, size_t object, const char *name) {
    return vu_json_object_get(&p->json, object, name);
}

static int required_number(program *p, size_t object, const char *name, int64_t *out) {
    size_t token = field(p, object, name);
    return token != SIZE_MAX && token_number(p, token, out);
}

static int required_string(program *p, size_t object, const char *name, const char *expected) {
    size_t token = field(p, object, name);
    return token != SIZE_MAX && vu_json_token_string_equals(&p->json, token, expected);
}

static int read_file(program *p, const char *path) {
    FILE *file;
    long size;
    char *buffer;
    size_t read_count;
    file = fopen(path, "rb");
    if (file == NULL) {
        fprintf(stderr, "Native CFIR Runner: tidak dapat membuka %s: %s\n", path, strerror(errno));
        return 0;
    }
    if (fseek(file, 0, SEEK_END) != 0 || (size = ftell(file)) < 0 || (unsigned long)size > VU_CFIR_MAX_FILE || fseek(file, 0, SEEK_SET) != 0) {
        fail("ukuran artefak tidak sah atau melebihi 32 MiB");
        fclose(file);
        return 0;
    }
    buffer = (char *)malloc((size_t)size + 1u);
    if (buffer == NULL) {
        fail("memori untuk artefak tidak cukup");
        fclose(file);
        return 0;
    }
    read_count = fread(buffer, 1u, (size_t)size, file);
    if (read_count != (size_t)size || ferror(file)) {
        fail("gagal membaca seluruh artefak");
        free(buffer);
        fclose(file);
        return 0;
    }
    fclose(file);
    buffer[read_count] = '\0';
    p->source = buffer;
    p->source_length = read_count;
    return 1;
}

static uint32_t operation_capability(const char *operation) {
    if (strcmp(operation, "io.print_line") == 0 || strcmp(operation, "io.write") == 0 || strcmp(operation, "io.newline") == 0) return VU_CAP_CONSOLE_WRITE;
    if (strcmp(operation, "io.read_text") == 0) return VU_CAP_CONSOLE_READ;
    if (strcmp(operation, "fs.read_text") == 0) return VU_CAP_FS_READ;
    if (strcmp(operation, "fs.write_text") == 0 || strcmp(operation, "fs.append_text") == 0 || strcmp(operation, "fs.remove_file") == 0) return VU_CAP_FS_WRITE;
    if (strcmp(operation, "fs.file_size") == 0 || strcmp(operation, "fs.absolute_path") == 0) return VU_CAP_FS_METADATA;
    if (strcmp(operation, "process.arg_count") == 0 || strcmp(operation, "process.arg_at") == 0) return VU_CAP_PROCESS_ARGS;
    if (strcmp(operation, "time.unix_seconds") == 0) return VU_CAP_CLOCK_READ;
    return 0u;
}

static int operation_supported(const char *operation) {
    static const char *const supported[] = {
        "io.print_line", "io.write", "io.newline", "io.read_text",
        "fs.read_text", "fs.write_text", "fs.append_text", "fs.file_size",
        "fs.remove_file", "fs.absolute_path", "process.arg_count", "process.arg_at",
        "time.unix_seconds", "array.new", "array.new_decimal", "value.length",
        "text.equal", "text.slice", "text.find", "text.from_number",
        "text.to_integer", "text.normalize_newlines", "text.quote",
        "unicode.from_codepoint", "unicode.codepoint", "hash.djb2", "hash.fnv64"
    };
    size_t i;
    for (i = 0u; i < sizeof(supported) / sizeof(supported[0]); ++i) {
        if (strcmp(operation, supported[i]) == 0) return 1;
    }
    return 0;
}

static int opcode_supported(const char *opcode) {
    static const char *const supported[] = {
        "PUSH_NUMBER", "PUSH_TEXT", "PUSH_BOOL", "LOAD_NAME", "NEGATE", "BOOL_NOT",
        "ADD", "SUB", "MUL", "DIV", "MOD", "CMP_GT", "CMP_LT", "CMP_EQ", "CMP_NE",
        "AND", "OR", "DECLARE_VAR", "DECLARE_CONST", "DECLARE_SHARED", "STORE_NAME",
        "CALL_BUILTIN", "CALL_NAME", "PRINT", "POP", "NOP", "JUMP", "JUMP_IF_FALSE",
        "RETURN", "RETURN_VOID", "HALT", "MAKE_ARRAY", "INDEX_GET", "INDEX_SET",
        "OBJECT_BEGIN", "OBJECT_FIELD", "OBJECT_END", "DEFINE_OBJECT", "MEMBER_GET",
        "CMP_SIMILAR", "CMP_NEAR", "CMP_EXACT", "DECLARE_TYPED"
    };
    size_t i;
    for (i = 0u; i < sizeof(supported) / sizeof(supported[0]); ++i) {
        if (strcmp(opcode, supported[i]) == 0) return 1;
    }
    return 0;
}

static int valid_typed_operand(const char *operand, value_type *declared_type,
                               const char **name) {
    const char *separator;
    if (operand == NULL) return 0;
    separator = strchr(operand, ':');
    if (separator == NULL || separator == operand || separator[1] == '\0' ||
        strchr(separator + 1, ':') != NULL) return 0;
    if ((size_t)(separator - operand) == 4u && memcmp(operand, "teks", 4u) == 0) {
        *declared_type = VALUE_TEXT;
    } else if ((size_t)(separator - operand) == 7u && memcmp(operand, "desimal", 7u) == 0) {
        *declared_type = VALUE_DECIMAL;
    } else {
        return 0;
    }
    *name = separator + 1;
    return 1;
}

static int parse_decimal(const char *text, double *out) {
    const unsigned char *cursor = (const unsigned char *)text;
    char *end;
    double value;
    int before = 0;
    int after = 0;
    if (text == NULL || *text == '\0') return 0;
    if (*cursor == '-') ++cursor;
    while (*cursor >= '0' && *cursor <= '9') { ++before; ++cursor; }
    if (*cursor != '.' || before == 0) return 0;
    ++cursor;
    while (*cursor >= '0' && *cursor <= '9') { ++after; ++cursor; }
    if (after == 0 || *cursor != '\0') return 0;
    errno = 0;
    value = strtod(text, &end);
    if (errno == ERANGE || end == text || *end != '\0' || !isfinite(value)) return 0;
    *out = value;
    return 1;
}

static int parse_integer(const char *text, int64_t *out) {
    char *end;
    long long number;
    char canonical[64];
    errno = 0;
    number = strtoll(text, &end, 10);
    if (errno != 0 || *text == '\0' || *end != '\0') return 0;
    (void)snprintf(canonical, sizeof(canonical), "%lld", number);
    if (strcmp(canonical, text) != 0) return 0;
    *out = (int64_t)number;
    return 1;
}

static int format_decimal(double number, char *buffer, size_t capacity) {
    char candidate[64];
    int precision;
    if (!isfinite(number) || capacity == 0u) return 0;
    if (number == 0.0) {
        int written = snprintf(buffer, capacity, "%s", signbit(number) ? "-0" : "0");
        return written >= 0 && (size_t)written < capacity;
    }
    for (precision = 1; precision <= 17; ++precision) {
        char *end;
        double parsed;
        int written = snprintf(candidate, sizeof(candidate), "%.*g", precision, number);
        if (written < 0 || (size_t)written >= sizeof(candidate)) return 0;
        errno = 0;
        parsed = strtod(candidate, &end);
        if (errno == 0 && *end == '\0' && parsed == number) {
            if ((size_t)written >= capacity) return 0;
            memcpy(buffer, candidate, (size_t)written + 1u);
            return 1;
        }
    }
    return 0;
}

static int value_is_numeric(value_type type) {
    return type == VALUE_INTEGER || type == VALUE_DECIMAL;
}

static double value_as_double(const value *source) {
    return source->type == VALUE_DECIMAL ? source->decimal : (double)source->integer;
}

static uint64_t function_name_hash(const char *name) {
    uint64_t hash = UINT64_C(14695981039346656037);
    const unsigned char *cursor = (const unsigned char *)name;
    while (*cursor != 0u) {
        hash ^= (uint64_t)*cursor++;
        hash *= UINT64_C(1099511628211);
    }
    return hash;
}

static size_t find_function(const program *p, const char *name) {
    size_t mask;
    size_t slot;
    size_t probes = 0u;
    if (p->function_slots == NULL || p->function_slot_count == 0u) return SIZE_MAX;
    mask = p->function_slot_count - 1u;
    slot = (size_t)function_name_hash(name) & mask;
    while (probes < p->function_slot_count) {
        size_t index = p->function_slots[slot];
        if (index == SIZE_MAX) return SIZE_MAX;
        if (strcmp(p->functions[index].name, name) == 0) return index;
        slot = (slot + 1u) & mask;
        ++probes;
    }
    return SIZE_MAX;
}

static int load_instruction(program *p, size_t array_token, size_t index, instruction *out) {
    size_t record = vu_json_array_get(&p->json, array_token, index);
    size_t token;
    size_t length;
    if (record == SIZE_MAX || p->json.tokens[record].type != VU_JSON_ARRAY || p->json.tokens[record].children != 9u) return 0;
    token = vu_json_array_get(&p->json, record, 0u);
    if (!token_string(p, token, &out->opcode, &length)) return 0;
    token = vu_json_array_get(&p->json, record, 1u);
    if (!token_string(p, token, &out->operand, &length)) return 0;
    token = vu_json_array_get(&p->json, record, 2u);
    if (!token_number(p, token, &out->immediate)) return 0;
    token = vu_json_array_get(&p->json, record, 5u);
    if (!token_number(p, token, &out->target)) return 0;
    token = vu_json_array_get(&p->json, record, 8u);
    if (!token_number(p, token, &out->stack_height_after)) return 0;
    return 1;
}

static int verify_program(program *p) {
    int64_t abi_major, abi_minor, instruction_stride, instruction_count;
    int64_t main_count, function_stride, function_count, required;
    size_t root = 0u;
    size_t instructions_token;
    size_t functions_token;
    size_t i;
    size_t current_function = 0u;
    size_t halt_count = 0u;
    const char *object_builder_names[VU_CFIR_MAX_OBJECT_BUILDER_DEPTH];
    size_t object_builder_expected[VU_CFIR_MAX_OBJECT_BUILDER_DEPTH];
    size_t object_builder_fields[VU_CFIR_MAX_OBJECT_BUILDER_DEPTH];
    size_t object_builder_depth = 0u;
    uint32_t computed_required = 0u;
    if (!vu_json_parse(&p->json, p->source, p->source_length)) {
        fprintf(stderr, "Native CFIR Runner: JSON tidak sah: %s\n", p->json.error);
        return 0;
    }
    if (p->json.tokens[root].type != VU_JSON_OBJECT ||
        !required_string(p, root, "format", "UNICORN26-SEED-CFIR") ||
        !required_string(p, root, "version", "1.2.0") ||
        !required_string(p, root, "kind", "CFIR-1") ||
        !required_string(p, root, "host_result", "HostCallResult-1") ||
        !required_string(p, root, "host_capability_model", "bitset-v1")) {
        fail("header CFIR tidak dikenal; diperlukan UNICORN26-SEED-CFIR 1.2.0 / CFIR-1");
        return 0;
    }
    if (!required_number(p, root, "host_abi_major", &abi_major) ||
        !required_number(p, root, "host_abi_minor", &abi_minor) ||
        abi_major != 3 || abi_minor != 0) {
        fail("Host ABI tidak cocok; runner ini memerlukan ABI 3.0");
        return 0;
    }
    if (!required_number(p, root, "instruction_stride", &instruction_stride) || instruction_stride != 9 ||
        !required_number(p, root, "instruction_count", &instruction_count) || instruction_count < 2 || instruction_count > (int64_t)VU_CFIR_MAX_INSTRUCTIONS ||
        !required_number(p, root, "main_instruction_count", &main_count) ||
        !required_number(p, root, "function_stride", &function_stride) || function_stride != 12 ||
        !required_number(p, root, "function_count", &function_count) || function_count < 1 || function_count > 65536 ||
        !required_number(p, root, "required_host_capabilities", &required) || required < 0 || required > (int64_t)VU_CAP_ALL) {
        fail("metadata jumlah/stride/capability CFIR tidak sah");
        return 0;
    }
    instructions_token = field(p, root, "instructions");
    functions_token = field(p, root, "functions");
    if (instructions_token == SIZE_MAX || p->json.tokens[instructions_token].type != VU_JSON_ARRAY ||
        p->json.tokens[instructions_token].children != (size_t)instruction_count ||
        functions_token == SIZE_MAX || p->json.tokens[functions_token].type != VU_JSON_ARRAY ||
        p->json.tokens[functions_token].children != (size_t)function_count) {
        fail("jumlah record tidak cocok dengan metadata CFIR");
        return 0;
    }
    if (main_count < 1 || main_count >= instruction_count - 1) {
        fail("main_instruction_count berada di luar rentang instruction stream");
        return 0;
    }

    p->instruction_count = (size_t)instruction_count;
    p->main_instruction_count = (size_t)main_count;
    p->function_count = (size_t)function_count;
    p->instructions = (instruction *)calloc(p->instruction_count, sizeof(*p->instructions));
    p->functions = (function_descriptor *)calloc(p->function_count, sizeof(*p->functions));
    p->function_slot_count = 16u;
    while (p->function_slot_count < p->function_count * 2u) {
        if (p->function_slot_count > SIZE_MAX / 2u) {
            fail("function hash table size overflow");
            return 0;
        }
        p->function_slot_count *= 2u;
    }
    p->function_slots = (size_t *)malloc(p->function_slot_count * sizeof(*p->function_slots));
    if (p->instructions == NULL || p->functions == NULL || p->function_slots == NULL) {
        fail("memori instruction/function table tidak cukup");
        return 0;
    }
    for (i = 0u; i < p->function_slot_count; ++i) p->function_slots[i] = SIZE_MAX;

    /* Function descriptors own contiguous [entry, end) ranges after main. */
    {
        size_t expected_entry = p->main_instruction_count;
        for (i = 0u; i < p->function_count; ++i) {
            size_t record = vu_json_array_get(&p->json, functions_token, i);
            size_t name_token;
            size_t entry_token;
            size_t end_token;
            size_t arity_token;
            int64_t entry, end, arity;
            size_t slot;
            size_t probes = 0u;
            size_t function_name_length = 0u;
            function_descriptor *fn = &p->functions[i];
            if (record == SIZE_MAX || p->json.tokens[record].type != VU_JSON_ARRAY || p->json.tokens[record].children != 12u) {
                fail("descriptor fungsi harus berupa record 12 slot");
                return 0;
            }
            name_token = vu_json_array_get(&p->json, record, 0u);
            entry_token = vu_json_array_get(&p->json, record, 1u);
            end_token = vu_json_array_get(&p->json, record, 2u);
            arity_token = vu_json_array_get(&p->json, record, 3u);
            if (name_token == SIZE_MAX || p->json.tokens[name_token].type != VU_JSON_STRING ||
                !token_number(p, entry_token, &entry) || !token_number(p, end_token, &end) || !token_number(p, arity_token, &arity) ||
                arity < 0 || arity > 8 || entry < 0 || end <= entry || entry != (int64_t)expected_entry || end > instruction_count - 1) {
                fail("nama/entry/end/arity descriptor fungsi tidak sah atau rentang tidak kontigu");
                return 0;
            }
            if (!token_string(p, name_token, &fn->name, &function_name_length) || function_name_length == 0u) {
                fail("nama fungsi kosong atau tidak dapat didekode");
                return 0;
            }
            fn->entry = (size_t)entry;
            fn->end = (size_t)end; /* exclusive */
            fn->arity = (size_t)arity;
            slot = (size_t)function_name_hash(fn->name) & (p->function_slot_count - 1u);
            while (p->function_slots[slot] != SIZE_MAX && probes < p->function_slot_count) {
                size_t prior = p->function_slots[slot];
                if (strcmp(p->functions[prior].name, fn->name) == 0) {
                    fail("nama fungsi duplikat dalam function table");
                    return 0;
                }
                slot = (slot + 1u) & (p->function_slot_count - 1u);
                ++probes;
            }
            if (probes >= p->function_slot_count) {
                fail("function hash table penuh");
                return 0;
            }
            p->function_slots[slot] = i;
            {
                size_t j;
                for (j = 0u; j < 8u; ++j) {
                    size_t parameter = vu_json_array_get(&p->json, record, 4u + j);
                    size_t parameter_length = 0u;
                    if (!token_string(p, parameter, &fn->parameters[j], &parameter_length) ||
                        (j < fn->arity && parameter_length == 0u) ||
                        (j >= fn->arity && parameter_length != 0u)) {
                        fail("layout nama parameter fungsi tidak sah");
                        return 0;
                    }
                    if (j < fn->arity) {
                        size_t k;
                        for (k = 0u; k < j; ++k) {
                            if (strcmp(fn->parameters[k], fn->parameters[j]) == 0) {
                                fail("nama parameter fungsi duplikat");
                                return 0;
                            }
                        }
                    }
                }
            }
            expected_entry = fn->end;
        }
        if (expected_entry != p->instruction_count - 1u) {
            fail("rentang fungsi tidak menutup tepat sebelum HALT final");
            return 0;
        }
    }

    for (i = 0u; i < p->instruction_count; ++i) {
        instruction *ins = &p->instructions[i];
        size_t function_index = SIZE_MAX;
        if (!load_instruction(p, instructions_token, i, ins)) {
            fprintf(stderr, "Native CFIR Runner: record instruksi %zu rusak\n", i);
            return 0;
        }
        if (!opcode_supported(ins->opcode)) {
            fprintf(stderr, "Native CFIR Runner v5: opcode belum didukung: %s (PC %zu)\n", ins->opcode, i);
            return 0;
        }
        if (strcmp(ins->opcode, "PUSH_NUMBER") == 0) {
            int valid;
            int64_t integer_value;
            double decimal_value;
            valid = strchr(ins->operand, '.') != NULL
                ? parse_decimal(ins->operand, &decimal_value)
                : parse_integer(ins->operand, &integer_value);
            if (!valid || ins->immediate != 0 || ins->target != -1 ||
                ins->stack_height_after < 0) {
                fprintf(stderr, "Native CFIR Runner: literal PUSH_NUMBER tidak sah pada PC %zu\n", i);
                return 0;
            }
        } else if (strcmp(ins->opcode, "DECLARE_TYPED") == 0) {
            value_type declared_type;
            const char *declared_name;
            if (!valid_typed_operand(ins->operand, &declared_type, &declared_name) ||
                declared_name[0] == '\0' || ins->immediate != 0 || ins->target != -1 ||
                ins->stack_height_after < 0) {
                fprintf(stderr, "Native CFIR Runner: metadata DECLARE_TYPED tidak sah pada PC %zu\n", i);
                return 0;
            }
        } else if (strcmp(ins->opcode, "MAKE_ARRAY") == 0) {
            if (ins->immediate < 0 || (uint64_t)ins->immediate > VU_CFIR_MAX_ARRAY_LENGTH ||
                ins->operand[0] != '\0' || ins->target != -1 ||
                ins->stack_height_after < 1) {
                fprintf(stderr, "Native CFIR Runner: metadata MAKE_ARRAY tidak sah pada PC %zu\n", i);
                return 0;
            }
        } else if (strcmp(ins->opcode, "INDEX_GET") == 0) {
            if (ins->immediate != 0 || ins->operand[0] != '\0' || ins->target != -1 || ins->stack_height_after < 1) {
                fprintf(stderr, "Native CFIR Runner: metadata INDEX_GET tidak sah pada PC %zu\n", i);
                return 0;
            }
        } else if (strcmp(ins->opcode, "INDEX_SET") == 0) {
            if (ins->immediate != 0 || ins->operand[0] != '\0' || ins->target != -1 || ins->stack_height_after < 0) {
                fprintf(stderr, "Native CFIR Runner: metadata INDEX_SET tidak sah pada PC %zu\n", i);
                return 0;
            }
        } else if (strcmp(ins->opcode, "OBJECT_BEGIN") == 0) {
            if (ins->operand[0] == '\0' || ins->immediate < 1 ||
                (uint64_t)ins->immediate > VU_CFIR_MAX_OBJECT_PROPERTIES ||
                ins->target != -1 || ins->stack_height_after < 0 ||
                object_builder_depth >= VU_CFIR_MAX_OBJECT_BUILDER_DEPTH) {
                fprintf(stderr, "Native CFIR Runner: metadata OBJECT_BEGIN tidak sah pada PC %zu\n", i);
                return 0;
            }
            object_builder_names[object_builder_depth] = ins->operand;
            object_builder_expected[object_builder_depth] = (size_t)ins->immediate;
            object_builder_fields[object_builder_depth] = 0u;
            ++object_builder_depth;
        } else if (strcmp(ins->opcode, "OBJECT_FIELD") == 0) {
            if (object_builder_depth == 0u || ins->operand[0] == '\0' ||
                ins->immediate != 0 || ins->target != -1 || ins->stack_height_after < 0) {
                fprintf(stderr, "Native CFIR Runner: metadata OBJECT_FIELD tidak sah pada PC %zu\n", i);
                return 0;
            }
            ++object_builder_fields[object_builder_depth - 1u];
            if (object_builder_fields[object_builder_depth - 1u] >
                object_builder_expected[object_builder_depth - 1u]) {
                fprintf(stderr, "Native CFIR Runner: OBJECT_FIELD melebihi OBJECT_BEGIN pada PC %zu\n", i);
                return 0;
            }
        } else if (strcmp(ins->opcode, "OBJECT_END") == 0) {
            size_t top;
            if (object_builder_depth == 0u) {
                fprintf(stderr, "Native CFIR Runner: OBJECT_END tanpa OBJECT_BEGIN pada PC %zu\n", i);
                return 0;
            }
            top = object_builder_depth - 1u;
            if (strcmp(ins->operand, object_builder_names[top]) != 0 ||
                ins->immediate < 1 || (uint64_t)ins->immediate != object_builder_expected[top] ||
                object_builder_fields[top] != object_builder_expected[top] ||
                ins->target != -1 || ins->stack_height_after < 1) {
                fprintf(stderr, "Native CFIR Runner: metadata OBJECT_END tidak cocok pada PC %zu\n", i);
                return 0;
            }
            --object_builder_depth;
        } else if (strcmp(ins->opcode, "DEFINE_OBJECT") == 0) {
            if (ins->operand[0] == '\0' || ins->immediate != 0 ||
                ins->target != -1 || ins->stack_height_after < 0) {
                fprintf(stderr, "Native CFIR Runner: metadata DEFINE_OBJECT tidak sah pada PC %zu\n", i);
                return 0;
            }
        } else if (strcmp(ins->opcode, "MEMBER_GET") == 0) {
            if (ins->operand[0] == '\0' || ins->immediate != 0 ||
                ins->target != -1 || ins->stack_height_after < 1) {
                fprintf(stderr, "Native CFIR Runner: metadata MEMBER_GET tidak sah pada PC %zu\n", i);
                return 0;
            }
        }
        if (i >= p->main_instruction_count && i + 1u < p->instruction_count) {
            while (current_function < p->function_count && i >= p->functions[current_function].end) ++current_function;
            if (current_function < p->function_count && i >= p->functions[current_function].entry && i < p->functions[current_function].end) {
                function_index = current_function;
            }
            if (function_index == SIZE_MAX) {
                fail("instruksi di luar area main/fungsi");
                return 0;
            }
        }
        if (strcmp(ins->opcode, "JUMP") == 0 || strcmp(ins->opcode, "JUMP_IF_FALSE") == 0) {
            if (ins->target < 0 || ins->target >= instruction_count) {
                fprintf(stderr, "Native CFIR Runner: target jump di luar stream pada PC %zu\n", i);
                return 0;
            }
            if (i < p->main_instruction_count) {
                if ((size_t)ins->target >= p->main_instruction_count && (size_t)ins->target != p->instruction_count - 1u) {
                    fail("branch program utama tidak boleh masuk body fungsi");
                    return 0;
                }
            } else if (function_index != SIZE_MAX) {
                const function_descriptor *fn = &p->functions[function_index];
                if ((size_t)ins->target < fn->entry || (size_t)ins->target >= fn->end) {
                    fail("branch fungsi keluar dari rentang fungsi");
                    return 0;
                }
            }
        }
        if (strcmp(ins->opcode, "RETURN") == 0 || strcmp(ins->opcode, "RETURN_VOID") == 0) {
            if (function_index == SIZE_MAX) {
                fail("RETURN/RETURN_VOID ditemukan di luar rentang fungsi");
                return 0;
            }
        }
        if (strcmp(ins->opcode, "CALL_NAME") == 0) {
            size_t target_function = find_function(p, ins->operand);
            if (target_function == SIZE_MAX) {
                fprintf(stderr, "Native CFIR Runner: fungsi tidak dikenal: %s\n", ins->operand);
                return 0;
            }
            if (ins->immediate < 0 || (size_t)ins->immediate != p->functions[target_function].arity ||
                ins->target < 0 || (size_t)ins->target != p->functions[target_function].entry) {
                fprintf(stderr, "Native CFIR Runner: metadata CALL_NAME tidak cocok untuk %s\n", ins->operand);
                return 0;
            }
        }
        if (strcmp(ins->opcode, "CALL_BUILTIN") == 0) {
            if (!operation_supported(ins->operand)) {
                fprintf(stderr, "Native CFIR Runner v5: Host operation belum didukung: %s (PC %zu)\n", ins->operand, i);
                return 0;
            }
            computed_required |= operation_capability(ins->operand);
        } else if (strcmp(ins->opcode, "PRINT") == 0) {
            computed_required |= VU_CAP_CONSOLE_WRITE;
        } else if (strcmp(ins->opcode, "HALT") == 0) {
            ++halt_count;
            if (i + 1u != p->instruction_count) {
                fail("HALT harus menjadi instruksi terakhir");
                return 0;
            }
        }
    }
    if (object_builder_depth != 0u) {
        fail("OBJECT_BEGIN tidak memiliki OBJECT_END");
        return 0;
    }
    if (halt_count != 1u) {
        fail("stream harus memiliki tepat satu HALT di posisi terakhir");
        return 0;
    }
    if (p->instructions[p->main_instruction_count - 1u].opcode == NULL ||
        strcmp(p->instructions[p->main_instruction_count - 1u].opcode, "JUMP") != 0 ||
        p->instructions[p->main_instruction_count - 1u].target != (int64_t)(p->instruction_count - 1u)) {
        fail("main stream harus berakhir dengan JUMP ke HALT final");
        return 0;
    }
    for (i = 0u; i < p->function_count; ++i) {
        size_t last = p->functions[i].end - 1u;
        if (strcmp(p->instructions[last].opcode, "RETURN") != 0 && strcmp(p->instructions[last].opcode, "RETURN_VOID") != 0) {
            fail("body fungsi harus berakhir dengan RETURN atau RETURN_VOID");
            return 0;
        }
    }
    if (computed_required != (uint32_t)required) {
        fprintf(stderr, "Native CFIR Runner: required_host_capabilities tidak cocok (artifact=%" PRId64 ", computed=%u)\n", required, computed_required);
        return 0;
    }
    p->required_capabilities = computed_required;
    return 1;
}

static int truthy(value v) {
    if (v.type == VALUE_EMPTY) return 0;
    if (v.type == VALUE_BOOLEAN) return v.boolean != 0;
    if (v.type == VALUE_INTEGER) return v.integer != 0;
    if (v.type == VALUE_DECIMAL) return v.decimal != 0.0;
    if (v.type == VALUE_TEXT) return v.text_length != 0u;
    if (v.type == VALUE_ARRAY || v.type == VALUE_OBJECT) return 1;
    return 0;
}

static int value_as_text(const value *source, char *buffer, size_t capacity, const char **text, size_t *length) {
    int written;
    if (source->type == VALUE_TEXT) {
        *text = source->text;
        *length = source->text_length;
        return 1;
    }
    if (source->type == VALUE_INTEGER) written = snprintf(buffer, capacity, "%" PRId64, source->integer);
    else if (source->type == VALUE_DECIMAL) {
        if (!format_decimal(source->decimal, buffer, capacity)) return 0;
        written = (int)strlen(buffer);
    }
    else if (source->type == VALUE_BOOLEAN) written = snprintf(buffer, capacity, "%s", source->boolean ? "benar" : "salah");
    else if (source->type == VALUE_ARRAY && source->array != NULL) written = snprintf(buffer, capacity, "larik[%zu]", source->array->length);
    else if (source->type == VALUE_OBJECT && source->object != NULL) written = snprintf(buffer, capacity, "objek<%s>", source->object->name);
    else return 0;
    if (written < 0 || (size_t)written >= capacity) return 0;
    *text = buffer;
    *length = (size_t)written;
    return 1;
}

static int push(value *stack, size_t capacity, size_t *sp, value item) {
    if (*sp >= capacity) return 0;
    stack[(*sp)++] = item;
    return 1;
}

static int pop(value *stack, size_t *sp, value *out) {
    if (*sp == 0u) return 0;
    *out = stack[--*sp];
    return 1;
}

static size_t find_variable(variable *vars, size_t count, const char *name) {
    size_t i = count;
    while (i > 0u) {
        --i;
        if (strcmp(vars[i].name, name) == 0) return i;
    }
    return SIZE_MAX;
}

static int ensure_variable_capacity(variable **vars, size_t *capacity, size_t needed) {
    variable *grown;
    size_t next = *capacity;
    if (needed <= *capacity) return 1;
    while (next < needed) {
        if (next >= VU_CFIR_MAX_VARIABLES) return 0;
        if (next > VU_CFIR_MAX_VARIABLES / 2u) next = VU_CFIR_MAX_VARIABLES;
        else next *= 2u;
    }
    grown = (variable *)realloc(*vars, next * sizeof(*grown));
    if (grown == NULL) return 0;
    memset(grown + *capacity, 0, (next - *capacity) * sizeof(*grown));
    *vars = grown;
    *capacity = next;
    return 1;
}

static int push_host_result(program *p, const vu_host_result *host, value *out) {
    memset(out, 0, sizeof(*out));
    if (host->value.type == VU_VALUE_INTEGER) {
        out->type = VALUE_INTEGER;
        out->integer = host->value.integer;
        return 1;
    }
    if (host->value.type == VU_VALUE_BOOLEAN) {
        out->type = VALUE_BOOLEAN;
        out->boolean = host->value.boolean != 0;
        return 1;
    }
    if (host->value.type == VU_VALUE_TEXT) {
        out->type = VALUE_TEXT;
        out->text = copy_text(p, host->value.text, host->value.text_len);
        out->text_length = host->value.text_len;
        return out->text != NULL;
    }
    if (host->value.type == VU_VALUE_EMPTY) {
        out->type = VALUE_EMPTY;
        return 1;
    }
    return 0;
}

static int to_host_value(program *p, const value *source, vu_host_value *out) {
    char buffer[96];
    const char *text;
    size_t length;
    memset(out, 0, sizeof(*out));
    if (source->type == VALUE_INTEGER) {
        out->type = VU_VALUE_INTEGER;
        out->integer = source->integer;
        return 1;
    }
    if (source->type == VALUE_DECIMAL) {
        if (!value_as_text(source, buffer, sizeof(buffer), &text, &length)) return 0;
        out->type = VU_VALUE_TEXT;
        out->text = copy_text(p, text, length);
        out->text_len = length;
        return out->text != NULL;
    }
    if (source->type == VALUE_BOOLEAN) {
        out->type = VU_VALUE_BOOLEAN;
        out->boolean = source->boolean;
        return 1;
    }
    if (source->type == VALUE_TEXT) {
        out->type = VU_VALUE_TEXT;
        out->text = source->text;
        out->text_len = source->text_length;
        return 1;
    }
    if (source->type == VALUE_ARRAY || source->type == VALUE_OBJECT) {
        if (!value_as_text(source, buffer, sizeof(buffer), &text, &length)) return 0;
        out->type = VU_VALUE_TEXT;
        out->text = copy_text(p, text, length);
        out->text_len = length;
        return out->text != NULL;
    }
    return 0;
}

static int call_host(program *p, array_budget *budget, vu_host_context *context,
                     const instruction *ins, value *stack, size_t *sp, value *result) {
    vu_host_value args[8];
    vu_host_result host_result;
    size_t count;
    size_t base;
    size_t i;
    if (ins->immediate < 0 || ins->immediate > 8) {
        fail("CALL_BUILTIN arity di luar rentang 0..8");
        return 0;
    }
    count = (size_t)ins->immediate;
    if (*sp < count) {
        fail("CALL_BUILTIN mengalami stack underflow");
        return 0;
    }
    base = *sp - count;
    if (strcmp(ins->operand, "array.new") == 0 ||
        strcmp(ins->operand, "array.new_decimal") == 0) {
        array_object *array;
        value_type zero_type = strcmp(ins->operand, "array.new_decimal") == 0
            ? VALUE_DECIMAL : VALUE_INTEGER;
        if (count != 1u || stack[base].type != VALUE_INTEGER || stack[base].integer < 0 ||
            (uint64_t)stack[base].integer > VU_CFIR_MAX_ARRAY_LENGTH) {
            if (strcmp(ins->operand, "array.new") == 0)
                fail("array.new memerlukan satu panjang integer dalam batas 0..8192");
            else
                fail("array.new_decimal memerlukan satu panjang integer dalam batas 0..8192");
            return 0;
        }
        array = array_create(p, budget, (size_t)stack[base].integer, NULL, 1, zero_type);
        if (array == NULL) { fail("batas atau alokasi Native Array Runtime terlampaui"); return 0; }
        memset(result, 0, sizeof(*result));
        result->type = VALUE_ARRAY;
        result->array = array;
        *sp = base;
        return 1;
    }
    if (strcmp(ins->operand, "value.length") == 0) {
        size_t length;
        if (count != 1u) { fail("value.length memerlukan satu argumen"); return 0; }
        if (stack[base].type == VALUE_ARRAY && stack[base].array != NULL) {
            length = stack[base].array->length;
        } else if (stack[base].type == VALUE_TEXT) {
            const unsigned char *cursor = (const unsigned char *)stack[base].text;
            length = 0u;
            size_t byte_index = 0u;
            while (byte_index < stack[base].text_length) {
                unsigned char current = cursor[byte_index];
                if ((current & 0xC0u) != 0x80u) ++length;
                ++byte_index;
            }
        } else {
            fail("value.length hanya menerima teks atau array");
            return 0;
        }
        memset(result, 0, sizeof(*result));
        result->type = VALUE_INTEGER;
        result->integer = (int64_t)length;
        *sp = base;
        return 1;
    }
    for (i = 0u; i < count; ++i) {
        if (!to_host_value(p, &stack[base + i], &args[i])) {
            fail("CALL_BUILTIN menerima jenis nilai yang tidak didukung oleh Host ABI");
            return 0;
        }
    }
    if (!vu_host_call(context, ins->operand, count, args, &host_result)) {
        fail("API Native Host Runtime menerima pointer tidak sah");
        return 0;
    }
    if (!host_result.ok) {
        fprintf(stderr, "HostCallResult [%s] %s: %s\n", host_result.code_name, host_result.operation, host_result.message);
        return 0;
    }
    if (!push_host_result(p, &host_result, result)) {
        fail("gagal mengonversi hasil Native Host Runtime ke nilai CFIR");
        return 0;
    }
    *sp = base;
    return 1;
}

static int value_equal(const value *a, const value *b) {
    if (a->type != b->type) return 0;
    if (a->type == VALUE_INTEGER) return a->integer == b->integer;
    if (a->type == VALUE_DECIMAL) return a->decimal == b->decimal;
    if (a->type == VALUE_BOOLEAN) return a->boolean == b->boolean;
    if (a->type == VALUE_TEXT) return a->text_length == b->text_length && memcmp(a->text, b->text, a->text_length) == 0;
    if (a->type == VALUE_ARRAY) return a->array == b->array;
    if (a->type == VALUE_OBJECT) return a->object == b->object;
    return a->type == VALUE_EMPTY;
}

static int object_compare(const char *opcode, const object_instance *left,
                          const object_instance *right) {
    size_t i;
    if (left == NULL || right == NULL) return 0;
    if (strcmp(opcode, "CMP_SIMILAR") == 0) {
        value a, b;
        if (!object_get_property(left, "jenis", &a) ||
            !object_get_property(right, "jenis", &b)) return 0;
        return value_equal(&a, &b);
    }
    if (strcmp(opcode, "CMP_NEAR") == 0) {
        for (i = 0u; i < left->property_count; ++i) {
            value other;
            if (object_get_property(right, left->properties[i].name, &other) &&
                value_equal(&left->properties[i].data, &other)) return 1;
        }
        return 0;
    }
    if (left->property_count != right->property_count) return 0;
    for (i = 0u; i < left->property_count; ++i) {
        value other;
        if (!object_get_property(right, left->properties[i].name, &other) ||
            !value_equal(&left->properties[i].data, &other)) return 0;
    }
    return 1;
}

static int execute(program *p, uint32_t capability_mask, int argc, const char *const *argv) {
    value *stack;
    size_t stack_capacity;
    size_t sp = 0u;
    variable *vars;
    size_t var_capacity;
    size_t var_count = 0u;
    size_t scope_base = 0u;
    call_frame frames[VU_CFIR_MAX_CALL_DEPTH];
    size_t frame_count = 0u;
    array_budget arrays = {0u, 0u};
    object_runtime objects;
    size_t pc = 0u;
    uint64_t steps = 0u;
    vu_host_context host_context;
    memset(&objects, 0, sizeof(objects));
    memset(&host_context, 0, sizeof(host_context));
    host_context.capability_mask = capability_mask;
    host_context.argc = argc;
    host_context.argv = argv;
    host_context.stdin_fd = 0;
    host_context.stdout_fd = 1;
    host_context.stderr_fd = 2;

    stack_capacity = p->instruction_count * 2u + VU_CFIR_MAX_CALL_DEPTH * 8u + 16u;
    if (stack_capacity > 2000000u) stack_capacity = 2000000u;
    var_capacity = p->instruction_count + 16u;
    if (var_capacity > VU_CFIR_MAX_VARIABLES) var_capacity = VU_CFIR_MAX_VARIABLES;
    stack = (value *)calloc(stack_capacity, sizeof(*stack));
    vars = (variable *)calloc(var_capacity, sizeof(*vars));
    if (stack == NULL || vars == NULL) {
        free(stack);
        free(vars);
        fail("memori stack/variable table tidak cukup");
        return 0;
    }

    while (pc < p->instruction_count) {
        instruction *ins = &p->instructions[pc];
        value a, b, result;
        ++steps;
        if (steps > VU_CFIR_STEP_LIMIT) {
            fail("batas langkah 10.000.000 terlampaui");
            goto runtime_error;
        }
        memset(&result, 0, sizeof(result));
        if (strcmp(ins->opcode, "PUSH_NUMBER") == 0) {
            if (strchr(ins->operand, '.') != NULL) {
                if (!parse_decimal(ins->operand, &result.decimal)) {
                    fail("PUSH_NUMBER literal desimal tidak sah atau di luar rentang finite");
                    goto runtime_error;
                }
                result.type = VALUE_DECIMAL;
            } else {
                if (!parse_integer(ins->operand, &result.integer)) {
                    fail("PUSH_NUMBER bukan representasi integer 64-bit kanonis");
                    goto runtime_error;
                }
                result.type = VALUE_INTEGER;
            }
            if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "PUSH_TEXT") == 0) {
            result.type = VALUE_TEXT;
            result.text = copy_text(p, ins->operand, strlen(ins->operand));
            result.text_length = strlen(ins->operand);
            if (result.text == NULL || !push(stack, stack_capacity, &sp, result)) { fail("gagal menyimpan PUSH_TEXT atau stack overflow"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "PUSH_BOOL") == 0) {
            result.type = VALUE_BOOLEAN;
            result.boolean = ins->immediate != 0;
            if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "MAKE_ARRAY") == 0) {
            size_t count = (size_t)ins->immediate;
            size_t base;
            array_object *array;
            if (sp < count) { fail("stack underflow pada MAKE_ARRAY"); goto runtime_error; }
            base = sp - count;
            array = array_create(p, &arrays, count, stack + base, 0, VALUE_EMPTY);
            if (array == NULL) { fail("batas atau alokasi Native Array Runtime terlampaui pada MAKE_ARRAY"); goto runtime_error; }
            memset(&result, 0, sizeof(result));
            result.type = VALUE_ARRAY;
            result.array = array;
            sp = base;
            if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow sesudah MAKE_ARRAY"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "INDEX_GET") == 0) {
            value array_value;
            value index_value;
            if (!pop(stack, &sp, &index_value) || !pop(stack, &sp, &array_value)) {
                fail("stack underflow pada INDEX_GET"); goto runtime_error;
            }
            if (array_value.type != VALUE_ARRAY || array_value.array == NULL) {
                fail("INDEX_GET memerlukan nilai array"); goto runtime_error;
            }
            if (index_value.type != VALUE_INTEGER || index_value.integer < 0 ||
                (uint64_t)index_value.integer >= array_value.array->length) {
                fail("INDEX_GET indeks harus integer dan berada dalam batas array"); goto runtime_error;
            }
            result = array_value.array->items[(size_t)index_value.integer];
            if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow sesudah INDEX_GET"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "INDEX_SET") == 0) {
            value array_value;
            value index_value;
            value assigned_value;
            if (!pop(stack, &sp, &assigned_value) || !pop(stack, &sp, &index_value) || !pop(stack, &sp, &array_value)) {
                fail("stack underflow pada INDEX_SET"); goto runtime_error;
            }
            if (array_value.type != VALUE_ARRAY || array_value.array == NULL) {
                fail("INDEX_SET memerlukan nilai array"); goto runtime_error;
            }
            if (index_value.type != VALUE_INTEGER || index_value.integer < 0 ||
                (uint64_t)index_value.integer >= array_value.array->length) {
                fail("INDEX_SET indeks harus integer dan berada dalam batas array"); goto runtime_error;
            }
            array_value.array->items[(size_t)index_value.integer] = assigned_value;
            ++pc;
        } else if (strcmp(ins->opcode, "OBJECT_BEGIN") == 0) {
            object_instance *object;
            if (objects.builder_depth >= VU_CFIR_MAX_OBJECT_BUILDER_DEPTH) {
                fail("kedalaman builder objek native melebihi 64"); goto runtime_error;
            }
            object = object_create(p, &objects.budget, ins->operand);
            if (object == NULL) { fail("batas atau alokasi Native Object Runtime terlampaui"); goto runtime_error; }
            objects.builders[objects.builder_depth].object = object;
            objects.builders[objects.builder_depth].expected_properties = (size_t)ins->immediate;
            ++objects.builder_depth;
            ++pc;
        } else if (strcmp(ins->opcode, "OBJECT_FIELD") == 0) {
            value property_value;
            object_builder_frame *builder;
            if (objects.builder_depth == 0u || !pop(stack, &sp, &property_value)) {
                fail("OBJECT_FIELD tanpa builder atau nilai stack"); goto runtime_error;
            }
            builder = &objects.builders[objects.builder_depth - 1u];
            if (!object_set_property(p, builder->object, ins->operand, property_value)) {
                fail("OBJECT_FIELD gagal: properti duplikat melebihi batas atau alokasi gagal"); goto runtime_error;
            }
            ++pc;
        } else if (strcmp(ins->opcode, "OBJECT_END") == 0) {
            object_builder_frame builder;
            if (objects.builder_depth == 0u) { fail("OBJECT_END tanpa builder"); goto runtime_error; }
            builder = objects.builders[--objects.builder_depth];
            if (strcmp(builder.object->name, ins->operand) != 0 ||
                builder.expected_properties != (size_t)ins->immediate ||
                builder.object->property_count != builder.expected_properties) {
                fail("OBJECT_END tidak cocok dengan nama atau jumlah properti object"); goto runtime_error;
            }
            memset(&result, 0, sizeof(result));
            result.type = VALUE_OBJECT;
            result.object = builder.object;
            if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow sesudah OBJECT_END"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "DEFINE_OBJECT") == 0) {
            size_t check;
            if (!pop(stack, &sp, &result) || result.type != VALUE_OBJECT || result.object == NULL) {
                fail("DEFINE_OBJECT memerlukan nilai object"); goto runtime_error;
            }
            for (check = var_count; check > scope_base; --check) {
                if (strcmp(vars[check - 1u].name, ins->operand) == 0) {
                    fail("deklarasi object duplikat pada scope aktif"); goto runtime_error;
                }
            }
            if (!ensure_variable_capacity(&vars, &var_capacity, var_count + 1u)) {
                fail("variable table penuh saat DEFINE_OBJECT"); goto runtime_error;
            }
            vars[var_count].name = ins->operand;
            vars[var_count].data = result;
            vars[var_count].declared_type = VALUE_EMPTY;
            vars[var_count].is_constant = 0;
            ++var_count;
            ++pc;
        } else if (strcmp(ins->opcode, "MEMBER_GET") == 0) {
            value member_value;
            if (sp == 0u) { fail("stack underflow pada MEMBER_GET"); goto runtime_error; }
            if (stack[sp - 1u].type != VALUE_OBJECT || stack[sp - 1u].object == NULL) {
                fail("MEMBER_GET memerlukan nilai object"); goto runtime_error;
            }
            if (!object_get_property(stack[sp - 1u].object, ins->operand, &member_value)) {
                fprintf(stderr, "Native CFIR Runner: properti object tidak ditemukan: %s\n", ins->operand);
                goto runtime_error;
            }
            stack[sp - 1u] = member_value;
            ++pc;
        } else if (strcmp(ins->opcode, "DECLARE_VAR") == 0 || strcmp(ins->opcode, "DECLARE_CONST") == 0 || strcmp(ins->opcode, "DECLARE_SHARED") == 0 || strcmp(ins->opcode, "DECLARE_TYPED") == 0) {
            size_t check;
            value_type declared_type = VALUE_EMPTY;
            const char *declared_name = ins->operand;
            if (!pop(stack, &sp, &result)) { fail("stack underflow pada deklarasi variable"); goto runtime_error; }
            if (strcmp(ins->opcode, "DECLARE_TYPED") == 0) {
                if (!valid_typed_operand(ins->operand, &declared_type, &declared_name)) {
                    fail("metadata DECLARE_TYPED tidak sah"); goto runtime_error;
                }
                if (declared_type == VALUE_DECIMAL) {
                    if (result.type == VALUE_INTEGER) {
                        result.decimal = (double)result.integer;
                        result.type = VALUE_DECIMAL;
                    } else if (result.type != VALUE_DECIMAL) {
                        fail("DECLARE_TYPED desimal memerlukan nilai numerik"); goto runtime_error;
                    }
                } else if (declared_type == VALUE_TEXT) {
                    char text_buffer[128];
                    const char *text_value;
                    size_t text_length;
                    char *owned_text;
                    if (!value_as_text(&result, text_buffer, sizeof(text_buffer), &text_value, &text_length)) {
                        fail("DECLARE_TYPED teks tidak dapat memformat nilai awal"); goto runtime_error;
                    }
                    owned_text = copy_text(p, text_value, text_length);
                    if (owned_text == NULL) { fail("memori DECLARE_TYPED teks habis"); goto runtime_error; }
                    result.type = VALUE_TEXT;
                    result.text = owned_text;
                    result.text_length = text_length;
                }
            }
            for (check = var_count; check > scope_base; --check) {
                if (strcmp(vars[check - 1u].name, declared_name) == 0) { fail("deklarasi variable duplikat pada scope aktif"); goto runtime_error; }
            }
            if (!ensure_variable_capacity(&vars, &var_capacity, var_count + 1u)) { fail("variable table penuh"); goto runtime_error; }
            if (declared_type != VALUE_EMPTY) {
                vars[var_count].name = copy_text(p, declared_name, strlen(declared_name));
                if (vars[var_count].name == NULL) { fail("memori nama DECLARE_TYPED habis"); goto runtime_error; }
            } else {
                vars[var_count].name = ins->operand;
            }
            vars[var_count].data = result;
            vars[var_count].declared_type = declared_type;
            vars[var_count].is_constant = strcmp(ins->opcode, "DECLARE_CONST") == 0;
            ++var_count;
            ++pc;
        } else if (strcmp(ins->opcode, "LOAD_NAME") == 0) {
            size_t index = find_variable(vars, var_count, ins->operand);
            if (index == SIZE_MAX) { fprintf(stderr, "Native CFIR Runner: variable belum dideklarasikan: %s\n", ins->operand); goto runtime_error; }
            if (!push(stack, stack_capacity, &sp, vars[index].data)) { fail("stack overflow"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "STORE_NAME") == 0) {
            size_t index = find_variable(vars, var_count, ins->operand);
            if (index == SIZE_MAX || !pop(stack, &sp, &result)) { fail("STORE_NAME variable/stack tidak sah"); goto runtime_error; }
            if (vars[index].is_constant) { fail("konstanta tidak dapat diubah"); goto runtime_error; }
            if (vars[index].declared_type == VALUE_DECIMAL) {
                if (result.type == VALUE_INTEGER) {
                    result.decimal = (double)result.integer;
                    result.type = VALUE_DECIMAL;
                } else if (result.type != VALUE_DECIMAL) {
                    fail("STORE_NAME melanggar tipe desimal variabel"); goto runtime_error;
                }
            } else if (vars[index].declared_type == VALUE_TEXT && result.type != VALUE_TEXT) {
                fail("STORE_NAME melanggar tipe teks variabel"); goto runtime_error;
            }
            vars[index].data = result;
            ++pc;
        } else if (strcmp(ins->opcode, "NEGATE") == 0 || strcmp(ins->opcode, "BOOL_NOT") == 0) {
            if (sp == 0u) { fail("stack underflow pada operasi unary"); goto runtime_error; }
            if (strcmp(ins->opcode, "BOOL_NOT") == 0) {
                int inverted = !truthy(stack[sp - 1u]);
                stack[sp - 1u].type = VALUE_BOOLEAN;
                stack[sp - 1u].boolean = inverted;
                stack[sp - 1u].text = NULL;
                stack[sp - 1u].text_length = 0u;
            } else {
                if (stack[sp - 1u].type == VALUE_INTEGER) {
                    if (stack[sp - 1u].integer == INT64_MIN) { fail("NEGATE integer overflow"); goto runtime_error; }
                    stack[sp - 1u].integer = -stack[sp - 1u].integer;
                } else if (stack[sp - 1u].type == VALUE_DECIMAL) {
                    stack[sp - 1u].decimal = -stack[sp - 1u].decimal;
                } else {
                    fail("NEGATE memerlukan nilai numerik"); goto runtime_error;
                }
            }
            ++pc;
        } else if (strcmp(ins->opcode, "ADD") == 0 || strcmp(ins->opcode, "SUB") == 0 || strcmp(ins->opcode, "MUL") == 0 || strcmp(ins->opcode, "DIV") == 0 || strcmp(ins->opcode, "MOD") == 0 || strcmp(ins->opcode, "CMP_GT") == 0 || strcmp(ins->opcode, "CMP_LT") == 0 || strcmp(ins->opcode, "CMP_EQ") == 0 || strcmp(ins->opcode, "CMP_NE") == 0 || strcmp(ins->opcode, "CMP_SIMILAR") == 0 || strcmp(ins->opcode, "CMP_NEAR") == 0 || strcmp(ins->opcode, "CMP_EXACT") == 0 || strcmp(ins->opcode, "AND") == 0 || strcmp(ins->opcode, "OR") == 0) {
            if (!pop(stack, &sp, &b) || !pop(stack, &sp, &a)) { fail("stack underflow pada operasi biner"); goto runtime_error; }
            if (strcmp(ins->opcode, "CMP_EQ") == 0 || strcmp(ins->opcode, "CMP_NE") == 0) {
                int equal = value_equal(&a, &b);
                result.type = VALUE_BOOLEAN;
                result.boolean = strcmp(ins->opcode, "CMP_EQ") == 0 ? equal : !equal;
            } else if (strcmp(ins->opcode, "CMP_SIMILAR") == 0 || strcmp(ins->opcode, "CMP_NEAR") == 0 || strcmp(ins->opcode, "CMP_EXACT") == 0) {
                result.type = VALUE_BOOLEAN;
                result.boolean = (a.type == VALUE_OBJECT && b.type == VALUE_OBJECT)
                    ? object_compare(ins->opcode, a.object, b.object) : 0;
            } else if (strcmp(ins->opcode, "AND") == 0 || strcmp(ins->opcode, "OR") == 0) {
                result.type = VALUE_BOOLEAN;
                result.boolean = strcmp(ins->opcode, "AND") == 0 ? (truthy(a) && truthy(b)) : (truthy(a) || truthy(b));
            } else if (strcmp(ins->opcode, "CMP_GT") == 0 || strcmp(ins->opcode, "CMP_LT") == 0) {
                if (!value_is_numeric(a.type) || !value_is_numeric(b.type)) { fail("CMP_GT/CMP_LT memerlukan nilai numerik"); goto runtime_error; }
                result.type = VALUE_BOOLEAN;
                if (a.type == VALUE_INTEGER && b.type == VALUE_INTEGER) {
                    result.boolean = strcmp(ins->opcode, "CMP_GT") == 0 ? a.integer > b.integer : a.integer < b.integer;
                } else {
                    double left_number = value_as_double(&a);
                    double right_number = value_as_double(&b);
                    result.boolean = strcmp(ins->opcode, "CMP_GT") == 0 ? left_number > right_number : left_number < right_number;
                }
            } else if (strcmp(ins->opcode, "ADD") == 0 && (a.type == VALUE_TEXT || b.type == VALUE_TEXT)) {
                char left_buffer[64];
                char right_buffer[64];
                const char *left_text;
                const char *right_text;
                size_t left_length;
                size_t right_length;
                char *joined;
                if (!value_as_text(&a, left_buffer, sizeof(left_buffer), &left_text, &left_length) ||
                    !value_as_text(&b, right_buffer, sizeof(right_buffer), &right_text, &right_length)) {
                    fail("ADD tidak dapat mengonversi operand ke teks");
                    goto runtime_error;
                }
                if (left_length > SIZE_MAX - right_length) { fail("panjang hasil ADD overflow"); goto runtime_error; }
                joined = (char *)malloc(left_length + right_length + 1u);
                if (joined == NULL) { fail("memori konkatenasi teks habis"); goto runtime_error; }
                memcpy(joined, left_text, left_length);
                memcpy(joined + left_length, right_text, right_length);
                joined[left_length + right_length] = '\0';
                if (!keep_allocation(&p->allocations, joined)) { free(joined); fail("memori tracking teks habis"); goto runtime_error; }
                result.type = VALUE_TEXT;
                result.text = joined;
                result.text_length = left_length + right_length;
            } else {
                int64_t x, y, z = 0;
                if (!value_is_numeric(a.type) || !value_is_numeric(b.type)) { fail("operator aritmetika memerlukan nilai numerik"); goto runtime_error; }
                if (a.type == VALUE_DECIMAL || b.type == VALUE_DECIMAL) {
                    double left_number = value_as_double(&a);
                    double right_number = value_as_double(&b);
                    double decimal_result;
                    if (strcmp(ins->opcode, "ADD") == 0) decimal_result = left_number + right_number;
                    else if (strcmp(ins->opcode, "SUB") == 0) decimal_result = left_number - right_number;
                    else if (strcmp(ins->opcode, "MUL") == 0) decimal_result = left_number * right_number;
                    else if (strcmp(ins->opcode, "DIV") == 0) {
                        if (right_number == 0.0) { fail("DIV desimal dengan pembagi nol"); goto runtime_error; }
                        decimal_result = left_number / right_number;
                    } else if (strcmp(ins->opcode, "MOD") == 0) {
                        if (right_number == 0.0) { fail("MOD desimal dengan pembagi nol"); goto runtime_error; }
                        decimal_result = fmod(left_number, right_number);
                    } else {
                        fail("opcode numerik tidak dikenal"); goto runtime_error;
                    }
                    if (!isfinite(decimal_result)) { fail("hasil aritmetika desimal bukan nilai finite"); goto runtime_error; }
                    result.type = VALUE_DECIMAL;
                    result.decimal = decimal_result;
                    if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow"); goto runtime_error; }
                    ++pc;
                    continue;
                }
                x = a.integer; y = b.integer;
                if (strcmp(ins->opcode, "ADD") == 0) {
                    if ((y > 0 && x > INT64_MAX - y) || (y < 0 && x < INT64_MIN - y)) { fail("overflow ADD"); goto runtime_error; }
                    z = x + y;
                } else if (strcmp(ins->opcode, "SUB") == 0) {
                    if ((y < 0 && x > INT64_MAX + y) || (y > 0 && x < INT64_MIN + y)) { fail("overflow SUB"); goto runtime_error; }
                    z = x - y;
                } else if (strcmp(ins->opcode, "MUL") == 0) {
                    if (x > 0) {
                        if ((y > 0 && x > INT64_MAX / y) || (y < 0 && y < INT64_MIN / x)) { fail("overflow MUL"); goto runtime_error; }
                    } else if (x < 0) {
                        if ((y > 0 && x < INT64_MIN / y) || (y < 0 && x < INT64_MAX / y)) { fail("overflow MUL"); goto runtime_error; }
                    }
                    z = x * y;
                } else if (strcmp(ins->opcode, "DIV") == 0) {
                    if (y == 0 || (x == INT64_MIN && y == -1)) { fail("DIV nol/overflow"); goto runtime_error; }
                    z = x / y;
                } else if (strcmp(ins->opcode, "MOD") == 0) {
                    if (y == 0 || (x == INT64_MIN && y == -1)) { fail("MOD nol/overflow"); goto runtime_error; }
                    z = x % y;
                }
                result.type = VALUE_INTEGER;
                result.integer = z;
            }
            if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "JUMP") == 0) {
            pc = (size_t)ins->target;
        } else if (strcmp(ins->opcode, "JUMP_IF_FALSE") == 0) {
            if (!pop(stack, &sp, &a)) { fail("stack underflow pada JUMP_IF_FALSE"); goto runtime_error; }
            pc = truthy(a) ? pc + 1u : (size_t)ins->target;
        } else if (strcmp(ins->opcode, "PRINT") == 0 || strcmp(ins->opcode, "POP") == 0) {
            if (!pop(stack, &sp, &a)) { fail("stack underflow pada PRINT/POP"); goto runtime_error; }
            if (strcmp(ins->opcode, "PRINT") == 0) {
                vu_host_value argument;
                vu_host_result host_result;
                if (!to_host_value(p, &a, &argument)) { fail("PRINT menerima nilai yang belum dapat diformat runner native"); goto runtime_error; }
                if (!vu_host_call(&host_context, "io.print_line", 1u, &argument, &host_result)) { fail("Native Host Runtime gagal menerima PRINT"); goto runtime_error; }
                if (!host_result.ok) {
                    fprintf(stderr, "PRINT [%s]: %s\n", host_result.code_name, host_result.message);
                    goto runtime_error;
                }
            }
            ++pc;
        } else if (strcmp(ins->opcode, "CALL_BUILTIN") == 0) {
            if (!call_host(p, &arrays, &host_context, ins, stack, &sp, &result)) goto runtime_error;
            if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow sesudah CALL_BUILTIN"); goto runtime_error; }
            ++pc;
        } else if (strcmp(ins->opcode, "CALL_NAME") == 0) {
            size_t function_index = find_function(p, ins->operand);
            function_descriptor *fn;
            value arguments[8];
            size_t argument_count;
            size_t stack_base;
            size_t i;
            if (function_index == SIZE_MAX) { fail("CALL_NAME fungsi tidak ditemukan setelah verifikasi"); goto runtime_error; }
            fn = &p->functions[function_index];
            if (ins->immediate < 0 || (size_t)ins->immediate != fn->arity) { fail("CALL_NAME jumlah argumen tidak cocok"); goto runtime_error; }
            argument_count = fn->arity;
            if (sp < argument_count) { fail("CALL_NAME stack underflow pada argumen"); goto runtime_error; }
            if (frame_count >= VU_CFIR_MAX_CALL_DEPTH) { fail("batas kedalaman call-frame 128 terlampaui"); goto runtime_error; }
            stack_base = sp - argument_count;
            for (i = 0u; i < argument_count; ++i) arguments[i] = stack[stack_base + i];
            if (!ensure_variable_capacity(&vars, &var_capacity, var_count + argument_count)) {
                fail("variable table tidak cukup untuk parameter fungsi");
                goto runtime_error;
            }
            frames[frame_count].function_index = function_index;
            frames[frame_count].return_pc = pc + 1u;
            frames[frame_count].stack_base = stack_base;
            frames[frame_count].variable_base = var_count;
            frames[frame_count].previous_scope_base = scope_base;
            ++frame_count;
            sp = stack_base;
            scope_base = var_count;
            for (i = 0u; i < argument_count; ++i) {
                vars[var_count].name = fn->parameters[i];
                vars[var_count].data = arguments[i];
                vars[var_count].declared_type = VALUE_EMPTY;
                vars[var_count].is_constant = 0;
                ++var_count;
            }
            pc = fn->entry;
        } else if (strcmp(ins->opcode, "NOP") == 0) {
            ++pc;
        } else if (strcmp(ins->opcode, "RETURN") == 0 || strcmp(ins->opcode, "RETURN_VOID") == 0) {
            call_frame frame;
            if (frame_count == 0u) { fail("RETURN/RETURN_VOID dieksekusi tanpa call-frame"); goto runtime_error; }
            memset(&result, 0, sizeof(result));
            if (strcmp(ins->opcode, "RETURN") == 0) {
                if (!pop(stack, &sp, &result)) { fail("stack underflow pada RETURN"); goto runtime_error; }
            } else {
                result.type = VALUE_EMPTY;
            }
            frame = frames[--frame_count];
            var_count = frame.variable_base;
            scope_base = frame.previous_scope_base;
            sp = frame.stack_base;
            if (!push(stack, stack_capacity, &sp, result)) { fail("stack overflow saat memulihkan hasil RETURN"); goto runtime_error; }
            pc = frame.return_pc;
        } else if (strcmp(ins->opcode, "HALT") == 0) {
            if (frame_count != 0u) { fail("HALT dicapai saat call-frame masih aktif"); goto runtime_error; }
            fprintf(stderr, "Native CFIR Runner v5: HALT setelah %" PRIu64 " langkah; frame=%zu; arrays=%zu; elements=%zu; objects=%zu; capability=0x%02x\n", steps, frame_count, arrays.count, arrays.elements, objects.budget.count, capability_mask);
            free(stack);
            free(vars);
            return 1;
        } else {
            fail("opcode lolos preflight tetapi tidak memiliki executor");
            goto runtime_error;
        }
    }
    fail("program berhenti tanpa HALT");
runtime_error:
    free(stack);
    free(vars);
    return 0;
}

static int parse_mask(const char *text, uint32_t *mask) {
    char *end;
    unsigned long value;
    errno = 0;
    value = strtoul(text, &end, 10);
    if (errno != 0 || *text == '\0' || *end != '\0' || value > VU_CAP_ALL) return 0;
    *mask = (uint32_t)value;
    return 1;
}

static void destroy_program(program *p) {
    size_t i;
    for (i = 0u; i < p->allocations.count; ++i) free(p->allocations.items[i]);
    free(p->allocations.items);
    free(p->instructions);
    free(p->functions);
    free(p->function_slots);
    vu_json_destroy(&p->json);
    free(p->source);
    memset(p, 0, sizeof(*p));
}

int main(int argc, char **argv) {
    program p;
    uint32_t capability_mask = VU_CAP_ALL;
    int delimiter = -1;
    int i;
    int program_argc = 0;
    const char *const *program_argv = NULL;
    int ok;
    memset(&p, 0, sizeof(p));
    if (argc < 2) {
        fprintf(stderr, "Penggunaan: %s <artefak.ucfir> [--cap 0..127] [-- argumen-program...]\n", argv[0]);
        return 2;
    }
    for (i = 2; i < argc; ++i) {
        if (strcmp(argv[i], "--") == 0) { delimiter = i; break; }
        if (strcmp(argv[i], "--cap") == 0 && i + 1 < argc) {
            if (!parse_mask(argv[++i], &capability_mask)) { fail("--cap harus integer 0..127"); return 2; }
        } else {
            fprintf(stderr, "opsi tidak dikenal: %s\n", argv[i]);
            return 2;
        }
    }
    if (delimiter >= 0) {
        program_argc = argc - delimiter - 1;
        program_argv = (const char *const *)&argv[delimiter + 1];
    }
    if (!read_file(&p, argv[1]) || !verify_program(&p)) {
        destroy_program(&p);
        return 1;
    }
    if ((capability_mask & p.required_capabilities) != p.required_capabilities) {
        fprintf(stderr, "Native CFIR Runner: capability ditolak; dibutuhkan=0x%02x diberikan=0x%02x\n", p.required_capabilities, capability_mask);
        destroy_program(&p);
        return 1;
    }
    ok = execute(&p, capability_mask, program_argc, program_argv);
    destroy_program(&p);
    return ok ? 0 : 1;
}

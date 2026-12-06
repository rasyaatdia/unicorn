#define _POSIX_C_SOURCE 200809L
#include "../hostabi/hostabi.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int failures = 0;
static int checks = 0;

#define CHECK(condition, label) do { \
    ++checks; \
    if (condition) { printf("  PASS %s\n", label); } \
    else { fprintf(stderr, "  FAIL %s (line %d)\n", label, __LINE__); ++failures; } \
} while (0)

static vu_host_value text_value(const char *text) {
    vu_host_value value;
    memset(&value, 0, sizeof(value));
    value.type = VU_VALUE_TEXT;
    value.text = text;
    value.text_len = strlen(text);
    return value;
}

static vu_host_value integer_value(int64_t number) {
    vu_host_value value;
    memset(&value, 0, sizeof(value));
    value.type = VU_VALUE_INTEGER;
    value.integer = number;
    return value;
}

static int call_ok(
    const vu_host_context *context,
    const char *operation,
    size_t argument_count,
    const vu_host_value *arguments,
    vu_host_result *result
) {
    return vu_host_call(context, operation, argument_count, arguments, result) == 1 && result->ok == 1;
}

static int call_error(
    const vu_host_context *context,
    const char *operation,
    size_t argument_count,
    const vu_host_value *arguments,
    int expected_code,
    vu_host_result *result
) {
    return vu_host_call(context, operation, argument_count, arguments, result) == 1 &&
           result->ok == 0 && result->code == expected_code;
}

int main(void) {
    const char *argv[] = {"viehost-test", "alpha", "beta"};
    vu_host_context context;
    vu_host_result result;
    vu_host_value arguments[2];
    char directory[512];
    const char *temp_root = getenv("VU_TEST_TMPDIR");
    int directory_length;
    char file_path[1024];
    char complex_path[1200];
    char expected_absolute[1024];
    int64_t expected_size = 14;

    memset(&context, 0, sizeof(context));
    context.capability_mask = VU_CAP_ALL;
    context.argc = 3;
    context.argv = argv;
    context.stdin_fd = STDIN_FILENO;
    context.stdout_fd = STDOUT_FILENO;
    context.stderr_fd = STDERR_FILENO;

    CHECK(strcmp(vu_host_abi_version(), "3.0") == 0 &&
          strcmp(vu_host_result_contract(), "HostCallResult-1") == 0,
          "native adapter declares Host ABI 3.0 / HostCallResult-1");

    if (temp_root == NULL || temp_root[0] == '\0') temp_root = getenv("TMPDIR");
    if (temp_root == NULL || temp_root[0] == '\0') temp_root = ".";
    directory_length = snprintf(directory, sizeof(directory), "%s/vu-hostabi-XXXXXX", temp_root);
    if (directory_length < 0 || (size_t)directory_length >= sizeof(directory)) {
        fprintf(stderr, "  FAIL temporary directory path is too long\n");
        return 2;
    }
    CHECK(mkdtemp(directory) != NULL, "temporary directory created");
    (void)snprintf(file_path, sizeof(file_path), "%s/native.txt", directory);

    arguments[0] = text_value(file_path);
    arguments[1] = text_value("native");
    CHECK(call_ok(&context, "fs.write_text", 2, arguments, &result) &&
          result.value.type == VU_VALUE_INTEGER && result.value.integer == 1,
          "fs.write_text creates a file and returns integer success");

    arguments[1] = text_value("-runtime");
    CHECK(call_ok(&context, "fs.append_text", 2, arguments, &result) &&
          result.value.type == VU_VALUE_INTEGER && result.value.integer == 1,
          "fs.append_text appends without truncating");

    arguments[0] = text_value(file_path);
    CHECK(call_ok(&context, "fs.read_text", 1, arguments, &result) &&
          result.value.type == VU_VALUE_TEXT && strcmp(result.value.text, "native-runtime") == 0,
          "fs.read_text returns the exact file contents");

    CHECK(call_ok(&context, "fs.file_size", 1, arguments, &result) &&
          result.value.type == VU_VALUE_INTEGER && result.value.integer == expected_size,
          "fs.file_size returns byte length");

    (void)snprintf(complex_path, sizeof(complex_path), "%s/./unused/../native.txt", directory);
    (void)snprintf(expected_absolute, sizeof(expected_absolute), "%s/native.txt", directory);
    arguments[0] = text_value(complex_path);
    CHECK(call_ok(&context, "fs.absolute_path", 1, arguments, &result) &&
          result.value.type == VU_VALUE_TEXT && strcmp(result.value.text, expected_absolute) == 0,
          "fs.absolute_path normalizes dot and dot-dot components");

    CHECK(call_ok(&context, "process.arg_count", 0, NULL, &result) &&
          result.value.type == VU_VALUE_INTEGER && result.value.integer == 3,
          "process.arg_count exposes the supplied argv count");

    arguments[0] = integer_value(1);
    CHECK(call_ok(&context, "process.arg_at", 1, arguments, &result) &&
          result.value.type == VU_VALUE_TEXT && strcmp(result.value.text, "alpha") == 0,
          "process.arg_at returns the indexed process argument");

    CHECK(call_ok(&context, "time.unix_seconds", 0, NULL, &result) &&
          result.value.type == VU_VALUE_INTEGER && result.value.integer > 0,
          "time.unix_seconds returns host epoch seconds");

    arguments[0] = text_value(file_path);
    context.capability_mask = VU_CAP_CONSOLE_WRITE;
    CHECK(call_error(&context, "fs.read_text", 1, arguments, 5, &result) &&
          strcmp(result.code_name, "HOST_E_CAPABILITY") == 0 &&
          strcmp(result.capability, "fs.read") == 0,
          "fs.read is denied without the matching capability");

    CHECK(call_ok(&context, "io.print_line", 1, arguments, &result) &&
          result.value.type == VU_VALUE_TEXT && strcmp(result.value.text, file_path) == 0,
          "path text remains a valid console value when console.write is granted");

    context.capability_mask = VU_CAP_FS_READ;
    CHECK(call_error(&context, "io.print_line", 1, arguments, 5, &result) &&
          strcmp(result.capability, "console.write") == 0,
          "console.write is independently enforced");

    context.capability_mask = VU_CAP_ALL;
    CHECK(call_error(&context, "io.write", 0, NULL, 2, &result) &&
          strcmp(result.code_name, "HOST_E_ARITY") == 0,
          "incorrect argument count returns HOST_E_ARITY");

    arguments[0] = integer_value(7);
    CHECK(call_error(&context, "fs.read_text", 1, arguments, 4, &result) &&
          strcmp(result.code_name, "HOST_E_TYPE") == 0,
          "invalid path type returns HOST_E_TYPE");

    CHECK(call_error(&context, "net.open_socket", 0, NULL, 1, &result) &&
          strcmp(result.code_name, "HOST_E_OPERATION") == 0,
          "unknown operation ID returns HOST_E_OPERATION");

    arguments[0] = text_value("/path/that/does/not/exist/vu-native-hostabi");
    CHECK(call_error(&context, "fs.read_text", 1, arguments, 6, &result) &&
          strcmp(result.code_name, "HOST_E_IO") == 0,
          "filesystem failures normalize to HOST_E_IO");

    arguments[0] = text_value(file_path);
    CHECK(call_ok(&context, "fs.remove_file", 1, arguments, &result) &&
          result.value.type == VU_VALUE_INTEGER && result.value.integer == 1,
          "fs.remove_file removes the file");
    CHECK(rmdir(directory) == 0, "temporary files and directory cleaned up");

    CHECK(call_ok(&context, "io.read_text", 0, NULL, &result) &&
          result.value.type == VU_VALUE_TEXT && strcmp(result.value.text, "native-input-line") == 0,
          "io.read_text reads one line and strips CRLF terminators");

    arguments[0] = text_value("native-");
    CHECK(call_ok(&context, "io.write", 1, arguments, &result) &&
          result.value.type == VU_VALUE_TEXT && strcmp(result.value.text, "native-") == 0,
          "io.write emits text and preserves its result value");
    arguments[0] = text_value("output");
    CHECK(call_ok(&context, "io.print_line", 1, arguments, &result) &&
          result.value.type == VU_VALUE_TEXT && strcmp(result.value.text, "output") == 0,
          "io.print_line emits text plus newline and preserves its result value");
    CHECK(call_ok(&context, "io.newline", 0, NULL, &result) &&
          result.value.type == VU_VALUE_INTEGER && result.value.integer == 0,
          "io.newline writes a line break and returns zero");

    printf("NATIVE_HOST_ABI_V1_RESULT: %d/%d checks passed\n", checks - failures, checks);
    return failures == 0 ? 0 : 1;
}

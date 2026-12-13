#include <stdio.h>
#include <string.h>
#include "vie_runtime.h"
int main(void) {
  const uint8_t path[] = "target/vie-runtime-abi-smoke.txt";
  const uint8_t text[] = "ABI 世界";
  if (vie_runtime_file_write(path, sizeof(path)-1, text, sizeof(text)-1, 0) != VIE_OK) return 1;
  VieRuntimeString value = vie_runtime_file_read(path, sizeof(path)-1);
  if (value.status != VIE_OK || value.length != sizeof(text)-1 || memcmp(value.data, text, value.length)) return 2;
  vie_runtime_string_free(&value);
  if (value.data != NULL || value.length != 0) return 3;
  VieRuntimeString line = vie_runtime_read_line();
  if (line.status != VIE_OK || line.length != 4 || memcmp(line.data, "line", 4)) return 4;
  vie_runtime_string_free(&line);
  if (vie_runtime_stdout((const uint8_t *)"out", 3) != VIE_OK) return 5;
  if (vie_runtime_stderr((const uint8_t *)"err", 3) != VIE_OK) return 6;
  return 0;
}

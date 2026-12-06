GO ?= go
CC ?= cc
BUILD_DIR ?= build
UNICORN := $(BUILD_DIR)/unicorn26
NATIVE_RUNNER := $(BUILD_DIR)/vu-cfir-runner
HOSTABI_TEST := $(BUILD_DIR)/test-hostabi

.PHONY: all build test test-go test-native-hostabi build-native-runner examples fmt vet clean help

all: test build

build: $(UNICORN)

$(UNICORN): $(shell find cmd internal -type f -name '*.go') go.mod
	mkdir -p $(BUILD_DIR)
	$(GO) build -trimpath -o $(UNICORN) ./cmd/unicorn26

test: test-go test-native-hostabi

test-go:
	$(GO) test ./...

vet:
	$(GO) vet ./...

fmt:
	gofmt -w cmd internal

test-native-hostabi: $(HOSTABI_TEST)
	@tmpdir="$${TMPDIR:-/tmp}"; \
	  tmpdir="$$(cd "$$tmpdir" && pwd)"; \
	  printf 'native-input-line\n' | VU_TEST_TMPDIR="$$tmpdir" $(HOSTABI_TEST)

$(HOSTABI_TEST): native/tests/test_hostabi.c native/hostabi/hostabi.c native/hostabi/hostabi.h
	mkdir -p $(BUILD_DIR)
	$(CC) -std=c11 -O2 -Wall -Wextra -Werror -pedantic \
	  -D_POSIX_C_SOURCE=200809L \
	  native/tests/test_hostabi.c native/hostabi/hostabi.c -o $(HOSTABI_TEST)

build-native-runner: $(NATIVE_RUNNER)

$(NATIVE_RUNNER): native/cfir/runner.c native/cfir/json.c native/cfir/json.h native/hostabi/hostabi.c native/hostabi/hostabi.h
	mkdir -p $(BUILD_DIR)
	$(CC) -std=c11 -O2 -Wall -Wextra -Werror -pedantic \
	  -D_POSIX_C_SOURCE=200809L \
	  -Inative/hostabi -Inative/cfir \
	  native/cfir/runner.c native/cfir/json.c native/hostabi/hostabi.c \
	  -lm -o $(NATIVE_RUNNER)

examples: $(UNICORN)
	$(UNICORN) check contoh/halo.un
	$(UNICORN) run contoh/halo.un
	$(UNICORN) check contoh/fungsi-larik.un
	$(UNICORN) run contoh/fungsi-larik.un
	$(UNICORN) check contoh/kendali-alur.un
	$(UNICORN) run contoh/kendali-alur.un

clean:
	rm -rf $(BUILD_DIR)

help:
	@printf '%s\n' \
	  'VieUnicorn 26 — target Makefile' \
	  '  make build               bangun compiler Go bootstrap' \
	  '  make test                jalankan tes Go dan Native Host ABI' \
	  '  make test-go            jalankan go test ./...' \
	  '  make test-native-hostabi kompilasi dan jalankan tes C Host ABI' \
	  '  make build-native-runner bangun Native CFIR Runner C11' \
	  '  make examples            periksa dan jalankan contoh bahasa' \
	  '  make vet                 jalankan go vet ./...' \
	  '  make fmt                 format source Go' \
	  '  make clean               hapus artefak di build/'

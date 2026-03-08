# morex QA Suite

Black-box Go test suite for the [morex](https://github.com/serkanb/morex) pager binary.

## Requirements

- Go 1.22+
- morex binary built: `cargo build` from project root

## Layout

```
qa/
├── go.mod                  module: github.com/serkanb/morex/qa
├── harness/
│   └── harness.go          shared test helpers (binary wrapper, temp files, timing)
├── cli_test.go             CLI flag/invocation tests
├── pipe_test.go            stdin pipe tests
├── perf_test.go            startup latency tests + benchmark
└── README.md               this file
```

## Run all tests

```sh
cd qa && go test ./... -v -timeout 60s
```

## Run performance tests only

```sh
cd qa && go test -v -run TestStartup ./...
```

## Run benchmarks

```sh
cd qa && go test -bench=. -benchtime=5s ./...
```

## Override binary path

```sh
MOREX_BIN=/path/to/morex go test ./... -v
```

## Notes

morex is a TUI application that takes over the terminal. When run without a
real tty (e.g. from a pipe or CI), it will fail to set up raw terminal mode
and exit with a non-zero status. The test suite treats this as acceptable —
tests assert only that the binary does not Rust-panic, and that performance
bounds are met. Use the `-e` (exit-on-eof) flag in all test invocations to
allow morex to exit automatically when it has reached the end of its input.

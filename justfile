# List available recipes
default:
    @just --list

# Build debug (default) or release binaries (`just build`, `just build debug`, `just build release`)
build profile="debug":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{profile}}" in
        debug)   cargo build ;;
        release) cargo build --release ;;
        *)
            echo "Unknown profile '{{profile}}'. Expected 'debug' or 'release'." >&2
            exit 1
            ;;
    esac

# Build and run the GUI overlay (`just run`, `just run debug`, `just run release`)
run profile="debug":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{profile}}" in
        debug)   cargo run --bin lights-gui ;;
        release) cargo run --release --bin lights-gui ;;
        *)
            echo "Unknown profile '{{profile}}'. Expected 'debug' or 'release'." >&2
            exit 1
            ;;
    esac

# Build and run the CLI (`just cli <args>`)
cli *args:
    cargo run --bin lights -- {{args}}

# Run formatting, Clippy, and all tests
check:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

# Run all workspace tests
test:
    cargo test --workspace

# Run core benchmarks
bench:
    cargo bench -p lights-core

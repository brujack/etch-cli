# Installation

There are two ways to install etch-cli on a system: **provided binaries** (Linux x86_64 only) or **building from source**.

## Precompiled binaries

Pre-compiled binaries are included on our [GitHub repository](https://github.com/brujack/etch-cli) under our [releases](https://github.com/brujack/etch-cli/releases/). Check the file as described in [Verifying releases](https://github.com/brujack/etch-cli#verifying-releases) before you run it.

## Building from source

Building from source should be a straight forward task for anyone familiar with the Rust toolchain. It is recommended that you read through the [cargo book](https://doc.rust-lang.org/cargo/) and get familiar with it. Once you are, building is a matter of simply cloning our repository and compiling it. However, it is important to note that you may need to ensure you have the development libraries for openssl installed on your system. Check with your operating system and package manager what these packages are as they can often vary in naming between different systems.

```shell
git clone https://github.com/brujack/etch-cli.git
cd etch-cli
cargo build --release
# binary at target/release/etch
```

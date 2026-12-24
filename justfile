# Run `just` to list recipes.

[private]
default:
    @just --list

# Run the app
dev *args:
    cargo run --package vanitty -- {{args}}

# Install the tools that `just check` and `just build` need
tools:
    cargo install --locked cargo-deny
    cargo install --locked cargo-packager@0.11.8
    cargo install --locked cargo-generate-rpm@0.21.1

# Build this system's installers into target/packages
build:
    cargo xtask package

# Lint, test and check licences and the settings docs, like CI
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    cargo xtask settings-docs --check
    cargo deny check

# Format all code
format:
    cargo fmt --all

# Update the website's settings table after changing a setting
settings-docs:
    cargo xtask settings-docs

# Run the Release workflow on main: builds and publishes YY.MM.<commits this month>
release:
    gh workflow run release.yml --ref main

# Build and install the Arch package
arch:
    cd packaging/arch && makepkg -si

# Run the website locally
site:
    cd website && pnpm install && pnpm dev

# Check the formatting of the website and docs, and build the website, like CI
check-site:
    cd website && pnpm install && pnpm format:check && pnpm build

# Format the website and docs
format-site:
    cd website && pnpm install && pnpm format

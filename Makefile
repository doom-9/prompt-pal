# PromptPal 的统一命令入口。运行 make 查看说明。
# 兼容 macOS 自带的 GNU make 3.81。
NSH := "$(CURDIR)/scripts/nsh"
RUST_VERSION := $(shell awk -F '"' '/^channel/{print $$2}' rust-toolchain.toml)

CORE := ext/promptpal-core
NATIVE := ext/promptpal-native

# 签名身份：钥匙串里有名为 PromptPal Signing 的证书就用它，重新打包后系统授权仍然有效；
# 没有就用 ad-hoc 签名（-），每次打包后都要重新授权。也可以指定：make release SIGN="..."
CERTIFICATE := PromptPal Signing
SIGN ?= $(shell security find-certificate -c "$(CERTIFICATE)" >/dev/null 2>&1 && echo "$(CERTIFICATE)" || echo -)

# 正式版支持的处理器：arm64（Apple 芯片）、x86_64（Intel）或 universal（两者）。
ARCH ?= arm64

# 开发版有自己的名字、ID 和数据文件夹，不会改动正式版的数据和授权。
DEV_NAME := PromptPalDev
DEV_ID := com.promptpal.dev

.DEFAULT_GOAL := help
.PHONY: help setup app app-package release types check lint test test-core test-native test-ui need-mac need-rust

help: ## 列出可用命令
	@awk -F ':.*## ' '/^[a-z-]+:.*## /{printf "  make %-15s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: need-rust ## 下载项目自己的 NSH 和 Rust
	@$(NSH) --version
	@rustc --version

app: app-package ## 打包并打开开发版应用
	open .nsh/out/$(DEV_NAME).app

app-package: need-mac need-rust ## 只打包开发版应用，仅本机架构
	$(NSH) package --target macos --name $(DEV_NAME) --id $(DEV_ID) --sign "$(SIGN)"

release: need-mac need-rust ## 打包正式版到 dist/，默认只支持 Apple 芯片；ARCH=universal 同时支持 Intel
	scripts/package-release "$(SIGN)" "$(ARCH)"

types: need-rust ## 检查界面代码的类型
	$(NSH) check

check: lint test ## 提交前检查，等于 lint 加 test

lint: need-rust ## 检查 Rust 代码的格式和常见错误
	cd $(CORE) && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings
	cd $(NATIVE) && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings

test: test-core test-native test-ui ## 运行全部测试

test-core: need-rust ## 运行核心库测试
	cd $(CORE) && cargo test --locked

test-native: need-rust ## 运行桥接层测试：开发版与正式版的数据互不影响
	cd $(NATIVE) && cargo test --locked

test-ui: ## 运行界面测试，用替身代替 Rust 模块
	scripts/test-ui

need-mac:
	@[ "$$(uname -s)" = Darwin ] || { echo "这个命令只能在 macOS 上运行"; exit 1; }

# rustup 按 rust-toolchain.toml 自动选用版本；Homebrew 等方式装的 Rust 不认这个文件。
need-rust:
	@command -v rustc >/dev/null || { echo "缺 Rust：从 https://rustup.rs 安装 rustup"; exit 1; }
	@rustc --version | grep -qF "rustc $(RUST_VERSION) " || { \
	  echo "需要 Rust $(RUST_VERSION)，当前是：$$(rustc --version) ($$(command -v rustc))"; \
	  echo "如果上面的路径不在 .cargo/bin 下，说明用的不是 rustup：从 https://rustup.rs 安装，并让 ~/.cargo/bin 排在 PATH 前面"; \
	  exit 1; }

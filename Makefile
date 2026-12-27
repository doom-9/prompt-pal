# PromptPal 的统一命令入口。运行 make 查看说明。
# 兼容 macOS 自带的 GNU make 3.81。
NSH := "$(CURDIR)/scripts/nsh"
RUST_VERSION := $(shell awk -F '"' '/^channel/{print $$2}' rust-toolchain.toml)

CORE := ext/promptpal-core
NATIVE := ext/promptpal-native

# 签名身份，默认临时签名：每次重新打包后，macOS 都要重新授权。
# 有开发证书时可以固定下来：make app SIGN="Apple Development: ..."
SIGN ?= -

.DEFAULT_GOAL := help
.PHONY: help setup app app-package types check lint test spike spike-package spike-check spike-test need-mac need-rust

help: ## 列出可用命令
	@awk -F ':.*## ' '/^[a-z-]+:.*## /{printf "  make %-15s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: need-rust ## 下载项目自己的 NSH 和 Rust
	@$(NSH) --version
	@rustc --version

app: app-package ## 打包并打开开发版应用
	open .nsh/out/PromptPalDev.app

app-package: need-mac need-rust ## 只打包开发版应用，仅本机架构
	$(NSH) package --target macos --sign "$(SIGN)"

types: need-rust ## 检查界面代码的类型
	$(NSH) check

check: lint test ## 提交前检查，等于 lint 加 test

lint: need-rust ## 检查 Rust 代码的格式和常见错误
	cd $(CORE) && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings
	cd $(NATIVE) && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings

test: need-rust ## 运行核心库测试
	cd $(CORE) && cargo test --locked

# ---- 阶段 0：NSH 技术验证 ----

spike: spike-package ## 打包并打开验证应用
	open spike/.nsh/out/PromptPalSpike.app

spike-package: need-mac need-rust ## 只打包验证应用，仅本机架构
	cd spike && $(NSH) package --target macos --sign -

spike-check: need-rust ## 检查验证应用的类型
	cd spike && $(NSH) check

spike-test: need-rust ## 运行验证应用的测试，首次编译需要较多内存
	cd spike && $(NSH) test

need-mac:
	@[ "$$(uname -s)" = Darwin ] || { echo "这个命令只能在 macOS 上运行"; exit 1; }

# rustup 按 rust-toolchain.toml 自动选用版本；Homebrew 等方式装的 Rust 不认这个文件。
need-rust:
	@command -v rustc >/dev/null || { echo "缺 Rust：从 https://rustup.rs 安装 rustup"; exit 1; }
	@rustc --version | grep -qF "rustc $(RUST_VERSION) " || { \
	  echo "需要 Rust $(RUST_VERSION)，当前是：$$(rustc --version) ($$(command -v rustc))"; \
	  echo "如果上面的路径不在 .cargo/bin 下，说明用的不是 rustup：从 https://rustup.rs 安装，并让 ~/.cargo/bin 排在 PATH 前面"; \
	  exit 1; }

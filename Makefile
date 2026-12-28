# Build, run and install Glossarity.

PREFIX ?= /usr/local
DESTDIR ?=
# Programs listed here start with the session. For an installation in your home
# directory, use AUTOSTART_DIR=~/.config/autostart.
AUTOSTART_DIR ?= /etc/xdg/autostart
# Prefer rustup: the version packaged by the system can be too old.
CARGO ?= $(or $(wildcard $(HOME)/.cargo/bin/cargo),cargo)
ARGS ?=

BIN := target/release/glossarity
INSTALLED_BIN := $(DESTDIR)$(PREFIX)/bin/glossarity
DESKTOP_DIR := $(DESTDIR)$(PREFIX)/share/applications
ICON_ROOT := $(DESTDIR)$(PREFIX)/share/icons/hicolor
INSTALLED_DESKTOP := $(DESKTOP_DIR)/glossarity.desktop
INSTALLED_ICON := $(ICON_ROOT)/scalable/apps/glossarity.svg
INSTALLED_AUTOSTART := $(DESTDIR)$(AUTOSTART_DIR)/glossarity.desktop

.PHONY: help run build test lint fmt acceptance install uninstall refresh-caches \
	install-windows uninstall-windows

help: ## Show the available targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "}; {printf "  %-17s %s\n", $$1, $$2}'

run: ## Build and run from source (ARGS=--debug to print each lookup)
	$(CARGO) run --release --locked -- $(ARGS)

build: ## Release build
	$(CARGO) build --release --locked

test: ## Run the unit tests
	$(CARGO) test --locked

lint: ## Run clippy with warnings as errors
	$(CARGO) clippy --all-targets --locked -- -D warnings

fmt: ## Check formatting
	$(CARGO) fmt --check

acceptance: build ## Run the acceptance scripts in a private session (a few minutes)
	@for script in scripts/*-test.sh; do echo "== $$script"; "$$script" || exit 1; done

# install never builds, so `sudo make install` never runs cargo as root.
$(BIN):
	@echo "error: $(BIN) is missing. Run 'make build' first, as your normal user." >&2
	@exit 1

# A desktop Exec= line cannot hold an unquoted path with spaces; keep it simple.
ifneq ($(word 2,$(PREFIX)),)
$(error PREFIX must not contain spaces)
endif

install: $(BIN) ## Install for every user under $(PREFIX), started with the session
	install -Dm755 $(BIN) "$(INSTALLED_BIN)"
	install -d "$(DESKTOP_DIR)" "$(DESTDIR)$(AUTOSTART_DIR)"
	sed 's|@BINDIR@|$(PREFIX)/bin|' assets/glossarity.desktop.in > "$(INSTALLED_DESKTOP)"
	sed 's|@BINDIR@|$(PREFIX)/bin|' assets/glossarity-autostart.desktop.in > "$(INSTALLED_AUTOSTART)"
	chmod 644 "$(INSTALLED_DESKTOP)" "$(INSTALLED_AUTOSTART)"
	install -Dm644 assets/glossarity.svg "$(INSTALLED_ICON)"
	@$(MAKE) --no-print-directory refresh-caches

uninstall: ## Remove the files that install writes (your settings are kept)
	rm -f "$(INSTALLED_BIN)" "$(INSTALLED_DESKTOP)" "$(INSTALLED_AUTOSTART)" "$(INSTALLED_ICON)"
	@$(MAKE) --no-print-directory refresh-caches

# Windows: installs the prototype for the current user, without administrator rights.
# It adds Glossarity to the Start menu, but nothing starts by itself. The build stays
# outside the repository, which can be in a synchronised folder such as OneDrive.
# FROM is the language of the labels, TO the language of the translations.
FROM ?= ko-KR
TO ?= en-US
WINDOWS_TARGET_DIR = $(or $(CARGO_TARGET_DIR),$(USERPROFILE)/.cargo-target/glossarity)
WINDOWS_ROOT = $(or $(CARGO_INSTALL_ROOT),$(CARGO_HOME),$(USERPROFILE)/.cargo)
only_windows = $(if $(filter Windows_NT,$(OS)),,$(error this target needs Windows))

install-windows: ## Windows only: install the prototype for your user (FROM=en-US TO=fr-FR)
	$(only_windows)$(CARGO) install --locked --path prototype/windows --bin glossarity --bin glossarity-app --target-dir "$(WINDOWS_TARGET_DIR)"
	"$(WINDOWS_ROOT)/bin/glossarity" --add-shortcut --from $(FROM) --to $(TO)

uninstall-windows: ## Windows only: remove the prototype
	$(only_windows)"$(WINDOWS_ROOT)/bin/glossarity" --remove-shortcut
	$(CARGO) uninstall prototype-windows

# Optional desktop cache refresh; skipped for staged (DESTDIR) installs.
refresh-caches:
	@if [ -z "$(DESTDIR)" ]; then \
		update-desktop-database -q "$(DESKTOP_DIR)" 2>/dev/null || true; \
		gtk-update-icon-cache -q -t "$(ICON_ROOT)" 2>/dev/null || true; \
	fi

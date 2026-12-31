# WSL dev loop for magic-numpad-keys. Details in README.md.
WINBUILD := bash tools/winbuild.sh
LIVE := bash tools/live.sh

.PHONY: build test check clean status install rollback
build:
	@$(WINBUILD) build
test:
	@$(WINBUILD) test
check:
	@$(WINBUILD) check
clean:
	@for file in build/magic-numpad-keys.exe build/magic-numpad-keys-tests.exe build/SHA256SUMS; do \
		if test -f "$$file"; then rm -- "$$file" || exit 1; fi; \
	done
	@if test -d build && test -z "$$(ls -A build)"; then rmdir build; fi
# These three deal with the helper installed on this PC. status only reads.
status:
	@$(LIVE) status
install: check
	@$(LIVE) install
rollback:
	@$(LIVE) rollback

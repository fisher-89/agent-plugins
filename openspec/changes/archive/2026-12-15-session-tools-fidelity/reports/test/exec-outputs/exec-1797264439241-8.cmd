
=== packages_desktop_vite-plus (vite-plus) · files=1 ===
node "D:/Projects/_worktrees/wps-claude-plugin/session-tools-fidelity/packages/desktop/node_modules/@stryker-mutator/core/bin/stryker.js" run "D:/Projects/_worktrees/wps-claude-plugin/session-tools-fidelity/openspec/changes/session-tools-fidelity/reports/test/packages_desktop_vite-plus/mutation/mutation-stryker-seg-0.conf.json"

=== packages_desktop_src-tauri_rust (rust) · files=18 ===
cargo mutants --test-tool=nextest --workspace --in-diff D:\Projects\_worktrees\wps-claude-plugin\session-tools-fidelity\openspec\changes\session-tools-fidelity\reports\test\packages_desktop_src-tauri_rust\mutation\mutation-seg-0.patch --baseline skip --jobs 4 --timeout 300 --profile mutants --gitignore true --cargo-test-arg -j4

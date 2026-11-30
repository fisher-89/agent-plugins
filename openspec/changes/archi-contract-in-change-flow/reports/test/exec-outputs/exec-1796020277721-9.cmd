
=== packages_desktop_vite-plus (vite-plus) · files=2 ===
npx --prefix "D:/Projects/.worktrees/wps-claude-plugin/archi-contract-in-change-flow/packages/desktop" stryker run "D:/Projects/.worktrees/wps-claude-plugin/archi-contract-in-change-flow/openspec/changes/archi-contract-in-change-flow/reports/test/packages_desktop_vite-plus/mutation/mutation-stryker-seg-0.conf.json"

=== packages_desktop_src-tauri_rust (rust) · files=40 ===
cargo mutants --test-tool=nextest --workspace --in-diff D:\Projects\.worktrees\wps-claude-plugin\archi-contract-in-change-flow\openspec\changes\archi-contract-in-change-flow\reports\test\packages_desktop_src-tauri_rust\mutation\mutation-seg-0.patch --baseline skip --jobs 4 --timeout 300 --profile mutants --gitignore true --cargo-test-arg -j4

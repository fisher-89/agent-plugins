
=== packages_desktop_vite-plus (vite-plus) · files=4 ===
node "D:/Projects/.worktrees/wps-claude-plugin/archi-assets-phase-responsibility/packages/desktop/node_modules/@stryker-mutator/core/bin/stryker.js" run "D:/Projects/.worktrees/wps-claude-plugin/archi-assets-phase-responsibility/openspec/changes/archi-assets-phase-responsibility/reports/test/packages_desktop_vite-plus/mutation/mutation-stryker-seg-0.conf.json"

=== packages_desktop_src-tauri_rust (rust) · files=83 ===
cargo mutants --test-tool=nextest --workspace --in-diff D:\Projects\.worktrees\wps-claude-plugin\archi-assets-phase-responsibility\openspec\changes\archi-assets-phase-responsibility\reports\test\packages_desktop_src-tauri_rust\mutation\mutation-seg-0.patch --baseline skip --jobs 4 --timeout 300 --profile mutants --gitignore true --cargo-test-arg -j4

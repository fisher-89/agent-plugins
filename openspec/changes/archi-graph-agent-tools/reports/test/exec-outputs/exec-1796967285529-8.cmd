
=== packages_desktop_vite-plus (vite-plus) · files=1 ===
node "D:/Projects/_worktrees/wps-claude-plugin/archi-graph-agent-tools/packages/desktop/node_modules/@stryker-mutator/core/bin/stryker.js" run "D:/Projects/_worktrees/wps-claude-plugin/archi-graph-agent-tools/openspec/changes/archi-graph-agent-tools/reports/test/packages_desktop_vite-plus/mutation/mutation-stryker-seg-0.conf.json"

=== packages_desktop_src-tauri_rust (rust) · files=66 ===
cargo mutants --test-tool=nextest --workspace --in-diff D:\Projects\_worktrees\wps-claude-plugin\archi-graph-agent-tools\openspec\changes\archi-graph-agent-tools\reports\test\packages_desktop_src-tauri_rust\mutation\mutation-seg-0.patch --baseline skip --jobs 4 --timeout 300 --profile mutants --gitignore true --cargo-test-arg -j4

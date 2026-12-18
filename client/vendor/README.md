# Patched dependencies

Crates here replace their crates.io release through `[patch.crates-io]` in `client/Cargo.toml`.
Each is the published source with a small fix marked `PATCH(routune)`, and `#![allow(warnings)]` in `lib.rs`: cargo hides a registry crate's warnings but not a path dependency's. Drop the copy once a
release carries the fix.

## yrs 0.28.2

`vendor/yrs/src/undo.rs`, `UndoManager::try_process`. When an undo brings deleted items back,
yrs may squash the copies into one block. Undoing an earlier insertion inside them followed the
item to its copy and deleted from there to the end of the block, so the letters brought back
next to it were deleted as well. Whether the copies were squashed depended on the order a hash
set gave them, so the bug came and went. The fix deletes only the length of the original item.

Example: change a code block, turn it into a heading, then undo twice. Guarded by
`undo_inside_a_block_brought_back_keeps_its_letters` in `crates/editor/src/editor/tests.rs`.

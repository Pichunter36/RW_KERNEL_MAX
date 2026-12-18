import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const root=new URL('../',import.meta.url);
const read=relative=>readFileSync(new URL(relative,root),'utf8');

// Rust private inherent methods declared in a child module are inaccessible to
// other child modules (E0624), even when the impl target is the parent DocumentState.
// Keep shared helpers restricted to their shared parent with pub(super).
test('R3 RC3: shared DocumentState methods are visible to sibling modules, not public API',()=>{
 const geometry=read('src-tauri/src/editor_document/geometry.rs');
 const snapshot=read('src-tauri/src/editor_document/snapshot.rs');
 const interchange=read('src-tauri/src/editor_document/interchange.rs');
 assert.match(geometry,/\bpub\(super\)\s+fn\s+object_geometry\s*\(/);
 assert.match(snapshot,/\bpub\(super\)\s+fn\s+snap\s*\(/);
 assert.match(interchange,/\bpub\(super\)\s+fn\s+import_construction\s*\(/);
 assert.doesNotMatch(geometry,/\bpub\s+fn\s+object_geometry\s*\(/);
 assert.doesNotMatch(snapshot,/\bpub\s+fn\s+snap\s*\(/);
 assert.doesNotMatch(interchange,/\bpub\s+fn\s+import_construction\s*\(/);
});

test('R3 RC3: sibling callers rely on the explicitly shared DocumentState methods',()=>{
 const parent=read('src-tauri/src/editor_document.rs');
 const commands=read('src-tauri/src/editor_document/commands.rs');
 const snapshot=read('src-tauri/src/editor_document/snapshot.rs');
 const interchange=read('src-tauri/src/editor_document/interchange.rs');
 assert.match(parent,/\bs\.snap\(\)/);
 assert.match(commands,/\bs\.snap\(\)/);
 assert.match(commands,/\bs\.import_construction\(/);
 assert.match(snapshot,/Self::object_geometry\(/);
 assert.match(interchange,/Self::object_geometry\(/);
 assert.match(parent,/\bmod\s+geometry\s*;/);
 assert.match(parent,/\bmod\s+snapshot\s*;/);
 assert.match(parent,/\bmod\s+interchange\s*;/);
 assert.match(parent,/\bmod\s+commands\s*;/);
});

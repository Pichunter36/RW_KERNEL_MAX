import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {toolbarIcon} from '../ui/toolbar_icons.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('three neighbouring topbar window launchers have accessible SVG icons',()=>{
 const html=read('ui/index.html'),app=read('ui/app.js');
 assert.match(html,/<button[^>]*id="material-editor-open"[^>]*aria-label="Open Material Editor"[^>]*><\/button><button[^>]*id="render-settings-open"[^>]*aria-label="Open Render Settings"[^>]*><\/button><button[^>]*id="render-viewer-open"/);
 for(const id of ['material-editor','render-settings','rv-viewer'])assert.match(toolbarIcon(id),/^<svg.*stroke="currentColor".*<\/svg>$/);
 assert.notEqual(toolbarIcon('material-editor'),toolbarIcon('render-settings'));
 assert.match(app,/materialLaunchButton\.addEventListener\('click',\(\)=>openMaterialEditor\(\)\)/);
 assert.match(app,/settingsLaunchButton\.addEventListener\('click',\(\)=>openRenderSettings\(\)\)/);
 assert.match(app,/mountVisualSettingsShortcut\([^\n]+onToggle:\(\)=>openRenderSettings\(\{toggle:true\}\)/);
 assert.match(app,/function openRenderSettings\(\{toggle=false\}=\{\}\)/);
 assert.equal((app.match(/createViewportSettingsHost\(\{/g)||[]).length,1);
 assert.equal((app.match(/createMaterialWindowHost\(\{/g)||[]).length,1);
});
test('PNG reference API uses existing locked dependency; no GPU or project mutation claim',()=>{
 const manifest=read('engine/rw_material_system/Cargo.toml'),lock=read('Cargo.lock'),src=read('engine/rw_material_system/src/texture.rs'),fixture=read('engine/rw_material_system/tests/public_api.rs');
 assert.match(manifest,/png = "=0\.18\.1"/);assert.match(lock,/name = "rw_material_system"\nversion = "1\.0\.0-alpha\.1"\ndependencies = \[\n(?: "base64 0\.23\.1",\n)? "png",/);
 assert.match(src,/validate_texture_metadata\(meta\)\?/);assert.match(src,/decoder_bytes=max_working_bytes\.checked_sub/);
 assert.match(src,/decoder\.set_transformations\(Transformations::IDENTITY\)/);assert.match(src,/reader\.finish\(\)/);
 assert.match(src,/decode_png\(lease\.bytes\(\),lease\.metadata\(\),max_working_bytes\)/);
 assert.match(fixture,/fn png_decoder_linear_color_and_reference_sampling/);assert.match(fixture,/fn png_decode_pinned_lease_does_not_reopen_provider/);
 assert.match(read('scripts/prepare_windows_release.bat'),/cargo test[^\n]+--locked[^\n]+-p rw_material_system --test public_api/i);
});

/** Independent SDK consumer; no kernel, editor or native DLL. */
import {readFileSync} from 'node:fs';
import {createRendererRegistry,CAPABILITIES,assertSceneSnapshot,assertViewportState,assertOverlayBuffer} from '../protocol.mjs';
import {createRecordingMockRenderer} from '../mock_renderer.mjs';
const fixture=n=>JSON.parse(readFileSync(new URL(`../fixtures/${n}.json`,import.meta.url),'utf8'));
const renderer=createRecordingMockRenderer();
const registry=createRendererRegistry([renderer]);
const {session}=await registry.create({requiredCapabilities:[CAPABILITIES.SOLID,CAPABILITIES.GIZMO,CAPABILITIES.PRESENT]});
const viewport=await session.createViewport(assertViewportState(fixture('viewport_4k')));
await viewport.submitScene(assertSceneSnapshot(fixture('box_scene')));
await viewport.submitOverlay(assertOverlayBuffer(fixture('overlay')));
await viewport.setMode({id:'solid'});
const result=await viewport.present();
if(result.output!=='mock-no-image'||result.overlayEpoch!==1)throw Error('MOCK_PROOF_MISMATCH');
await session.dispose();
console.log('[PASS] rw.render/0.8 standalone SDK: 4K viewport, scene, overlay, mock frame');

import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createRendererRegistry,assertViewportState,assertSceneSnapshot,assertOverlayBuffer,CAPABILITIES} from '../protocol.mjs';
import {createRecordingMockRenderer} from '../mock_renderer.mjs';
const fixture=n=>JSON.parse(readFileSync(new URL(`../fixtures/${n}.json`,import.meta.url),'utf8'));
test('SDK is independently runnable with 4K Box and native-style overlay DTOs',async()=>{
 const provider=createRecordingMockRenderer();
 const reg=createRendererRegistry([provider]);
 const {session}=await reg.create({requiredCapabilities:[CAPABILITIES.SOLID,CAPABILITIES.PRESENT]});
 const viewport=await session.createViewport(assertViewportState(fixture('viewport_4k')));
 await viewport.submitScene(assertSceneSnapshot(fixture('box_scene')));
 await viewport.submitOverlay(assertOverlayBuffer(fixture('overlay')));
 assert.equal((await viewport.present()).output,'mock-no-image');
 await session.dispose();
});
test('SDK rejects unsupported capability independently of the client',async()=>{
 const reg=createRendererRegistry([createRecordingMockRenderer({capabilities:[CAPABILITIES.SOLID]})]);
 await assert.rejects(()=>reg.create({requiredCapabilities:[CAPABILITIES.WIRE]}),/RW_RENDER_CAPABILITY_UNAVAILABLE/);
});

test('S179 authored UV version, explicit presence and numeric boundaries',()=>{
 const value=fixture('authored_uv_scene');
 assert.equal(assertSceneSnapshot(value).meshes[0].authoredUv.cornerUv.length,12);
 const bad=(mutate)=>{const scene=structuredClone(value);mutate(scene);assert.throws(()=>assertSceneSnapshot(scene),/RW_RENDER_/);};
 bad(v=>v.contract='rw.render/0.8');bad(v=>delete v.meshes[0].authoredUv);
 bad(v=>v.meshes[0].authoredUv=null);bad(v=>v.meshes[0].authoredUv.cornerUv.pop());
 bad(v=>v.meshes[0].authoredUv.cornerUv[0]=1e100);bad(v=>v.meshes[0].authoredUv.referenceMm=1e-100);
 bad(v=>v.meshes[0].authoredUv.units='OTHER');bad(v=>v.meshes[0].authoredUv.extra=true);
 bad(v=>v.instances=[]);assertSceneSnapshot(fixture('box_scene'));
});
test('S179 legacy mock cannot silently accept authored UV execution',async()=>{
 const session=await createRecordingMockRenderer().createSession();
 const viewport=await session.createViewport(fixture('viewport_4k'));
 await assert.rejects(()=>viewport.submitScene(fixture('authored_uv_scene')),/RW_RENDER_AUTHORED_UV_EXECUTION_PENDING/);
 await session.dispose();
});

test('S184 authored frame variant validates independently and never silently executes',async()=>{
 const v=fixture('authored_frame_scene');assertSceneSnapshot(v);
 const bad=mutate=>{const c=structuredClone(v);mutate(c);assert.throws(()=>assertSceneSnapshot(c),/RW_RENDER_/);};
 bad(c=>c.contract='rw.render/0.8+authored-uv/1');bad(c=>delete c.meshes[0].authoredUv);
 bad(c=>c.meshes[0].authoredFrames=null);bad(c=>c.meshes[0].authoredFrames.cornerNormals.pop());
 bad(c=>c.meshes[0].authoredFrames.cornerTangents[3]=-1);bad(c=>c.meshes[0].authoredFrames.cornerNormals[2]=0);
 bad(c=>c.meshes[0].authoredFrames.cornerTangents[2]=1);bad(c=>c.meshes[0].authoredFrames.extra=1);
 const session=await createRecordingMockRenderer().createSession();const viewport=await session.createViewport(fixture('viewport_4k'));
 await assert.rejects(()=>viewport.submitScene(v),/EXECUTION_PENDING/);
});

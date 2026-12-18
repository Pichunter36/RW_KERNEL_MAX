import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createWorkspaceTexturePicker} from '../ui/material_editor/components/workspace_texture_picker.js';
// Minimal DOM event harness; the browser smoke is an additional manual test.
class Node {
 constructor(tag){this.tagName=tag;this.children=[];this.handlers={};this.attributes={};this.disabled=false;this.className='';this.classList={add:(v)=>{this.className+=' '+v},toggle:()=>{}};this.textContent='';}
 append(...n){this.children.push(...n)} replaceChildren(...n){this.children=n} setAttribute(k,v){this.attributes[k]=v}
 addEventListener(k,f){(this.handlers[k]??=[]).push(f)} fire(k){if(this.disabled)return;for(const f of this.handlers[k]??[])f({preventDefault(){}})}
 querySelector(q){return find(this,n=>n.className?.split(' ').includes(q.slice(1)))}
}
function find(n,p){if(p(n))return n;for(const c of n.children??[]){const result=find(c,p);if(result)return result;}}
const asset={id:'asset',descriptor:{colorEncoding:'srgb',channels:3,width:16,height:16},dataBase64:'AA=='};
function setup(opts={}){const calls=[];let current=true,mounted=true;const p=createWorkspaceTexturePicker({input:'base_color',guard:()=>()=>current,isMounted:()=>mounted,report:()=>{},sceneAssets:[asset],onAssignScene:(a,ch)=>calls.push([a,ch]),onAssignWorkspace:(a,ch)=>calls.push([a,ch]),onImport:()=>{},onClose:()=>{},...opts});return {p,calls,stale(){current=false},unmount(){mounted=false}};}
const button=(root,txt)=>find(root,n=>n.tagName==='button'&&n.textContent===txt);
const tile=p=>p.element.querySelector('.mp-picker-tile');
async function withDom(f){const prev=globalThis.document;globalThis.document={createElement:t=>new Node(t)};try{await f()}finally{globalThis.document=prev;}}
test('TA.2c scene double click uses same assign action once, single click only selects',()=>withDom(()=>{const {p,calls}=setup();try{const b=tile(p);b.fire('click');assert.equal(calls.length,0);b.fire('click');b.fire('dblclick');b.fire('dblclick');button(p.element,'ASSIGN MAP').fire('click');assert.deepEqual(calls,[[asset,'rgb']]);}finally{p.dispose()}}));
test('TA.2c stale or disposed picker rejects double click',()=>withDom(()=>{for(const kind of ['stale','unmount','disposed']){const c=setup();const b=tile(c.p);b.fire('click');if(kind==='disposed')c.p.dispose();else c[kind]();b.fire('dblclick');assert.equal(c.calls.length,0);c.p.dispose()}}));
test('TA.2c project double click uses exact reference and allows 4K but enforces source admission',()=>withDom(async()=>{for(const [width,length,allowed] of [[128,100,true],[2048,100,true],[4096,100,true],[4096,80*1024*1024+1,false]]){const key='a'.repeat(64),o={id:'baseColor',semantic:'baseColor',encoding:'srgb8.rgb',sha256:'b'.repeat(64),length};let pending;
 const c=setup({invoke:async(n)=>{if(n==='rw_pt_workspace_catalog')return {offset:0,total:1,next:null,errors:[],rows:[{key,name:'Checker',recipeId:'checker',width,height:width,tileSizeMm:[100,100],outputs:[o]}]};if(n==='rw_pt_production_open')return new Promise(r=>{pending=r});return null;}});
 try{await new Promise(r=>setImmediate(r));const b=tile(c.p);assert(b);b.fire('click');b.fire('click');b.fire('dblclick');assert.deepEqual(c.calls,allowed?[[{bundleKey:key,output:'baseColor'},'rgb']]:[]);if(!allowed)assert(button(c.p.element,'ASSIGN MAP').disabled);}finally{c.p.dispose();pending?.(null);await new Promise(r=>setImmediate(r));}}
}));

test('T3.1 internal Library picker uses the same exact workspace assignment, with server-side Library scope',()=>withDom(async()=>{
 const key='c'.repeat(64),libraryId='library_'+'d'.repeat(64),folderId='folder_'+'e'.repeat(64),o={id:'baseColor',semantic:'baseColor',encoding:'srgb8.rgb',sha256:'b'.repeat(64),length:100};
 const scopes=[];let pending;
 const c=setup({invoke:async(n,args)=>{if(n==='rw_pt_workspace_catalog'){scopes.push(args.scope);const library=args.scope==='LIBRARY',catalog={schema:'rw.kernel.textureLibrary/1',folders:{[folderId]:{name:'Metals',parent:null}},entries:{[key]:{folder:folderId,libraryId,published:true}}};return {offset:0,total:library?1:0,next:null,errors:[],catalog,catalogHash:'sha256:'+'f'.repeat(64),rows:library?[{key,name:'Steel',recipeId:'checker',width:128,height:128,tileSizeMm:[100,100],outputs:[o],libraryId,libraryPublished:true,folderId}]:[]};}if(n==='rw_pt_production_open')return new Promise(r=>{pending=r});return null;}});
 try{await new Promise(r=>setImmediate(r));button(c.p.element,'LIBRARY').fire('click');await new Promise(r=>setImmediate(r));assert.deepEqual(scopes,['SCENE','LIBRARY']);const b=tile(c.p);assert(b);b.fire('click');b.fire('dblclick');assert.deepEqual(c.calls,[[{bundleKey:key,output:o.id},'rgb']]);}finally{c.p.dispose();pending?.(null);await new Promise(r=>setImmediate(r));}
}));

test('T3.1 catalog receipts distinguish active and retained revisions of one stable Library ID',async()=>{
 const {parseWorkspaceCatalog}=await import('../ui/material_editor/workspace_textures.js');const a='a'.repeat(64),b='b'.repeat(64),id='library_'+'c'.repeat(64),o={id:'image',semantic:'importColor',encoding:'png8.c3',sha256:'d'.repeat(64),length:100};
 const catalog={schema:'rw.kernel.textureLibrary/1',folders:{},entries:{[a]:{folder:null,libraryId:id,published:false,revision:1,libraryName:'Steel'},[b]:{folder:null,libraryId:id,published:true,revision:2,libraryName:'Steel'}}};
 const row=(key,published,revision)=>({key,name:'Steel',recipeId:'imported',width:128,height:128,tileSizeMm:[100,100],outputs:[o],libraryId:id,libraryPublished:published,folderId:null,libraryRevision:revision,libraryActiveKey:b});
 const page={offset:0,total:2,next:null,errors:[],catalog,catalogHash:'sha256:'+'f'.repeat(64),rows:[row(a,false,1),row(b,true,2)]};assert.equal(parseWorkspaceCatalog(page,0),page);
 for(const mutate of [p=>p.catalog.entries[a].published=true,p=>p.catalog.entries[b].revision=1,p=>p.rows[0].libraryActiveKey=a]){const bad=structuredClone(page);mutate(bad);assert.throws(()=>parseWorkspaceCatalog(bad,0),/RW_TX_LIBRARY_RECEIPT_INVALID/);}
});

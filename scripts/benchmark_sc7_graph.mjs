/** Portable pure-JS comparison of RC297 full wire geometry vs RC298 indexed dirty updates.
 * Does not simulate DOM, WebView2, native texture evaluation, GPU or RT. */
import {performance} from 'node:perf_hooks';
import {readFileSync} from 'node:fs';
import {indexGraph,affectedWires} from '../ui/texture_graph/graph_layout.js';
import {bezierForPorts} from '../ui/construction_geometry.js';
import {newDraft,addNode,addOutput,findNode,findOutput,outputPortType,posOf} from '../ui/texture_graph/model.js';
import {nodeSignature} from '../ui/texture_graph/composite_interface.js';
const reg=new Map(JSON.parse(readFileSync(new URL('../engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json',import.meta.url))).operators.map(o=>[o.id,o]));
function fixture(n){const d=newDraft('graph_'+'a'.repeat(32));for(let i=0;i<n;i++){const id='node'+i;addNode(d,reg.get(i===0?'field.constant.float@1':'filter.levels@1'),[i%10*220,Math.floor(i/10)*110],id);if(i)d.recipe.nodes[i].inputs.source={node:'node'+(i-1),port:'out'};}addOutput(d,[2200,0],'output','data');d.recipe.outputs[0].source={node:'node'+(n-1),port:'out'};return d;}
let sink=0;function run(fn){for(let i=0;i<80;i++)fn(i);const ts=[];for(let i=0;i<400;i++){const t=performance.now();sink+=fn(i);ts.push(performance.now()-t);}ts.sort((a,b)=>a-b);return {p50Ms:+ts[199].toFixed(4),p95Ms:+ts[379].toFixed(4)};}
const rows=[];for(const n of [10,50,100,256]){const d=fixture(n),selected='node'+Math.floor(n/2),index=indexGraph(d,node=>nodeSignature(d,reg,node),o=>outputPortType(d,o));let selectedPos=posOf(d,selected);const pos=(id,i)=>id===selected?[selectedPos[0]+i%80,selectedPos[1]+i%43]:posOf(d,id);function oldPoint(id,port,out,i){const a=pos(id,i),sig=nodeSignature(d,reg,findNode(d,id)),ports=out?sig?.outputs??[]:findOutput(d,id)?[{id:'source',type:outputPortType(d,findOutput(d,id))}]:sig?.inputs.filter(p=>p.type.startsWith('F.')||['S.shape2','S.instances2'].includes(p.type))??[];return {x:a[0]+(out?164:0),y:a[1]+25+20*(Math.max(0,ports.findIndex(p=>p.id===port))+.5)};}
function old(i){let size=0;for(const node of d.recipe.nodes)for(const [p,v] of Object.entries(node.inputs))if(v.node&&findNode(d,v.node))size+=bezierForPorts(oldPoint(v.node,v.port,true,i),oldPoint(node.id,p,false,i)).length;for(const o of d.recipe.outputs)if(o.source&&findNode(d,o.source.node))size+=bezierForPorts(oldPoint(o.source.node,o.source.port,true,i),oldPoint(o.id,'source',false,i)).length;return size;}
function newPoint(id,port,out,i){const a=id===selected?[selectedPos[0]+i%80,selectedPos[1]+i%43]:index.nodes.get(id).node.op?d.recipe.presentation.nodePositions[id]:d.outputPositions[id],item=index.nodes.get(id),j=(out?item.outRows:item.inRows).get(port)??0;return{x:a[0]+(out?164:0),y:a[1]+25+20*(j+.5)};}
function next(i){let size=0;for(const k of affectedWires(index,[selected])){const e=index.edges.get(k);size+=bezierForPorts(newPoint(e.source.node,e.source.port,true,i),newPoint(e.target,e.port,false,i)).length;}return size;}
rows.push({nodes:n,wires:index.edges.size,dirtyWires:affectedWires(index,[selected]).size,old:run(old),indexed:run(next)});}
console.log(JSON.stringify({scope:'pure JS wire geometry only; index built before drag; 80 warmup + 400 samples per case',node:process.version,platform:process.platform,rows,checksum:sink},null,2));

import {PRIMITIVE_ICON_BY_OPERATION} from './primitive_registry.generated.js';
import {toolbarIcon} from './toolbar_icons.js';
// Compact registry-driven ADD menu; no search input, no independent node ownership.
// RMB: root categories -> hover subcategories -> leaf. Toolbar: only requested category.
const ORDER=['Input','Primitive','Source','Generator','Modifier','Operations','Assembly','Outputs','Utility'];
const escapeHtml=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
export const categoryRank=name=>{const i=ORDER.indexOf(name);return i<0?ORDER.length:i};
export function groupOperations(catalog){
 const grouped=new Map();for(const op of catalog?.operations||[]){
  if(op.available===false||op.category==='Outputs'||op.operationId==='rw.operation.object.geometry')continue;
  const key=op.category||'Utility';if(!grouped.has(key))grouped.set(key,[]);grouped.get(key).push(op);
 }
 return [...grouped].sort(([a],[b])=>categoryRank(a)-categoryRank(b)||a.localeCompare(b))
   .map(([name,ops])=>[name,ops.sort((a,b)=>a.label.localeCompare(b.label))]);
}
export function menuBranch(items,depth=0){
 // Path is metadata supplied by an Operation Provider, not inferred from operationId.
 const list=[];const groups=new Map();
 for(const op of items){const path=Array.isArray(op.menuPath)?op.menuPath.filter(x=>typeof x==='string'&&x.trim()):[];
  if(depth>=path.length){list.push({kind:'operation',label:op.label,operation:op});continue}
  const key=path[depth];if(!groups.has(key))groups.set(key,[]);groups.get(key).push(op);
 }
 return [...groups].sort(([a],[b])=>a.localeCompare(b)).map(([label,children])=>({kind:'group',label,children:menuBranch(children,depth+1)}))
  .concat(list.sort((a,b)=>a.label.localeCompare(b.label)));
}
const opIcon=op=>toolbarIcon(PRIMITIVE_ICON_BY_OPERATION[op.operationId]||'insert');
export function createConstructionAddMenu(root,{select}={}){
 const panel=document.createElement('div');panel.className='rw-node-add-menu hidden';panel.setAttribute('role','menu');panel.setAttribute('aria-label','Add Construction node');
 root.append(panel);let catalog={operations:[]},position=[220,110],open=false,levels=[];
 const groups=()=>groupOperations(catalog);
 const close=()=>{open=false;levels=[];panel.replaceChildren();panel.classList.add('hidden')};
 function clip(x,y,width,height){
  const w=Math.max(240,root.clientWidth||720),h=Math.max(180,root.clientHeight||300);
  return [Math.max(2,Math.min(x,w-width-3)),Math.max(2,Math.min(y,h-height-3))];
 }
 function eraseAfter(level){for(let i=levels.length-1;i>level;i--){levels[i]?.remove();levels.pop()}}
 function layer(rows,atX,atY,depth=0){
  eraseAfter(depth-1);
  const wrap=document.createElement('div');wrap.className='rw-add-level';wrap.dataset.level=String(depth);
  const viewportHeight=Math.max(128,Math.min(280,(root.clientHeight||300)-12));
  wrap.style.maxHeight=viewportHeight+'px';panel.append(wrap);levels.push(wrap);
  for(const item of rows){const btn=document.createElement('button');btn.type='button';btn.className='rw-add-row';
   if(item.kind==='operation'){btn.title=item.operation.operationId;
    btn.innerHTML=`${opIcon(item.operation)}<span>${escapeHtml(item.label)}</span>`;
    btn.addEventListener('click',()=>{const at=position,op=item.operation.operationId;close();select?.(op,at)});
    btn.addEventListener('pointerenter',()=>eraseAfter(depth));
   }else{btn.classList.add('rw-add-group');btn.innerHTML=`<span>${escapeHtml(item.label)}</span><svg viewBox="0 0 12 12" aria-hidden="true"><path d="m4 2 4 4-4 4"/></svg>`;
    const reveal=()=>{if(btn.dataset.active==='yes'&&levels[depth+1])return;
      for(const child of wrap.children)child.dataset.active='no';btn.dataset.active='yes';
      const parentRect=btn.getBoundingClientRect(),hostRect=root.getBoundingClientRect();
      const wantX=parentRect.right-hostRect.left+2,subW=178;
      const x=wantX+subW>root.clientWidth?parentRect.left-hostRect.left-subW-2:wantX;
      layer(item.children,x,parentRect.top-hostRect.top,depth+1);
    };
    btn.addEventListener('pointerenter',reveal);btn.addEventListener('focus',reveal);
   }
   wrap.append(btn);
  }
  if(!rows.length){const empty=document.createElement('div');empty.className='rw-add-empty';empty.textContent='No modules available';wrap.append(empty)}
  const width=depth===0?156:178;
  const [x,y]=clip(atX,atY,width,Math.min(viewportHeight,rows.length*25+8));
  wrap.style.left=x+'px';wrap.style.top=y+'px';return wrap;
 }
 function show({x=0,y=0,catalog:next,position:nextPosition,initialCategory=null}={}){
  catalog=next||catalog;position=nextPosition||position;close();open=true;panel.classList.remove('hidden');
  if(initialCategory){const category=groups().find(([name])=>name===initialCategory);layer(menuBranch(category?.[1]||[]),x,y,0)}
  else{layer(groups().map(([name,items])=>({kind:'group',label:name,children:menuBranch(items)})),x,y,0)}
 }
 root.addEventListener('pointerdown',e=>{if(open&&!panel.contains(e.target)&&!e.target.closest('.construction-node-category'))close()});
 panel.addEventListener('pointerdown',e=>e.stopPropagation());
 panel.addEventListener('contextmenu',e=>e.preventDefault());
 root.addEventListener('keydown',e=>{if(open&&e.key==='Escape'){e.preventDefault();e.stopPropagation();close()}});
 return {show,close,isOpen:()=>open,groupOperations:groups};
}

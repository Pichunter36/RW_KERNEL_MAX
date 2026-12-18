// Native editor context menu: create actions are populated from type descriptors,
// never from a hardcoded list of mesh types. Non-mesh providers can use the same menu.
export function createContextMenu(host,onCommand,getTypes=()=>[],getObjectActions=()=>[]){
 const panel=document.createElement('div');
 panel.className='rw-context-menu hidden';panel.setAttribute('role','menu');host.appendChild(panel);
 const close=()=>panel.classList.add('hidden');
 const open=(x,y,objectId)=>{
  panel.replaceChildren();
  const items=objectId
   ? [['object.duplicate','Duplicate','D',null],['object.delete','Delete','Del',null],['object.toggle_visibility','Toggle visibility','',null],['object.set_parent','Unparent','',null],...getObjectActions(objectId)]
   : getTypes().map(type=>['object.create','Create '+type.label,'',type.typeId]);
  for(const [command,label,shortcut,typeId] of items){
   const b=document.createElement('button');b.className='rw-context-item';b.type='button';
   const name=document.createElement('span');name.textContent=label;
   const hint=document.createElement('small');hint.textContent=shortcut;
   b.append(name,hint);
   b.addEventListener('click',()=>{close();onCommand(command,objectId,typeId)});
   panel.appendChild(b);
  }
  panel.classList.remove('hidden');
  panel.style.left=Math.max(4,Math.min(x,host.clientWidth-185))+'px';
  panel.style.top=Math.max(4,Math.min(y,host.clientHeight-items.length*30-12))+'px';
 };
 document.addEventListener('pointerdown',e=>{if(!panel.contains(e.target))close()},true);
 document.addEventListener('keydown',e=>{if(e.key==='Escape')close()});
 return {open,close};
}

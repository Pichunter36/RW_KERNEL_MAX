// Persistent multi-selection model. Primary selection is the last selected UID.
export function createSelectionManager(onChange){
 let ids=[];
 const publish=()=>onChange([...ids],ids.at(-1)||null);
 return {get ids(){return [...ids]},get primary(){return ids.at(-1)||null},
 sync(snapshot){const valid=new Set(snapshot.objects.map(o=>o.id));const next=(snapshot.selectedIds|| (snapshot.selected?[snapshot.selected]:[])).filter(id=>valid.has(id));ids=[...new Set(next)];publish();},
 replace(next){ids=[...new Set(next)];publish()},
 select(id,mode='replace'){if(mode==='replace')ids=id?[id]:[];else if(mode==='add'){if(id&&!ids.includes(id))ids.push(id)}else if(mode==='toggle'){ids=ids.includes(id)?ids.filter(v=>v!==id):[...ids,id]}else if(mode==='remove')ids=ids.filter(v=>v!==id);publish()}
 };
}

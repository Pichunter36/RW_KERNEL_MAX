/** Owns active workspace identity and exactly one running lifecycle.
 * DOM, persistence and material commands belong to callers. */
export function createWorkspaceRegistry(entries,{initial='parameters',onActivate=()=>{}}={}){
 const definitions=new Map(entries.map(entry=>[entry.id,entry]));
 if(definitions.size!==entries.length||!definitions.has(initial))throw Error('WORKSPACE_REGISTRY_INVALID');
 const instances=new Map();let active=initial,visible=false,running=null,disposed=false;
 function instance(id){if(!instances.has(id))instances.set(id,definitions.get(id).create());return instances.get(id);}
 function stop(){if(running===null)return;const id=running;running=null;instances.get(id).suspend?.();}
 function start(){if(!visible||disposed||running!==null)return;const view=instance(active);running=active;view.resume?.();}
 function activate(id){if(disposed||!definitions.has(id))return false;if(id===active)return true;
  const view=instance(id);stop();active=id;onActivate(id,view);start();return true;}
 onActivate(active,instance(active));
 return {activate,get active(){return active;},isRunning:id=>running===id,
  show(){if(disposed||visible)return;visible=true;start();},hide(){visible=false;stop();},
  dispose(){if(disposed)return;disposed=true;visible=false;stop();for(const view of instances.values())view.dispose?.();instances.clear();}
 };
}

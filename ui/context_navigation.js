// Universal editor descent model. Each UI surface has its own adapter; the stack
// knows only level type + payload, and Esc always pops exactly one level.
export function createContextNavigation({onChange}={}){
 const frames=[{kind:'scene',id:null}];
 const notify=()=>onChange?.(current(),frames.slice());
 const current=()=>frames.at(-1);
 return {current,depth:()=>frames.length-1,frames:()=>frames.slice(),enter(frame){if(!frame?.kind)throw Error('NAVIGATION_KIND_REQUIRED');frames.push({...frame});notify();return current()},back(){if(frames.length<2)return false;frames.pop();notify();return true},reset(){frames.splice(1);notify()}};
}

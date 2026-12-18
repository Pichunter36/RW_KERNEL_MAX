// Pure document-to-editor projection: editor never owns a second durable profile.
import {isProfile2DContract} from './profile2d_model.js';

export function profileSnapshotFromScene(scene,objectId,nodeId){
 const object=scene?.objects?.find(o=>o.id===objectId);
 const node=object?.construction?.nodes?.find(n=>n.id===nodeId);
 const profile=node?.parameters?.profile2d;
 if(!profile||!isProfile2DContract(profile.contract))return null;
 return {object,node,profile};
}

export function pruneProfileSelection(selection,profile){
 const valid=new Set(profile.elements.flatMap(l=>l.points.map(p=>l.loopUid+':'+p.pointUid)));
 return new Set([...selection].filter(key=>valid.has(key)));
}

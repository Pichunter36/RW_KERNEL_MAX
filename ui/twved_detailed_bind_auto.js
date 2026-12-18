// RW_TW-VED TW3 — one typed Auto Bind engine shared with the compact picker.
// A detailed candidate is only a proposed authoring edit; it never writes a document.
import {suggestAutoBindings} from './twved_autobind.js';
import {evaluateExpression} from './typed_expression.js';

export function detailedAutoCandidates(profile,targets,symbol,inputs,{limit=4}={}){
 if(!Array.isArray(targets)||targets.length!==1)throw Error('TWVED_DETAILED_AUTO_SINGLE_TARGET_REQUIRED');
 const {loopUid,pointUid,axis}=targets[0]||{};
 if(axis!=='u'&&axis!=='v')throw Error('TWVED_DETAILED_AUTO_AXIS_INVALID');
 const point=(profile?.elements||[]).find(l=>l?.loopUid===loopUid)?.points?.find(p=>p.pointUid===pointUid);
 if(!point)throw Error('TWVED_DETAILED_AUTO_TARGET_MISSING');
 if(!symbol?.connected||symbol.type!=='length'||!symbol.portUid)throw Error('TWVED_SOURCE_LENGTH_REQUIRED');
 const value=inputs?.[symbol.portUid];
 if(value?.type!=='length'||!Number.isFinite(value.value)||Math.abs(value.value-Number(symbol.value))>1e-10)
  throw Error('TWVED_SOURCE_SNAPSHOT_MISMATCH');
 const actual=typeof point[axis]==='number'?{type:'length',value:point[axis]}:evaluateExpression(point[axis],inputs);
 if(actual.type!=='length'||!Number.isFinite(actual.value))throw Error('TWVED_DETAILED_AUTO_COORDINATE_INVALID');
 return {coordinateMM:actual.value,candidates:suggestAutoBindings(actual.value,symbol,{limit})};
}

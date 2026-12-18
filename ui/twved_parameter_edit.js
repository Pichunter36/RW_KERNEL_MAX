// RW_TW-VED TW1 — preview/validation adapter only. Never owns parameter state.
// Canonical changes still go through graph.set_parameter -> RW_KERNEL -> scene sync.
import {validateParameter} from './graph_parameters.js';
import {resolveProfile2D} from './profile2d_model.js';

export function planProfileParameterEdit(symbol,rawValue,profile,inputs){
 if(!symbol?.connected||!symbol.parameterUid||!symbol.portUid)throw Error('TWVED_PARAMETER_NOT_CONNECTED');
 if(symbol.editable!==true)throw Error('TWVED_PARAMETER_READ_ONLY');
 if(!['length','scalar','integer','angle'].includes(symbol.type))throw Error('TWVED_PARAMETER_TYPE_UNSUPPORTED');
 const raw=String(rawValue??'').trim();
 if(!raw)throw Error('TWVED_PARAMETER_VALUE_REQUIRED');
 const value=Number(raw);
 validateParameter({valueType:symbol.type,min:symbol.min,max:symbol.max},value);
 const nextInputs={...inputs,[symbol.portUid]:{type:symbol.type,value}};
 // Prevent committing inputs that would immediately invalidate the current profile.
 // This is a read-only preview; the native Document Command is still authoritative.
 resolveProfile2D(profile,nextInputs);
 return {parameterUid:symbol.parameterUid,value,previewInputs:nextInputs};
}

/** Public Material Editor facade. All workspaces edit one shared material model. */
import {createEditorRuntime} from './material_editor/editor_runtime.js';
export function createMaterialEditor(store,options={}){return createEditorRuntime(store,options);}

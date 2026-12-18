/** Material palette presentation registry 1.0. No native execution or document authority.
 * V.*, B.*, C.* and F.* are authoring type families/proposals, not PortType wire values.
 * Only active command entries may dispatch. Internal/planned entries are reference only.
 * Shared Generator glyphs are referenced, never copied. */
import {COMPOSITION_OPERATORS,createOperation,operationPorts,materialAuthoring,materialControlAuthoring,materialControlPorts} from '../../material_composition.js';
import {PCS_CONTROL_AUTHORING} from '../../artist_semantic_rules.generated.js';
import {GENERATOR_OPERATOR_GLYPHS,operatorIcon,UNIFORM_MATH_NAMES,uniformMathVariantLabel} from '../../texture_graph/operator_presentation.js';
export const MATERIAL_NODE_REGISTRY_VERSION='3.2';
export const MATERIAL_NODE_CATEGORIES=Object.freeze(['Values','Materials','Sources','Material Composition','Masks','Color','Math','Normal / Height','Coordinates / Mapping','Geometry Context','Vector Math','Channels / Conversion','Filters / Adjustments','Surface Effects','Modules','Outputs']);
const entries=[
 {
  "id": "action.material@1",
  "name": "Create Material",
  "category": "Sources",
  "description": "Create an unassigned uniform Scene Material.",
  "inputs": [],
  "outputs": [],
  "icon": "action.material",
  "availability": "active",
  "nativeRef": null,
  "aliases": [
   "new material"
  ],
  "parameters": [],
  "action": "createMaterial",
  "block": "M",
  "glyph": "<path d=\"M12 2L21 7V17L12 22L3 17V7Z M3 7L12 12L21 7 M12 12V22 M8 7H16 M12 3V11\"/>"
 },
 {
  "id": "action.generator@1",
  "name": "Add Generator",
  "category": "Sources",
  "description": "Open the existing Generator Library in Add mode.",
  "inputs": [],
  "outputs": [],
  "icon": "action.generator",
  "availability": "active",
  "nativeRef": null,
  "aliases": [],
  "parameters": [],
  "action": "addGenerator",
  "block": "M",
  "glyph": "<rect x=\"2\" y=\"3\" width=\"20\" height=\"18\"/><path d=\"M3 15Q7 3 12 12T21 9 M17 15V21 M14 18H20\"/>"
 },
 {
  "id": "action.texture@1",
  "name": "Import Texture",
  "category": "Sources",
  "description": "Open the existing texture import workspace.",
  "inputs": [],
  "outputs": [],
  "icon": "action.texture",
  "availability": "active",
  "nativeRef": null,
  "aliases": [],
  "parameters": [],
  "action": "importTexture",
  "block": "M",
  "glyph": "<rect x=\"2\" y=\"4\" width=\"15\" height=\"16\"/><path d=\"M3 17L8 11L13 16L16 13 M20 3V11 M16 7H24\"/>"
 },
 {
  "id": "material.blend@1",
  "name": "Material Blend",
  "category": "Composition",
  "description": "Blend shared properties and retain one-sided properties in two sparse bundles with an explicit mask; emits a bundle, never creates a scene material.",
  "inputs": [
   {
    "id": "base",
    "type": "B.material"
   },
   {
    "id": "top",
    "type": "B.material"
   },
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "material",
    "type": "B.material"
   }
  ],
  "icon": "material.blend",
  "availability": "internal",
  "nativeRef": "Expr::Blend",
  "aliases": [
   "mix",
   "lerp"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"2\" y=\"2\" width=\"7\" height=\"6\"/><rect x=\"15\" y=\"2\" width=\"7\" height=\"6\"/><path d=\"M5.5 8V11L12 15L18.5 11V8 M12 10V15\"/><rect x=\"5\" y=\"16\" width=\"14\" height=\"6\"/><path d=\"M8 16V22 M16 16V22\"/>"
 },
 {
  "id": "material.overlay@1",
  "name": "Detail Overlay",
  "category": "Composition",
  "description": "Replace or multiply selected slots; preserve all other base properties.",
  "inputs": [
   {
    "id": "base",
    "type": "B.material"
   },
   {
    "id": "detail",
    "type": "B.material"
   }
  ],
  "outputs": [
   {
    "id": "material",
    "type": "B.material"
   }
  ],
  "icon": "material.overlay",
  "availability": "internal",
  "nativeRef": "Expr::Overlay",
  "aliases": [],
  "parameters": [
   "slotModes"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 15L12 10L22 15L12 21Z M2 9L12 3L22 9L12 15Z M7 8L12 11L17 8\"/>"
 },
 {
  "id": "material.combine@1",
  "name": "Combine Channels",
  "category": "Composition",
  "description": "Assemble an explicit typed material bundle.",
  "inputs": [
   {
    "id": "baseColor",
    "type": "V.color3"
   },
   {
    "id": "metalness",
    "type": "V.scalar"
   },
   {
    "id": "roughness",
    "type": "V.scalar"
   },
   {
    "id": "coatWeight",
    "type": "V.scalar"
   },
   {
    "id": "normal",
    "type": "V.normalTS"
   },
   {
    "id": "emission",
    "type": "V.color3"
   }
  ],
  "outputs": [
   {
    "id": "material",
    "type": "B.material"
   }
  ],
  "icon": "material.combine",
  "availability": "internal",
  "nativeRef": "material_graph::Operator::Combine",
  "aliases": [
   "bundle",
   "pack"
  ],
  "parameters": [
   "channels"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 4H5V8H2Z M2 10H5V14H2Z M2 16H5V20H2Z M5 6H9L15 12 M5 12H15 M5 18H9L15 12 M15 7H22V17H15Z\"/>"
 },
 {
  "id": "material.split@1",
  "name": "Split Channels",
  "category": "Composition",
  "description": "Project explicit slots from a material bundle.",
  "inputs": [
   {
    "id": "material",
    "type": "B.material"
   }
  ],
  "outputs": [
   {
    "id": "baseColor",
    "type": "V.color3"
   },
   {
    "id": "metalness",
    "type": "V.scalar"
   },
   {
    "id": "roughness",
    "type": "V.scalar"
   },
   {
    "id": "coatWeight",
    "type": "V.scalar"
   },
   {
    "id": "normal",
    "type": "V.normalTS"
   },
   {
    "id": "emission",
    "type": "V.color3"
   }
  ],
  "icon": "material.split",
  "availability": "internal",
  "nativeRef": "Expr::Slot",
  "aliases": [
   "slot",
   "unpack"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 7H9V17H2Z M9 12H15L19 6 M15 12H19 M15 12L19 18 M19 4H22V8H19Z M19 10H22V14H19Z M19 16H22V20H19Z\"/>"
 },
 {
  "id": "material.layer@1",
  "name": "Physical Layer",
  "category": "Composition",
  "description": "Reserved optical layering; not a parameter blend.",
  "inputs": [
   {
    "id": "base",
    "type": "B.material"
   },
   {
    "id": "layer",
    "type": "B.material"
   }
  ],
  "outputs": [
   {
    "id": "material",
    "type": "B.material"
   }
  ],
  "icon": "material.layer",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "P",
  "glyph": "<path d=\"M2 18L12 13L22 18L12 23Z M2 10L12 5L22 10L12 15Z M12 1V7\"/>"
 },
 {
  "id": "value.float@1",
  "name": "Float",
  "category": "Values",
  "description": "Normalized finite uniform scalar.",
  "inputs": [],
  "outputs": [
   {
    "id": "value",
    "type": "U.float"
   }
  ],
  "icon": "value.float",
  "availability": "internal",
  "nativeRef": "Constant::Float",
  "aliases": [],
  "parameters": [
   "value"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M3 20V4 M3 20H21 M5 16H10L14 7H21 M14 4V10\"/>"
 },
 {
  "id": "value.color@1",
  "name": "Color",
  "category": "Values",
  "description": "Linear RGB; UI display conversion is explicit.",
  "inputs": [],
  "outputs": [
   {
    "id": "value",
    "type": "U.color3"
   }
  ],
  "icon": "value.color",
  "availability": "internal",
  "nativeRef": "Constant::Color",
  "aliases": [],
  "parameters": [
   "value"
  ],
  "action": null,
  "block": "M",
  "glyph": "<circle cx=\"9\" cy=\"8\" r=\"5\"/><circle cx=\"15\" cy=\"8\" r=\"5\"/><circle cx=\"12\" cy=\"14\" r=\"5\"/>"
 },
 {
  "id": "value.vector@1",
  "name": "Vector",
  "category": "Values",
  "description": "Explicit vector parameter; not implicitly a normal.",
  "inputs": [],
  "outputs": [
   {
    "id": "value",
    "type": "U.vec3"
   }
  ],
  "icon": "value.vector",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "value"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M5 20V5M5 20H21M5 20L17 8M13 8H17V12 M2 8L5 5L8 8 M18 17L21 20L18 23\"/>"
 },
 {
  "id": "value.parameter@1",
  "name": "Parameter",
  "category": "Values",
  "description": "Resolve a typed default or instance override using the stable node ID.",
  "inputs": [],
  "outputs": [
   {
    "id": "value",
    "type": "V.parameter"
   }
  ],
  "icon": "value.parameter",
  "availability": "internal",
  "nativeRef": "material_graph::Operator::Parameter",
  "aliases": [],
  "parameters": [
   "default"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M3 6H21 M3 12H21 M3 18H21 M8 3V9 M16 9V15 M11 15V21\"/>"
 },
 {
  "id": "value.mask@1",
  "name": "Mask Constant",
  "category": "Values",
  "description": "Uniform coverage in [0,1].",
  "inputs": [],
  "outputs": [
   {
    "id": "value",
    "type": "V.mask"
   }
  ],
  "icon": "value.mask",
  "availability": "internal",
  "nativeRef": "Constant::Mask",
  "aliases": [],
  "parameters": [
   "value"
  ],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"3\" y=\"3\" width=\"18\" height=\"18\"/><path d=\"M3 3H12V21H3Z\" fill=\"currentColor\" stroke=\"none\"/>"
 },
 {
  "id": "value.normal@1",
  "name": "Normal Constant",
  "category": "Values",
  "description": "Signed unit normal in an explicit common frame.",
  "inputs": [],
  "outputs": [
   {
    "id": "value",
    "type": "V.normalTS"
   }
  ],
  "icon": "value.normal",
  "availability": "internal",
  "nativeRef": "Constant::Normal",
  "aliases": [],
  "parameters": [
   "value"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 20L22 16 M12 18V3 M8 7L12 3L16 7\"/>"
 },
 {
  "id": "mask.invert@1",
  "name": "Invert Mask",
  "category": "Masks",
  "description": "1 − A.",
  "inputs": [
   {
    "id": "a",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.invert",
  "availability": "internal",
  "nativeRef": "mask.invert@1",
  "aliases": [
   "not"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scMaskInvert"
  }
 },
 {
  "id": "mask.union@1",
  "name": "Mask Union",
  "category": "Masks",
  "description": "max(A, B).",
  "inputs": [
   {
    "id": "a",
    "type": "V.mask"
   },
   {
    "id": "b",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.union",
  "availability": "internal",
  "nativeRef": "mask.union@1",
  "aliases": [
   "max",
   "or"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scUnion"
  }
 },
 {
  "id": "mask.intersect@1",
  "name": "Mask Intersect",
  "category": "Masks",
  "description": "min(A, B).",
  "inputs": [
   {
    "id": "a",
    "type": "V.mask"
   },
   {
    "id": "b",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.intersect",
  "availability": "internal",
  "nativeRef": "mask.intersection@1",
  "aliases": [
   "min",
   "and"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scIntersection"
  }
 },
 {
  "id": "mask.subtract@1",
  "name": "Mask Subtract",
  "category": "Masks",
  "description": "max(A − B, 0).",
  "inputs": [
   {
    "id": "a",
    "type": "V.mask"
   },
   {
    "id": "b",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.subtract",
  "availability": "internal",
  "nativeRef": "mask.difference@1",
  "aliases": [
   "difference"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scDifference"
  }
 },
 {
  "id": "mask.multiply@1",
  "name": "Mask Multiply",
  "category": "Masks",
  "description": "A × B.",
  "inputs": [
   {
    "id": "a",
    "type": "V.mask"
   },
   {
    "id": "b",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.multiply",
  "availability": "internal",
  "nativeRef": "mask.multiply@1",
  "aliases": [
   "product"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scMaskMultiply"
  }
 },
 {
  "id": "mask.xor@1",
  "name": "Mask XOR",
  "category": "Masks",
  "description": "abs(A − B).",
  "inputs": [
   {
    "id": "a",
    "type": "V.mask"
   },
   {
    "id": "b",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.xor",
  "availability": "internal",
  "nativeRef": "mask.xor@1",
  "aliases": [
   "exclusive or"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scMaskXor"
  }
 },
 {
  "id": "mask.add@1",
  "name": "Mask Add",
  "category": "Masks",
  "description": "min(A + B, 1).",
  "inputs": [
   {
    "id": "a",
    "type": "V.mask"
   },
   {
    "id": "b",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.add",
  "availability": "internal",
  "nativeRef": "mask.add@1",
  "aliases": [
   "sum"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scMaskAdd"
  }
 },
 {
  "id": "mask.mix@1",
  "name": "Mask Mix",
  "category": "Masks",
  "description": "Interpolate bounded coverage A and B using Mask.",
  "inputs": [
   {
    "id": "a",
    "type": "V.mask"
   },
   {
    "id": "b",
    "type": "V.mask"
   },
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.mix",
  "availability": "planned",
  "nativeRef": "mask.mix@1",
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"2\" y=\"3\" width=\"8\" height=\"8\"/><rect x=\"14\" y=\"3\" width=\"8\" height=\"8\"/><path d=\"M6 11V14L12 18L18 14V11\"/><rect x=\"7\" y=\"18\" width=\"10\" height=\"4\"/>"
 },
 {
  "id": "mask.colorize@1",
  "name": "Mask Colorize",
  "category": "Masks",
  "description": "Interpolate linear RGB background and foreground using coverage.",
  "inputs": [
   {
    "id": "background",
    "type": "V.color3"
   },
   {
    "id": "foreground",
    "type": "V.color3"
   },
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "color",
    "type": "V.color3"
   }
  ],
  "icon": "mask.colorize",
  "availability": "planned",
  "nativeRef": "mask.colorize@1",
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"2\" y=\"3\" width=\"8\" height=\"8\"/><rect x=\"14\" y=\"3\" width=\"8\" height=\"8\"/><path d=\"M6 11V14L12 18L18 14V11\"/><rect x=\"7\" y=\"18\" width=\"10\" height=\"4\"/>"
 },
 {
  "id": "mask.threshold@1",
  "name": "Threshold",
  "category": "Masks",
  "description": "Threshold coverage; explicit comparison and boundary policy.",
  "inputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.threshold",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "threshold"
  ],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scMaskThreshold"
  }
 },
 {
  "id": "mask.remap@1",
  "name": "Remap Mask",
  "category": "Masks",
  "description": "Map a normalized interval with explicit clamping.",
  "inputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.remap",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "inMin",
   "inMax",
   "outMin",
   "outMax"
  ],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scMaskClamp"
  }
 },
 {
  "id": "mask.feather@1",
  "name": "Feather Mask",
  "category": "Masks",
  "description": "Spatial feather requires a defined metric field domain.",
  "inputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "mask.feather",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "distanceMm"
  ],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scMaskFeather"
  }
 },
 {
  "id": "color.mix@1",
  "name": "Color Mix",
  "category": "Color",
  "description": "Linear RGB interpolation with explicit mask.",
  "inputs": [
   {
    "id": "a",
    "type": "V.color3"
   },
   {
    "id": "b",
    "type": "V.color3"
   },
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "color",
    "type": "V.color3"
   }
  ],
  "icon": "color.mix",
  "availability": "planned",
  "nativeRef": "color.mix@1",
  "aliases": [
   "lerp",
   "blend"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"2\" y=\"3\" width=\"8\" height=\"8\"/><rect x=\"14\" y=\"3\" width=\"8\" height=\"8\"/><path d=\"M6 11V14L12 18L18 14V11\"/><rect x=\"7\" y=\"18\" width=\"10\" height=\"4\"/>"
 },
 {
  "id": "color.tint@1",
  "name": "Tint",
  "category": "Color",
  "description": "Linear component-wise tint; no display-space mixing.",
  "inputs": [
   {
    "id": "color",
    "type": "V.color3"
   },
   {
    "id": "tint",
    "type": "V.color3"
   }
  ],
  "outputs": [
   {
    "id": "color",
    "type": "V.color3"
   }
  ],
  "icon": "color.tint",
  "availability": "planned",
  "nativeRef": "color.tint@1",
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<circle cx=\"8\" cy=\"10\" r=\"6\"/><circle cx=\"16\" cy=\"14\" r=\"6\"/><path d=\"M9 11L15 17 M15 11L9 17\"/>"
 },
 {
  "id": "color.ramp@1",
  "name": "Color Ramp",
  "category": "Color",
  "description": "Map scalar through explicit linear color stops.",
  "inputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "outputs": [
   {
    "id": "color",
    "type": "V.color3"
   }
  ],
  "icon": "color.ramp",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "stops"
  ],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"2\" y=\"4\" width=\"20\" height=\"10\"/><path d=\"M2 4H8V14H2Z\" fill=\"currentColor\" opacity=\".25\"/><path d=\"M8 4H15V14H8Z\" fill=\"currentColor\" opacity=\".55\"/><path d=\"M15 4H22V14H15Z\" fill=\"currentColor\"/><path d=\"M2 18H22 M6 18L4 22H8Z M18 18L16 22H20Z\"/>"
 },
 {
  "id": "color.levels@1",
  "name": "Color Levels",
  "category": "Color",
  "description": "Explicit per-channel range adjustment.",
  "inputs": [
   {
    "id": "color",
    "type": "V.color3"
   }
  ],
  "outputs": [
   {
    "id": "color",
    "type": "V.color3"
   }
  ],
  "icon": "color.levels",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "black",
   "white",
   "gamma"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 20H22 M2 20V3 M4 17L7 15L10 7L13 13L16 5L20 17 M5 20L3 23H7Z M19 20L17 23H21Z\"/>"
 },
 {
  "id": "scalar.multiply@1",
  "name": "Scalar Multiply",
  "category": "Scalar",
  "description": "Multiply normalized scalars.",
  "inputs": [
   {
    "id": "a",
    "type": "V.scalar"
   },
   {
    "id": "b",
    "type": "V.scalar"
   }
  ],
  "outputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "icon": "scalar.multiply",
  "availability": "planned",
  "nativeRef": "scalar.multiply@1",
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M4 4L20 20 M20 4L4 20\"/><circle cx=\"12\" cy=\"12\" r=\"10\"/>"
 },
 {
  "id": "scalar.mix@1",
  "name": "Scalar Mix",
  "category": "Scalar",
  "description": "Interpolate scalar values with explicit mask.",
  "inputs": [
   {
    "id": "a",
    "type": "V.scalar"
   },
   {
    "id": "b",
    "type": "V.scalar"
   },
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "icon": "scalar.mix",
  "availability": "planned",
  "nativeRef": "scalar.mix@1",
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 19H6L18 5H22 M2 5H22 M2 19H22 M12 3V21\"/>"
 },
 {
  "id": "scalar.clamp@1",
  "name": "Clamp",
  "category": "Scalar",
  "description": "Clamp to explicit bounds.",
  "inputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "outputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "icon": "scalar.clamp",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "min",
   "max"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 18H7L17 6H22 M2 6H22 M2 18H22\"/>"
 },
 {
  "id": "scalar.scale-bias@1",
  "name": "Scale / Bias",
  "category": "Scalar",
  "description": "Apply scale and offset with declared output range.",
  "inputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "outputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "icon": "scalar.scale-bias",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "scale",
   "bias"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M3 21V3 M3 21H22 M4 18L19 4 M4 21L22 12 M18 4V10H22\"/>"
 },
 {
  "id": "scalar.remap@1",
  "name": "Remap Scalar",
  "category": "Scalar",
  "description": "Map an explicit input interval to output interval.",
  "inputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "outputs": [
   {
    "id": "value",
    "type": "V.scalar"
   }
  ],
  "icon": "scalar.remap",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "inMin",
   "inMax",
   "outMin",
   "outMax"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M3 20V4H21 M5 17L19 7 M5 5V19 M19 5V19\"/>"
 },
 {
  "id": "normal.blend@1",
  "name": "Normal Blend",
  "category": "Normal / Height",
  "description": "Normalized interpolation in a common frame; dynamic frame parity pending.",
  "inputs": [
   {
    "id": "base",
    "type": "V.normalTS"
   },
   {
    "id": "top",
    "type": "V.normalTS"
   },
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "normal",
    "type": "V.normalTS"
   }
  ],
  "icon": "normal.blend",
  "availability": "internal",
  "nativeRef": "Expr::NormalBlend",
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 20L9 17L15 19L22 15 M9 17L5 7 M15 19L20 7 M12 18V3 M8 7L12 3L16 7\"/>"
 },
 {
  "id": "normal.combine@1",
  "name": "Normal Combine",
  "category": "Normal / Height",
  "description": "RNM composition in an explicit common frame; dynamic parity pending.",
  "inputs": [
   {
    "id": "base",
    "type": "V.normalTS"
   },
   {
    "id": "detail",
    "type": "V.normalTS"
   }
  ],
  "outputs": [
   {
    "id": "normal",
    "type": "V.normalTS"
   }
  ],
  "icon": "normal.combine",
  "availability": "internal",
  "nativeRef": "Expr::NormalCombine",
  "aliases": [
   "rnm"
  ],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 20L9 17L15 19L22 15 M9 17L5 7 M15 19L20 7 M12 18L16 3 M11 6L16 3L19 8\"/>"
 },
 {
  "id": "normal.strength@1",
  "name": "Normal Strength",
  "category": "Normal / Height",
  "description": "Adjust tangent-space deviation with explicit normalization.",
  "inputs": [
   {
    "id": "normal",
    "type": "V.normalTS"
   }
  ],
  "outputs": [
   {
    "id": "normal",
    "type": "V.normalTS"
   }
  ],
  "icon": "normal.strength",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "strength"
  ],
  "action": null,
  "block": "M",
  "glyph": "<path d=\"M2 20H22 M12 20V3 M12 20L19 8 M8 7L12 3L16 7 M15 8H19V12\"/>"
 },
 {
  "id": "height.blend@1",
  "name": "Height Blend",
  "category": "Normal / Height",
  "description": "Blend metric heights with explicit reference plane.",
  "inputs": [
   {
    "id": "base",
    "type": "V.height"
   },
   {
    "id": "top",
    "type": "V.height"
   },
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "height",
    "type": "V.height"
   }
  ],
  "icon": "height.blend",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scHeightBlend"
  }
 },
 {
  "id": "height.normal@1",
  "name": "Height to Normal",
  "category": "Normal / Height",
  "description": "Derive normal from metric height and known lattice.",
  "inputs": [
   {
    "id": "height",
    "type": "V.height"
   }
  ],
  "outputs": [
   {
    "id": "normal",
    "type": "V.normalTS"
   }
  ],
  "icon": "height.normal",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "strength"
  ],
  "action": null,
  "block": "M",
  "glyph": {
   "reuse": "scHeightNormal"
  }
 },
 {
  "id": "mapping.metric@1",
  "name": "Metric Mapping",
  "category": "Mapping",
  "description": "Physical repeat U/V in mm, rotation, offset and address mode.",
  "inputs": [],
  "outputs": [
   {
    "id": "mapping",
    "type": "C.metricUV"
   }
  ],
  "icon": "mapping.metric",
  "availability": "internal",
  "nativeRef": "MetricSampling",
  "aliases": [],
  "parameters": [
   "repeatMm",
   "rotationDeg",
   "offsetU",
   "offsetV",
   "address"
  ],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"5\" y=\"5\" width=\"17\" height=\"17\"/><path d=\"M10 5V22M16 5V22M5 10H22M5 16H22 M5 2H22 M5 0V4 M22 0V4 M2 5V22 M0 5H4 M0 22H4\"/>"
 },
 {
  "id": "mapping.sample@1",
  "name": "Sample Field",
  "category": "Mapping",
  "description": "Explicitly sample exact admitted field with independent metric mapping.",
  "inputs": [
   {
    "id": "field",
    "type": "F.*"
   },
   {
    "id": "mapping",
    "type": "C.metricUV"
   }
  ],
  "outputs": [
   {
    "id": "value",
    "type": "V.sampled"
   }
  ],
  "icon": "mapping.sample",
  "availability": "internal",
  "nativeRef": "material_graph::Operator::Sample",
  "aliases": [],
  "parameters": [
   "fieldType"
  ],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"2\" y=\"2\" width=\"16\" height=\"16\"/><path d=\"M7 2V18M13 2V18M2 7H18M2 13H18 M15 15L22 22 M18 22H22V18\"/><circle cx=\"13\" cy=\"13\" r=\"2\"/>"
 },
 {
  "id": "mapping.transform@1",
  "name": "Mapping Transform",
  "category": "Mapping",
  "description": "Transform sampling domain; no field regeneration when possible.",
  "inputs": [
   {
    "id": "mapping",
    "type": "C.metricUV"
   }
  ],
  "outputs": [
   {
    "id": "mapping",
    "type": "C.metricUV"
   }
  ],
  "icon": "mapping.transform",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "rotationDeg",
   "offset",
   "scale"
  ],
  "action": null,
  "block": "M",
  "glyph": "<rect x=\"4\" y=\"5\" width=\"13\" height=\"13\"/><path d=\"M8 20L22 6 M17 6H22V11 M3 3Q10 0 16 3 M13 1L16 3L13 5\"/>"
 },
 {
  "id": "mapping.planar@1",
  "name": "Planar Mapping",
  "category": "Mapping",
  "description": "Proposed explicit plane projection; metric frame qualification required.",
  "inputs": [],
  "outputs": [
   {
    "id": "mapping",
    "type": "C.metricUV"
   }
  ],
  "icon": "mapping.planar",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "axis",
   "origin",
   "repeatMm"
  ],
  "action": null,
  "block": "P",
  "glyph": "<path d=\"M2 15L13 6L22 12L11 21Z M7 11L16 17 M6 18L17 9 M12 2V10 M9 7L12 10L15 7\"/>"
 },
 {
  "id": "mapping.object@1",
  "name": "Object Space",
  "category": "Mapping",
  "description": "Proposed object-space coordinates, not inferred UV.",
  "inputs": [],
  "outputs": [
   {
    "id": "position",
    "type": "V.vec3"
   }
  ],
  "icon": "mapping.object",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "P",
  "glyph": "<path d=\"M12 2L21 7V17L12 22L3 17V7Z M3 7L12 12L21 7 M12 12V22 M12 12L18 9\"/>"
 },
 {
  "id": "context.geometry@1",
  "name": "Geometry Context",
  "category": "Context",
  "description": "Qualified geometric signals only; no inferred curvature or edge wear.",
  "inputs": [],
  "outputs": [
   {
    "id": "signal",
    "type": "V.context"
   }
  ],
  "icon": "context.geometry",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "signal"
  ],
  "action": null,
  "block": "P",
  "glyph": "<path d=\"M2 20L8 6H16L22 20Z M8 6L12 14L16 6 M12 14V20\"/><circle cx=\"12\" cy=\"14\" r=\"1.5\"/>"
 },
 {
  "id": "context.variation@1",
  "name": "Object Variation",
  "category": "Context",
  "description": "Deterministic per-object variation from stable identity.",
  "inputs": [],
  "outputs": [
   {
    "id": "value",
    "type": "U.float"
   }
  ],
  "icon": "context.variation",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "seed"
  ],
  "action": null,
  "block": "P",
  "glyph": "<rect x=\"2\" y=\"3\" width=\"8\" height=\"8\"/><rect x=\"14\" y=\"3\" width=\"8\" height=\"8\"/><rect x=\"2\" y=\"15\" width=\"8\" height=\"8\"/><rect x=\"14\" y=\"15\" width=\"8\" height=\"8\"/><path d=\"M3 4H9V10H3Z M15 16H21V22H15Z\" fill=\"currentColor\" opacity=\".6\"/>"
 },
 {
  "id": "context.direction@1",
  "name": "Direction",
  "category": "Context",
  "description": "Qualified direction in explicit coordinate frame.",
  "inputs": [],
  "outputs": [
   {
    "id": "direction",
    "type": "V.vec3"
   }
  ],
  "icon": "context.direction",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "frame"
  ],
  "action": null,
  "block": "P",
  "glyph": "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M6 18L18 6 M12 6H18V12 M12 1V4 M12 20V23\"/>"
 },
 {
  "id": "context.position@1",
  "name": "Position",
  "category": "Context",
  "description": "Position in explicit frame and units.",
  "inputs": [],
  "outputs": [
   {
    "id": "position",
    "type": "V.vec3"
   }
  ],
  "icon": "context.position",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "frame"
  ],
  "action": null,
  "block": "P",
  "glyph": "<path d=\"M3 20V3 M3 20H22 M3 20L16 7 M9 14H16V7 M16 7L22 13\"/><circle cx=\"16\" cy=\"7\" r=\"2\"/>"
 },
 {
  "id": "modifier.wear@1",
  "name": "Wear",
  "category": "Modifiers",
  "description": "Qualified wear mask from explicit inputs.",
  "inputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "modifier.wear",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "scaleMm",
   "amount",
   "seed"
  ],
  "action": null,
  "block": "P",
  "glyph": "<rect x=\"3\" y=\"3\" width=\"18\" height=\"18\"/><path d=\"M3 3H10L7 7L10 10L3 14 M21 21H14L17 17L14 14L21 10\"/>"
 },
 {
  "id": "modifier.scratches@1",
  "name": "Scratches",
  "category": "Modifiers",
  "description": "Directional scratch detail with metric controls.",
  "inputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "modifier.scratches",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "scaleMm",
   "amount",
   "seed"
  ],
  "action": null,
  "block": "P",
  "glyph": "<rect x=\"2\" y=\"2\" width=\"20\" height=\"20\"/><path d=\"M4 16L12 3 M7 22L20 3 M15 22L22 12\"/>"
 },
 {
  "id": "modifier.dirt@1",
  "name": "Dirt",
  "category": "Modifiers",
  "description": "Explicit dirt coverage; geometry signal only when qualified.",
  "inputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "modifier.dirt",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "scaleMm",
   "amount",
   "seed"
  ],
  "action": null,
  "block": "P",
  "glyph": "<rect x=\"2\" y=\"2\" width=\"20\" height=\"20\"/><path d=\"M3 17Q6 11 10 18T21 13 M3 21H21\"/><circle cx=\"6\" cy=\"8\" r=\"1\"/><circle cx=\"16\" cy=\"6\" r=\"1.5\"/>"
 },
 {
  "id": "modifier.dust@1",
  "name": "Dust",
  "category": "Modifiers",
  "description": "Explicit dust coverage with optional qualified direction.",
  "inputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "modifier.dust",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "scaleMm",
   "amount",
   "seed"
  ],
  "action": null,
  "block": "P",
  "glyph": "<path d=\"M2 21H22 M5 3V12 M12 2V15 M19 5V13\"/><circle cx=\"5\" cy=\"16\" r=\"1\"/><circle cx=\"12\" cy=\"18\" r=\"1\"/><circle cx=\"19\" cy=\"17\" r=\"1\"/>"
 },
 {
  "id": "modifier.micro-detail@1",
  "name": "Micro Detail",
  "category": "Modifiers",
  "description": "Independent metric surface detail, not optical layering.",
  "inputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "outputs": [
   {
    "id": "mask",
    "type": "V.mask"
   }
  ],
  "icon": "modifier.micro-detail",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "scaleMm",
   "amount",
   "seed"
  ],
  "action": null,
  "block": "P",
  "glyph": "<path d=\"M2 17Q5 5 8 17T14 17T20 17 M2 21H22 M2 4H22\"/>"
 },
 {
  "id": "reuse.group@1",
  "name": "Material Group",
  "category": "Reusable",
  "description": "Reusable authoring subgraph with explicit interface.",
  "inputs": [
   {
    "id": "input",
    "type": "B.material"
   }
  ],
  "outputs": [
   {
    "id": "output",
    "type": "B.material"
   }
  ],
  "icon": "reuse.group",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [],
  "action": null,
  "block": "P",
  "glyph": "<rect x=\"2\" y=\"2\" width=\"20\" height=\"20\"/><rect x=\"5\" y=\"6\" width=\"5\" height=\"5\"/><rect x=\"14\" y=\"13\" width=\"5\" height=\"5\"/><path d=\"M10 8H16V13\"/>"
 },
 {
  "id": "reuse.master@1",
  "name": "Master Material",
  "category": "Reusable",
  "description": "Exact reusable material definition and public parameters.",
  "inputs": [],
  "outputs": [
   {
    "id": "material",
    "type": "B.material"
   }
  ],
  "icon": "reuse.master",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "definitionRef"
  ],
  "action": null,
  "block": "P",
  "glyph": "<path d=\"M12 2L21 7V17L12 22L3 17V7Z M3 7L12 12L21 7 M12 12V22 M8 5H16 M8 9H16\"/>"
 },
 {
  "id": "reuse.instance@1",
  "name": "Material Instance",
  "category": "Reusable",
  "description": "Independent typed overrides of an exact Master revision.",
  "inputs": [],
  "outputs": [
   {
    "id": "material",
    "type": "B.material"
   }
  ],
  "icon": "reuse.instance",
  "availability": "planned",
  "nativeRef": null,
  "aliases": [],
  "parameters": [
   "definitionRef",
   "overrides"
  ],
  "action": null,
  "block": "P",
  "glyph": "<rect x=\"3\" y=\"3\" width=\"11\" height=\"11\"/><rect x=\"10\" y=\"10\" width=\"11\" height=\"11\"/><path d=\"M13 16H18 M16 13V19\"/>"
 }
];
function deepFreeze(value){if(value&&typeof value==='object'){for(const v of Object.values(value))deepFreeze(v);Object.freeze(value);}return value;}
for(const id of ['bundle.uniform@1','bundle.physicalRange@1','bundle.combine@1','bundle.override@1','bundle.filter@1','bundle.map@1','bundle.split@1','bundle.route@1'])entries.push({id,name:materialAuthoring(id).name,category:'Composition',description:'Sparse semantic Bundle operation',inputs:[],outputs:[],icon:id,availability:'active',nativeRef:'Smart Bundle',aliases:[],parameters:[],action:'compositionInsert',block:'M',glyph:'<rect x="4" y="4" width="16" height="16"/><path d="M1 8H4 M1 16H4 M20 12H23 M8 8H16 M8 12H16 M8 16H16"/>'});
for(const [id,nativeRef,description,glyph] of [
 ['normal.fieldCombine@1','Expr::NormalFieldCombine','RNM before filtering in one explicitly shared tangent-plane lattice; connect a Metric Sample afterwards.','<path d="M2 20L9 17L15 19L22 15 M9 17L5 7 M15 19L20 7 M12 18L16 3 M11 6L16 3L19 8"/>'],
 ['normal.fieldBlend@1','Expr::NormalFieldBlend','Masked normal interpolation before filtering in one explicitly shared tangent-plane lattice; connect a Metric Sample afterwards.','<path d="M2 20L9 17L15 19L22 15 M9 17L5 7 M15 19L20 7 M12 18V3 M8 7L12 3L16 7"/>']
])entries.push({id,name:materialAuthoring(id).name,category:'Normal / Height',description,inputs:[],outputs:[],icon:id,availability:'active',nativeRef,aliases:['field','lattice','prefilter'],parameters:[],action:'compositionInsert',block:'M',glyph});
for(const [id,category,nativeRef] of [["scalar.fieldMultiply@1", "Scalar", "Expr::ValueMultiply"], ["scalar.fieldMix@1", "Scalar", "Expr::ValueMix"], ["color.fieldMix@1", "Color", "Expr::ValueMix"], ["color.fieldTint@1", "Color", "Expr::ValueMultiply"], ["mask.fieldMix@1", "Masks", "Expr::Mask"], ["mask.fieldMultiply@1", "Masks", "Expr::Mask"], ["mask.fieldInvert@1", "Masks", "Expr::Mask"]])entries.push({id,name:materialAuthoring(id).name,category,description:'Pointwise common-lattice operation before filtering; connect Metric Sample afterwards.',inputs:[],outputs:[],icon:id,availability:'active',nativeRef,aliases:['field','lattice','prefilter'],parameters:[],action:'compositionInsert',block:'M',glyph:'<rect x="3" y="3" width="18" height="18"/><path d="M3 9H21 M3 15H21 M9 3V21 M15 3V21"/>'});
entries.push({id:'source.geometryAttribute@1',name:'Geometry Attribute',category:'Context',description:'Read an exact POINT or CORNER attribute from the assigned scene geometry; requires scene context.',inputs:[],outputs:[],icon:'source.geometryAttribute@1',availability:'active',nativeRef:'Expr::GeometryAttribute',aliases:['gas','vertex color','corner','attribute'],parameters:[],action:'compositionInsert',block:'M',glyph:'<path d="M3 19L12 3L21 19Z"/><circle cx="12" cy="3" r="2"/><circle cx="3" cy="19" r="2"/><circle cx="21" cy="19" r="2"/>'});
for(const row of entries)if(COMPOSITION_OPERATORS.includes(row.id)){const descriptor=materialAuthoring(row.id),ports=operationPorts(createOperation(row.id));row.name=descriptor.name;row.inputs=ports.inputs;row.outputs=ports.outputs;row.parameters=Object.keys(descriptor.parameters);row.availability='active';row.action='compositionInsert';row.description+=' · Composition draft; native preview admission required.';}
// D22: presentation taxonomy only. Wire IDs and native availability remain unchanged.
const categoryMap={Composition:'Material Composition',Scalar:'Math',Mapping:'Coordinates / Mapping',Context:'Geometry Context',Modifiers:'Surface Effects',Reusable:'Modules'};
const primaryOrder=['value.float@1','value.color@1','value.mask@1','value.vector@1','value.normal@1','value.parameter@1','action.material@1','reuse.master@1','reuse.instance@1','action.generator@1','action.texture@1','material.combine@1','material.split@1','material.blend@1','material.overlay@1','material.layer@1'];
for(const row of entries){row.category=categoryMap[row.category]??row.category;if(['action.material@1','reuse.master@1','reuse.instance@1'].includes(row.id))row.category='Materials';
 if(row.id==='action.material@1'){row.name='RW_PBR Surface';row.description='Create an unassigned Scene Material using the current six-slot profile. Full OpenPBR optics are not yet enabled.';row.aliases.push('create material','pbr surface');}
 if(row.id==='value.float@1'){row.name='Number';row.aliases.push('value','float');}
 if(row.id==='value.mask@1'){row.name='Mask';row.aliases.push('mask constant');}
 if(row.id==='value.normal@1'){row.name='Normal';row.aliases.push('normal constant');}
 if(!MATERIAL_NODE_CATEGORIES.includes(row.category))throw Error('MATERIAL_CATEGORY_UNCLASSIFIED:'+row.id);
}
// Same native Uniform variants as Generator. Number/RGB/Mask already have
// ordinary Material value cards and are not duplicated in the active palette.
const hiddenValueRows=[];
const names={number:'Number',color:'Color · RGB',mask:'Mask',length:'Length',angle:'Angle',integer:'Integer',boolean:'Boolean',vector2:'Vector2',vector3:'Vector3',color4:'Color · RGBA',...UNIFORM_MATH_NAMES};
for(const op of Object.keys(PCS_CONTROL_AUTHORING)){
 const hidden=['control.number@1','control.color@1','control.mask@1'].includes(op);
 const [,family,variant]=op.replace(/@1$/,'').split('.'),math=!!variant,d=materialControlAuthoring(op),ports=materialControlPorts(op);
 const row={id:op,name:names[family]+(math?' · '+uniformMathVariantLabel(family,variant):''),category:math?'Math':'Values',description:math?names[family]+' typed Uniform quantities ('+ports.inputs.map(p=>p.quantity).join(', ')+' → '+d.output.quantity+').':'Produce a typed '+d.output.quantity+' value for Parameter Controls.',inputs:ports.inputs,outputs:ports.outputs,icon:op,availability:'active',nativeRef:'PCS Resolver',aliases:['uniform',family,variant??family],parameters:Object.keys(d.inputs),action:'controlInsert',block:'I-B',glyph:{reuse:GENERATOR_OPERATOR_GLYPHS[operatorIcon(op)]?operatorIcon(op):'scMathValue'}};
 // A revealed module parameter may materialize one of these exact identities.
 // Render it using shared metadata, without offering a duplicate palette card.
 if(hidden)hiddenValueRows.push(deepFreeze({...row,availability:'internal',action:null}));else entries.push(row);
}
const order=id=>{const i=primaryOrder.indexOf(id);return i<0?primaryOrder.length:i;};
entries.sort((a,b)=>MATERIAL_NODE_CATEGORIES.indexOf(a.category)-MATERIAL_NODE_CATEGORIES.indexOf(b.category)||order(a.id)-order(b.id)||a.name.localeCompare(b.name,'en')||a.id.localeCompare(b.id,'en'));
export const MATERIAL_NODE_REGISTRY=deepFreeze(entries);
const index=new Map([...entries,...hiddenValueRows].map(r=>[r.id,r]));
export const materialNode=id=>index.get(id)??null;
export function materialNodeSvg(id){const row=materialNode(id);if(!row)throw Error('MATERIAL_NODE_UNKNOWN');const glyph=typeof row.glyph==='string'?row.glyph:GENERATOR_OPERATOR_GLYPHS[row.glyph.reuse];if(!glyph)throw Error('MATERIAL_NODE_GLYPH_MISSING');return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${glyph}</svg>`;}
export function findMaterialNodes(query='',{roadmap=false,allowed=null,favorites=null,recent=null}={}){const terms=query.toLowerCase().trim().split(/\s+/).filter(Boolean);return entries.filter(r=>(roadmap||r.availability==='active')&&(!allowed||allowed(r))&&(!favorites||favorites.includes(r.id))&&(!recent||recent.includes(r.id))&&terms.every(t=>[r.name,r.id,r.category,r.description,...r.aliases,...r.inputs.map(p=>p.type),...r.outputs.map(p=>p.type)].join(' ').toLowerCase().includes(t)));}

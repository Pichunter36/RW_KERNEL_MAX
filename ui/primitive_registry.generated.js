// GENERATED FILE — do not edit. Source: engine/rw_kernel/src/primitive_definitions.json
// Regenerate: node scripts/generate_primitive_registry.mjs
export const PRIMITIVE_DEFINITIONS=Object.freeze([
  {
    "operationId": "rw.operation.primitive.plane",
    "label": "Plane",
    "fields": [
      {
        "id": "sizeU",
        "label": "Size U",
        "initial": 20,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 1,
          "dimensionAxes": [
            0
          ]
        }
      },
      {
        "id": "sizeV",
        "label": "Size V",
        "initial": 13,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 1,
          "extentFactor": 1,
          "dimensionAxes": [
            1
          ]
        }
      },
      {
        "id": "segmentsU",
        "label": "Segments U",
        "initial": 1,
        "min": 1,
        "max": 256,
        "valueType": "integer"
      },
      {
        "id": "segmentsV",
        "label": "Segments V",
        "initial": 1,
        "min": 1,
        "max": 256,
        "valueType": "integer"
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.plane",
        "label": "Plane",
        "icon": "primitive-plane",
        "previewKind": "plane",
        "previewDimensions": [
          20,
          13,
          0.001
        ],
        "tags": [
          "plane",
          "surface",
          "grid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.box",
    "label": "Box",
    "fields": [
      {
        "id": "width",
        "label": "Width",
        "initial": 20,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 1,
          "dimensionAxes": [
            0
          ]
        }
      },
      {
        "id": "depth",
        "label": "Depth",
        "initial": 13,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 1,
          "extentFactor": 1,
          "dimensionAxes": [
            1
          ]
        }
      },
      {
        "id": "height",
        "label": "Height",
        "initial": 8,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 1,
          "dimensionAxes": [
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.box",
        "label": "Box",
        "icon": "primitive-box",
        "previewKind": "box",
        "previewDimensions": [
          20,
          13,
          8
        ],
        "tags": [
          "box",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.cylinder",
    "label": "Cylinder",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 7,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "height",
        "label": "Height",
        "initial": 14,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 1,
          "dimensionAxes": [
            2
          ]
        }
      },
      {
        "id": "segments",
        "label": "Radial Segments",
        "initial": 48,
        "min": 3,
        "max": 256,
        "valueType": "integer"
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.cylinder",
        "label": "Cylinder",
        "icon": "primitive-cylinder",
        "previewKind": "cylinder",
        "previewDimensions": [
          14,
          14,
          14
        ],
        "tags": [
          "cylinder",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.sphere",
    "label": "Sphere",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1,
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.sphere",
        "label": "Sphere",
        "icon": "primitive-sphere",
        "previewKind": "sphere",
        "previewDimensions": [
          20,
          20,
          20
        ],
        "tags": [
          "sphere",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.ellipsoid",
    "label": "Ellipsoid",
    "fields": [
      {
        "id": "radiusX",
        "label": "Radius X",
        "initial": 12,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0
          ]
        }
      },
      {
        "id": "radiusY",
        "label": "Radius Y",
        "initial": 8,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 1,
          "extentFactor": 2,
          "dimensionAxes": [
            1
          ]
        }
      },
      {
        "id": "radiusZ",
        "label": "Radius Z",
        "initial": 6,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 2,
          "dimensionAxes": [
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.ellipsoid",
        "label": "Ellipsoid",
        "icon": "primitive-ellipsoid",
        "previewKind": "ellipsoid",
        "previewDimensions": [
          24,
          16,
          12
        ],
        "tags": [
          "ellipsoid",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.frustum",
    "label": "Cone / Frustum",
    "fields": [
      {
        "id": "baseRadius",
        "label": "Base Radius",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "topRadius",
        "label": "Top Radius",
        "initial": 4,
        "min": 0,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "height",
        "label": "Height",
        "initial": 20,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 1,
          "dimensionAxes": [
            2
          ]
        }
      },
      {
        "id": "segments",
        "label": "Radial Segments",
        "initial": 48,
        "min": 3,
        "max": 256,
        "valueType": "integer"
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.cone",
        "label": "Cone",
        "icon": "primitive-cone",
        "previewKind": "frustum",
        "previewDimensions": [
          20,
          20,
          20
        ],
        "tags": [
          "cone",
          "solid"
        ],
        "overrides": {
          "topRadius": 0
        }
      },
      {
        "typeId": "rw.geometry.frustum",
        "label": "Frustum",
        "icon": "primitive-frustum",
        "previewKind": "frustum",
        "previewDimensions": [
          20,
          20,
          20
        ],
        "tags": [
          "frustum",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.torus",
    "label": "Torus",
    "fields": [
      {
        "id": "majorRadius",
        "label": "Major Radius",
        "initial": 16,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "tubeRadius",
        "label": "Tube Radius",
        "initial": 4,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1,
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.torus",
        "label": "Torus",
        "icon": "primitive-torus",
        "previewKind": "torus",
        "previewDimensions": [
          40,
          40,
          8
        ],
        "tags": [
          "torus",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.hemisphere",
    "label": "Hemisphere",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1,
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.hemisphere",
        "label": "Hemisphere",
        "icon": "primitive-hemisphere",
        "previewKind": "hemisphere",
        "previewDimensions": [
          20,
          20,
          10
        ],
        "tags": [
          "hemisphere",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.spherical_cap",
    "label": "Spherical Cap",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 12,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "capHeight",
        "label": "Cap Height",
        "initial": 8,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 1,
          "dimensionAxes": [
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.spherical_cap",
        "label": "Spherical Cap",
        "icon": "primitive-spherical-cap",
        "previewKind": "spherical_cap",
        "previewDimensions": [
          22.627416997969522,
          22.627416997969522,
          8
        ],
        "tags": [
          "spherical cap",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.capsule",
    "label": "Capsule",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 6,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "totalLength",
        "label": "Total Length",
        "initial": 30,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 1,
          "dimensionAxes": [
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.capsule",
        "label": "Capsule",
        "icon": "primitive-capsule",
        "previewKind": "capsule",
        "previewDimensions": [
          12,
          12,
          30
        ],
        "tags": [
          "capsule",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.prism_n",
    "label": "Prism N",
    "fields": [
      {
        "id": "sides",
        "label": "Sides",
        "initial": 6,
        "min": 3,
        "max": 64,
        "valueType": "integer",
        "direct": null
      },
      {
        "id": "size",
        "label": "Size",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "height",
        "label": "Height",
        "initial": 20,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 1,
          "dimensionAxes": [
            2
          ]
        }
      },
      {
        "id": "rotationDeg",
        "label": "Rotation",
        "initial": 0,
        "min": -36000,
        "max": 36000,
        "valueType": "angle",
        "direct": null
      }
    ],
    "extraParameters": [
      {
        "id": "sizeMode",
        "label": "Size mode",
        "kind": "size_mode",
        "defaultValue": "circumradius"
      }
    ],
    "objectTypes": [
      {
        "typeId": "rw.geometry.prism_n",
        "label": "Prism N",
        "icon": "primitive-prism-n",
        "previewKind": "prism_n",
        "previewDimensions": [
          20,
          17.32,
          20
        ],
        "tags": [
          "prism",
          "polygon"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.frustum_n",
    "label": "Pyramid / Frustum N",
    "fields": [
      {
        "id": "sides",
        "label": "Sides",
        "initial": 6,
        "min": 3,
        "max": 64,
        "valueType": "integer",
        "direct": null
      },
      {
        "id": "bottomSize",
        "label": "Bottom size",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "topSize",
        "label": "Top size",
        "initial": 5,
        "min": 0,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1
          ]
        }
      },
      {
        "id": "height",
        "label": "Height",
        "initial": 20,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 1,
          "dimensionAxes": [
            2
          ]
        }
      },
      {
        "id": "rotationDeg",
        "label": "Rotation",
        "initial": 0,
        "min": -36000,
        "max": 36000,
        "valueType": "angle",
        "direct": null
      }
    ],
    "extraParameters": [
      {
        "id": "sizeMode",
        "label": "Size mode",
        "kind": "size_mode",
        "defaultValue": "circumradius"
      }
    ],
    "objectTypes": [
      {
        "typeId": "rw.geometry.pyramid_n",
        "label": "Pyramid N",
        "icon": "primitive-pyramid-n",
        "previewKind": "frustum_n",
        "previewDimensions": [
          20,
          17.32,
          20
        ],
        "tags": [
          "pyramid",
          "polygon"
        ],
        "overrides": {
          "topSize": 0
        }
      },
      {
        "typeId": "rw.geometry.frustum_n",
        "label": "Frustum N",
        "icon": "primitive-frustum-n",
        "previewKind": "frustum_n",
        "previewDimensions": [
          20,
          17.32,
          20
        ],
        "tags": [
          "frustum",
          "polygon"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.wedge",
    "label": "Wedge",
    "fields": [
      {
        "id": "width",
        "label": "Width",
        "initial": 20,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 1,
          "dimensionAxes": [
            0
          ]
        }
      },
      {
        "id": "depth",
        "label": "Depth",
        "initial": 12,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 1,
          "extentFactor": 1,
          "dimensionAxes": [
            1
          ]
        }
      },
      {
        "id": "height",
        "label": "Height",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 2,
          "extentFactor": 1,
          "dimensionAxes": [
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.wedge",
        "label": "Wedge",
        "icon": "primitive-wedge",
        "previewKind": "wedge",
        "previewDimensions": [
          20,
          12,
          10
        ],
        "tags": [
          "wedge",
          "ramp"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.tetrahedron",
    "label": "Tetrahedron",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1,
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.tetrahedron",
        "label": "Tetrahedron",
        "icon": "primitive-tetrahedron",
        "previewKind": "tetrahedron",
        "previewDimensions": [
          11.547,
          11.547,
          11.547
        ],
        "tags": [
          "tetrahedron",
          "polyhedron",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.octahedron",
    "label": "Octahedron",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1,
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.octahedron",
        "label": "Octahedron",
        "icon": "primitive-octahedron",
        "previewKind": "octahedron",
        "previewDimensions": [
          20,
          20,
          20
        ],
        "tags": [
          "octahedron",
          "polyhedron",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.dodecahedron",
    "label": "Dodecahedron",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1,
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.dodecahedron",
        "label": "Dodecahedron",
        "icon": "primitive-dodecahedron",
        "previewKind": "dodecahedron",
        "previewDimensions": [
          18.681,
          18.681,
          18.681
        ],
        "tags": [
          "dodecahedron",
          "polyhedron",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.icosahedron",
    "label": "Icosahedron",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1,
            2
          ]
        }
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.icosahedron",
        "label": "Icosahedron",
        "icon": "primitive-icosahedron",
        "previewKind": "icosahedron",
        "previewDimensions": [
          17.014,
          17.014,
          17.014
        ],
        "tags": [
          "icosahedron",
          "polyhedron",
          "solid"
        ],
        "overrides": {}
      }
    ]
  },
  {
    "operationId": "rw.operation.primitive.icosphere",
    "label": "Icosphere",
    "fields": [
      {
        "id": "radius",
        "label": "Radius",
        "initial": 10,
        "min": 0.001,
        "max": 100000000,
        "valueType": "length",
        "direct": {
          "axis": 0,
          "extentFactor": 2,
          "dimensionAxes": [
            0,
            1,
            2
          ]
        }
      },
      {
        "id": "subdivisions",
        "label": "Subdivision Level",
        "initial": 2,
        "min": 0,
        "max": 5,
        "valueType": "integer",
        "direct": null
      }
    ],
    "extraParameters": [],
    "objectTypes": [
      {
        "typeId": "rw.geometry.icosphere",
        "label": "Icosphere",
        "icon": "primitive-icosphere",
        "previewKind": "icosphere",
        "previewDimensions": [
          20,
          20,
          20
        ],
        "tags": [
          "icosphere",
          "geodesic sphere",
          "solid"
        ],
        "overrides": {}
      }
    ]
  }
]);
export const PRIMITIVE_DEFINITION_BY_OPERATION=Object.freeze(Object.fromEntries(PRIMITIVE_DEFINITIONS.map(d=>[d.operationId,d])));
export const PRIMITIVE_FIELDS=Object.freeze(Object.fromEntries(PRIMITIVE_DEFINITIONS.map(d=>[d.operationId,Object.freeze(d.fields.map(f=>Object.freeze({id:f.id,label:f.label,initial:f.initial,min:f.min,max:f.max,valueType:f.valueType,...(f.direct?{axis:f.direct.axis,extentFactor:f.direct.extentFactor,dimensionAxes:f.direct.dimensionAxes}:{direct:false})})))])));
export const PRIMITIVE_OBJECT_TYPES=Object.freeze(PRIMITIVE_DEFINITIONS.flatMap(d=>d.objectTypes.map(t=>Object.freeze({...t,operationId:d.operationId}))));
export const PRIMITIVE_OPERATION_BY_TYPE=Object.freeze(Object.fromEntries(PRIMITIVE_OBJECT_TYPES.map(t=>[t.typeId,t.operationId])));
export const PRIMITIVE_ICON_BY_OPERATION=Object.freeze(Object.fromEntries(PRIMITIVE_DEFINITIONS.map(d=>[d.operationId,d.objectTypes[0].icon])));
export const PRIMITIVE_TYPE_DETAILS=Object.freeze(Object.fromEntries(PRIMITIVE_OBJECT_TYPES.map(t=>[t.typeId,Object.freeze({kind:'primitive',icon:t.icon,category:'Primitives',tags:t.tags})])));
export const PRIMITIVE_PREVIEW_TYPES=Object.freeze(PRIMITIVE_OBJECT_TYPES.map(t=>Object.freeze({typeId:t.typeId,providerId:'rw.provider.primitives',label:t.label,capabilities:['geometry.mesh','geometry.direct'],previewKind:t.previewKind,previewDimensions:t.previewDimensions})));
export const PRIMITIVE_PREVIEW_OPERATIONS=Object.freeze(PRIMITIVE_DEFINITIONS.map(d=>Object.freeze({operationId:d.operationId,providerId:'rw.provider.operations.primitives',label:d.label,category:'Primitive',inputs:[],outputs:[{id:'geometry',typeId:'rw.data.geometry.source'}],available:true,parameters:[...d.fields.map(f=>({id:f.id,label:f.label+' · '+(f.valueType==='integer'?'count':f.valueType==='angle'?'°':'mm'),kind:'number',defaultValue:f.initial,min:f.min,max:f.max,valueType:f.valueType})),...(d.extraParameters||[]).map(p=>({id:p.id,label:p.label,kind:p.kind,defaultValue:p.defaultValue}))]})));

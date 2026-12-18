// Generated from native semantic rules and Material metadata. Do not edit.
export const SEMANTIC_RULES=Object.freeze([
  {
    "from": "F.mask",
    "to": "F.float",
    "policy": "maskValue@1",
    "channels": []
  },
  {
    "from": "F.float",
    "to": "F.mask",
    "policy": "valueMask@1",
    "channels": []
  },
  {
    "from": "F.color3",
    "to": "F.float",
    "policy": "colorValue@1",
    "channels": [
      "y",
      "r",
      "g",
      "b"
    ]
  },
  {
    "from": "F.color3",
    "to": "F.mask",
    "policy": "colorMask@1",
    "channels": [
      "y",
      "r",
      "g",
      "b"
    ]
  },
  {
    "from": "F.float",
    "to": "F.color3",
    "policy": "valueColor@1",
    "channels": []
  },
  {
    "from": "F.mask",
    "to": "F.color3",
    "policy": "maskColor@1",
    "channels": []
  },
  {
    "from": "S.shape2",
    "to": "F.mask",
    "policy": "shapeMask@1",
    "channels": []
  }
]);
export const MATERIAL_AUTHORING=Object.freeze({
  "value.float@1": {
    "name": "Value",
    "defaults": {
      "value": 0.5
    },
    "parameters": {
      "value": {
        "label": "Value",
        "type": "V.scalar",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01
      }
    },
    "locals": {}
  },
  "value.color@1": {
    "name": "Color",
    "defaults": {
      "value": [
        0.5,
        0.5,
        0.5
      ]
    },
    "parameters": {
      "value": {
        "label": "Color",
        "type": "V.color3",
        "default": [
          0.5,
          0.5,
          0.5
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      }
    },
    "locals": {}
  },
  "value.mask@1": {
    "name": "Mask Constant",
    "defaults": {
      "value": 0.5
    },
    "parameters": {
      "value": {
        "label": "Mask",
        "type": "V.mask",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    },
    "locals": {}
  },
  "value.normal@1": {
    "name": "Normal Constant",
    "defaults": {
      "value": [
        0,
        0,
        1
      ]
    },
    "parameters": {
      "value": {
        "label": "Normal",
        "type": "V.normalTS",
        "default": [
          0,
          0,
          1
        ],
        "min": -1,
        "max": 1,
        "step": 0.01,
        "frame": "tangent"
      }
    },
    "locals": {}
  },
  "value.parameter@1": {
    "name": "Parameter",
    "defaults": {
      "default": {
        "type": "V.scalar",
        "value": 0.5
      }
    },
    "parameters": {
      "default": {
        "label": "Value",
        "type": "typed",
        "variants": {
          "V.scalar": {
            "label": "Value",
            "type": "V.scalar",
            "default": 0.5,
            "min": 0,
            "max": 1,
            "step": 0.01
          },
          "V.color3": {
            "label": "Color",
            "type": "V.color3",
            "default": [
              0.5,
              0.5,
              0.5
            ],
            "unit": "linear RGB",
            "min": 0,
            "max": 1
          },
          "V.mask": {
            "label": "Mask",
            "type": "V.mask",
            "default": 0.5,
            "min": 0,
            "max": 1,
            "step": 0.01,
            "unit": "ratio"
          },
          "V.normalTS": {
            "label": "Normal",
            "type": "V.normalTS",
            "default": [
              0,
              0,
              1
            ],
            "min": -1,
            "max": 1,
            "step": 0.01,
            "frame": "tangent"
          }
        }
      }
    },
    "locals": {}
  },
  "mapping.metric@1": {
    "name": "Metric Mapping",
    "defaults": {
      "repeatMm": [
        100,
        100
      ],
      "rotationDeg": 0,
      "offsetU": 0,
      "offsetV": 0,
      "address": "wrap"
    },
    "parameters": {
      "repeatMm": {
        "label": "Repeat",
        "type": "vec2",
        "unit": "mm",
        "default": [
          100,
          100
        ],
        "min": 1,
        "max": 10000,
        "step": 1
      },
      "rotationDeg": {
        "label": "Rotation",
        "type": "number",
        "default": 0,
        "min": -180,
        "max": 180,
        "step": 1,
        "unit": "deg"
      },
      "offsetU": {
        "label": "Offset U",
        "type": "number",
        "default": 0,
        "min": -1,
        "max": 1,
        "step": 0.01,
        "unit": "cycles"
      },
      "offsetV": {
        "label": "Offset V",
        "type": "number",
        "default": 0,
        "min": -1,
        "max": 1,
        "step": 0.01,
        "unit": "cycles"
      },
      "address": {
        "label": "Address",
        "type": "enum",
        "default": "wrap",
        "values": [
          "wrap",
          "clamp",
          "mirror"
        ]
      }
    },
    "locals": {}
  },
  "mapping.sample@1": {
    "name": "Sample Field",
    "defaults": {
      "fieldType": "F.mask"
    },
    "parameters": {
      "fieldType": {
        "label": "Field type",
        "type": "enum",
        "default": "F.mask",
        "values": [
          "F.float",
          "F.color3",
          "F.mask",
          "F.normalTS"
        ]
      }
    },
    "locals": {}
  },
  "material.combine@1": {
    "name": "Combine Bundle",
    "defaults": {
      "channels": [
        "baseColor",
        "metalness",
        "roughness",
        "coatWeight",
        "normal",
        "emission"
      ]
    },
    "parameters": {
      "channels": {
        "label": "Channels",
        "type": "selection",
        "values": [
          "baseColor",
          "metalness",
          "roughness",
          "coatWeight",
          "normal",
          "emission"
        ],
        "labels": {
          "baseColor": "Base Color",
          "metalness": "Metalness",
          "roughness": "Roughness",
          "coatWeight": "Coat Weight",
          "normal": "Normal",
          "emission": "Emission Color"
        }
      }
    },
    "locals": {
      "baseColor": {
        "label": "Base Color",
        "type": "V.color3",
        "default": [
          0.5,
          0.5,
          0.5
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      },
      "metalness": {
        "label": "Metalness",
        "type": "V.scalar",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01
      },
      "roughness": {
        "label": "Roughness",
        "type": "V.scalar",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01
      },
      "coatWeight": {
        "label": "Coat Weight",
        "type": "V.scalar",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01
      },
      "normal": {
        "label": "Normal",
        "type": "V.normalTS",
        "default": [
          0,
          0,
          1
        ],
        "min": -1,
        "max": 1,
        "step": 0.01,
        "frame": "tangent"
      },
      "emission": {
        "label": "Emission Color",
        "type": "V.color3",
        "default": [
          0,
          0,
          0
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      }
    }
  },
  "material.split@1": {
    "name": "Split Bundle",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "material.blend@1": {
    "name": "Material Blend",
    "defaults": {},
    "parameters": {},
    "locals": {
      "mask": {
        "label": "Mask",
        "type": "V.mask",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "material.overlay@1": {
    "name": "Detail Overlay",
    "defaults": {
      "slotModes": [
        {
          "channel": "baseColor",
          "mode": "replace"
        }
      ]
    },
    "parameters": {
      "slotModes": {
        "label": "Slot Modes",
        "type": "channelModes",
        "values": {
          "baseColor": [
            "off",
            "replace",
            "multiply"
          ],
          "metalness": [
            "off",
            "replace",
            "multiply"
          ],
          "roughness": [
            "off",
            "replace",
            "multiply"
          ],
          "coatWeight": [
            "off",
            "replace",
            "multiply"
          ],
          "normal": [
            "off",
            "replace"
          ],
          "emission": [
            "off",
            "replace",
            "multiply"
          ]
        },
        "labels": {
          "baseColor": "Base Color",
          "metalness": "Metalness",
          "roughness": "Roughness",
          "coatWeight": "Coat Weight",
          "normal": "Normal",
          "emission": "Emission Color"
        }
      }
    },
    "locals": {}
  },
  "mask.invert@1": {
    "name": "Invert Mask",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "mask.union@1": {
    "name": "Mask Union",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      },
      "b": {
        "label": "B",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "mask.intersect@1": {
    "name": "Mask Intersect",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      },
      "b": {
        "label": "B",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "mask.subtract@1": {
    "name": "Mask Subtract",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      },
      "b": {
        "label": "B",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "mask.multiply@1": {
    "name": "Mask Multiply",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.mask",
        "default": 1,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      },
      "b": {
        "label": "B",
        "type": "V.mask",
        "default": 1,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "mask.xor@1": {
    "name": "Mask XOR",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      },
      "b": {
        "label": "B",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "mask.add@1": {
    "name": "Mask Add",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      },
      "b": {
        "label": "B",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "normal.blend@1": {
    "name": "Normal Blend",
    "defaults": {},
    "parameters": {},
    "locals": {
      "mask": {
        "label": "Mask",
        "type": "V.mask",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "normal.fieldCombine@1": {
    "name": "Normal Field Combine",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "normal.fieldBlend@1": {
    "name": "Normal Field Blend",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "normal.combine@1": {
    "name": "Normal Combine",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "scalar.multiply@1": {
    "name": "Scalar Multiply",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.scalar",
        "default": 1,
        "min": 0,
        "max": 1,
        "step": 0.01
      },
      "b": {
        "label": "B",
        "type": "V.scalar",
        "default": 1,
        "min": 0,
        "max": 1,
        "step": 0.01
      }
    }
  },
  "scalar.mix@1": {
    "name": "Scalar Mix",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.scalar",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01
      },
      "b": {
        "label": "B",
        "type": "V.scalar",
        "default": 1,
        "min": 0,
        "max": 1,
        "step": 0.01
      },
      "mask": {
        "label": "Mask",
        "type": "V.mask",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "color.mix@1": {
    "name": "Color Mix",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.color3",
        "default": [
          0,
          0,
          0
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      },
      "b": {
        "label": "B",
        "type": "V.color3",
        "default": [
          1,
          1,
          1
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      },
      "mask": {
        "label": "Mask",
        "type": "V.mask",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "color.tint@1": {
    "name": "Tint",
    "defaults": {},
    "parameters": {},
    "locals": {
      "color": {
        "label": "Color",
        "type": "V.color3",
        "default": [
          1,
          1,
          1
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      },
      "tint": {
        "label": "Tint",
        "type": "V.color3",
        "default": [
          1,
          1,
          1
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      }
    }
  },
  "mask.mix@1": {
    "name": "Mask Mix",
    "defaults": {},
    "parameters": {},
    "locals": {
      "a": {
        "label": "A",
        "type": "V.mask",
        "default": 0,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      },
      "b": {
        "label": "B",
        "type": "V.mask",
        "default": 1,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      },
      "mask": {
        "label": "Mask",
        "type": "V.mask",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "mask.colorize@1": {
    "name": "Mask Colorize",
    "defaults": {},
    "parameters": {},
    "locals": {
      "background": {
        "label": "Background",
        "type": "V.color3",
        "default": [
          0,
          0,
          0
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      },
      "foreground": {
        "label": "Foreground",
        "type": "V.color3",
        "default": [
          1,
          1,
          1
        ],
        "unit": "linear RGB",
        "min": 0,
        "max": 1
      },
      "mask": {
        "label": "Mask",
        "type": "V.mask",
        "default": 0.5,
        "min": 0,
        "max": 1,
        "step": 0.01,
        "unit": "ratio"
      }
    }
  },
  "bundle.combine@1": {
    "name": "Bundle Combine",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "bundle.override@1": {
    "name": "Bundle Override",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "bundle.filter@1": {
    "name": "Bundle Filter",
    "defaults": {
      "keys": [],
      "allow": false
    },
    "parameters": {
      "keys": {
        "label": "Semantic keys",
        "type": "semanticSet",
        "values": [
          "base_weight",
          "base_color",
          "base_metalness",
          "base_diffuse_roughness",
          "specular_weight",
          "specular_color",
          "specular_roughness",
          "specular_roughness_anisotropy",
          "specular_ior",
          "transmission_weight",
          "transmission_color",
          "transmission_depth",
          "transmission_scatter",
          "transmission_scatter_anisotropy",
          "transmission_dispersion_scale",
          "transmission_dispersion_abbe_number",
          "subsurface_weight",
          "subsurface_color",
          "subsurface_radius",
          "subsurface_radius_scale",
          "subsurface_scatter_anisotropy",
          "coat_weight",
          "coat_color",
          "coat_roughness",
          "coat_roughness_anisotropy",
          "coat_ior",
          "coat_darkening",
          "fuzz_weight",
          "fuzz_color",
          "fuzz_roughness",
          "emission_luminance",
          "emission_color",
          "thin_film_weight",
          "thin_film_thickness",
          "thin_film_ior",
          "geometry_opacity",
          "geometry_thin_walled",
          "geometry_normal",
          "geometry_tangent",
          "geometry_coat_normal",
          "geometry_coat_tangent",
          "rw.generator.mask/1",
          "rw.generator.color/1",
          "rw.generator.normalTS/1",
          "rw.generator.data/1",
          "rw.generator.ao/1",
          "rw.generator.emissionColor/1"
        ]
      },
      "allow": {
        "label": "Mode",
        "type": "boolean"
      }
    },
    "locals": {}
  },
  "bundle.uniform@1": {
    "name": "Uniform Property Bundle",
    "defaults": {
      "properties": {}
    },
    "parameters": {
      "properties": {
        "label": "Properties",
        "type": "semanticUniformBundle"
      }
    },
    "locals": {}
  },
  "bundle.map@1": {
    "name": "Bundle Map",
    "defaults": {
      "semantic": "transmission_weight"
    },
    "parameters": {
      "semantic": {
        "label": "Semantic",
        "type": "semanticKey",
        "values": [
          "base_weight",
          "base_color",
          "base_metalness",
          "base_diffuse_roughness",
          "specular_weight",
          "specular_color",
          "specular_roughness",
          "specular_roughness_anisotropy",
          "transmission_weight",
          "transmission_color",
          "transmission_dispersion_scale",
          "subsurface_weight",
          "subsurface_color",
          "coat_weight",
          "coat_color",
          "coat_roughness",
          "coat_roughness_anisotropy",
          "coat_darkening",
          "fuzz_weight",
          "fuzz_color",
          "fuzz_roughness",
          "emission_color",
          "thin_film_weight",
          "geometry_opacity",
          "rw.generator.color/1",
          "rw.generator.mask/1",
          "rw.generator.normalTS/1",
          "rw.generator.data/1",
          "rw.generator.ao/1",
          "rw.generator.emissionColor/1"
        ],
        "sockets": {
          "base_weight": "V.scalar",
          "base_color": "V.color3",
          "base_metalness": "V.scalar",
          "base_diffuse_roughness": "V.scalar",
          "specular_weight": "V.scalar",
          "specular_color": "V.color3",
          "specular_roughness": "V.scalar",
          "specular_roughness_anisotropy": "V.scalar",
          "transmission_weight": "V.scalar",
          "transmission_color": "V.color3",
          "transmission_dispersion_scale": "V.scalar",
          "subsurface_weight": "V.scalar",
          "subsurface_color": "V.color3",
          "coat_weight": "V.scalar",
          "coat_color": "V.color3",
          "coat_roughness": "V.scalar",
          "coat_roughness_anisotropy": "V.scalar",
          "coat_darkening": "V.scalar",
          "fuzz_weight": "V.scalar",
          "fuzz_color": "V.color3",
          "fuzz_roughness": "V.scalar",
          "emission_color": "V.color3",
          "thin_film_weight": "V.scalar",
          "geometry_opacity": "V.scalar",
          "rw.generator.color/1": "V.color3",
          "rw.generator.mask/1": "V.mask",
          "rw.generator.normalTS/1": "V.normalTS",
          "rw.generator.data/1": "V.scalar",
          "rw.generator.ao/1": "V.scalar",
          "rw.generator.emissionColor/1": "V.color3"
        }
      }
    },
    "locals": {}
  },
  "bundle.split@1": {
    "name": "Smart Split",
    "defaults": {
      "keys": [
        "base_color"
      ]
    },
    "parameters": {
      "keys": {
        "label": "Semantic outputs",
        "type": "semanticSet",
        "values": [
          "base_weight",
          "base_color",
          "base_metalness",
          "base_diffuse_roughness",
          "specular_weight",
          "specular_color",
          "specular_roughness",
          "specular_roughness_anisotropy",
          "transmission_weight",
          "transmission_color",
          "transmission_dispersion_scale",
          "subsurface_weight",
          "subsurface_color",
          "coat_weight",
          "coat_color",
          "coat_roughness",
          "coat_roughness_anisotropy",
          "coat_darkening",
          "fuzz_weight",
          "fuzz_color",
          "fuzz_roughness",
          "emission_color",
          "thin_film_weight",
          "geometry_opacity",
          "rw.generator.color/1",
          "rw.generator.mask/1",
          "rw.generator.normalTS/1",
          "rw.generator.data/1",
          "rw.generator.ao/1",
          "rw.generator.emissionColor/1"
        ],
        "sockets": {
          "base_weight": "V.scalar",
          "base_color": "V.color3",
          "base_metalness": "V.scalar",
          "base_diffuse_roughness": "V.scalar",
          "specular_weight": "V.scalar",
          "specular_color": "V.color3",
          "specular_roughness": "V.scalar",
          "specular_roughness_anisotropy": "V.scalar",
          "transmission_weight": "V.scalar",
          "transmission_color": "V.color3",
          "transmission_dispersion_scale": "V.scalar",
          "subsurface_weight": "V.scalar",
          "subsurface_color": "V.color3",
          "coat_weight": "V.scalar",
          "coat_color": "V.color3",
          "coat_roughness": "V.scalar",
          "coat_roughness_anisotropy": "V.scalar",
          "coat_darkening": "V.scalar",
          "fuzz_weight": "V.scalar",
          "fuzz_color": "V.color3",
          "fuzz_roughness": "V.scalar",
          "emission_color": "V.color3",
          "thin_film_weight": "V.scalar",
          "geometry_opacity": "V.scalar",
          "rw.generator.color/1": "V.color3",
          "rw.generator.mask/1": "V.mask",
          "rw.generator.normalTS/1": "V.normalTS",
          "rw.generator.data/1": "V.scalar",
          "rw.generator.ao/1": "V.scalar",
          "rw.generator.emissionColor/1": "V.color3"
        }
      }
    },
    "locals": {}
  },
  "scalar.fieldMultiply@1": {
    "name": "Field Multiply",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "scalar.fieldMix@1": {
    "name": "Field Scalar Mix",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "color.fieldMix@1": {
    "name": "Field Color Mix",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "color.fieldTint@1": {
    "name": "Field Tint",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "mask.fieldMix@1": {
    "name": "Field Mask Mix",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "mask.fieldMultiply@1": {
    "name": "Field Mask Multiply",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "mask.fieldInvert@1": {
    "name": "Field Mask Invert",
    "defaults": {},
    "parameters": {},
    "locals": {}
  },
  "bundle.route@1": {
    "name": "Bundle Route",
    "defaults": {
      "routes": {}
    },
    "parameters": {
      "routes": {
        "label": "Exact semantic routes",
        "type": "semanticRouteMap"
      }
    },
    "locals": {}
  },
  "bundle.physicalRange@1": {
    "name": "Physical Range Bundle",
    "defaults": {
      "semantic": "emission_luminance",
      "start": [
        0,
        0,
        0
      ],
      "end": [
        1500,
        0,
        0
      ]
    },
    "parameters": {
      "semantic": {
        "label": "Physical semantic",
        "type": "physicalRangeSemantic"
      },
      "start": {
        "label": "Start",
        "type": "physicalRangeEndpoint"
      },
      "end": {
        "label": "End",
        "type": "physicalRangeEndpoint"
      }
    },
    "locals": {}
  },
  "source.geometryAttribute@1": {
    "name": "Geometry Attribute",
    "defaults": {
      "selector": {
        "uid": "paint",
        "domain": "Corner",
        "projection": "Rgb"
      }
    },
    "parameters": {
      "selector": {
        "label": "Geometry attribute selector",
        "type": "geometryAttributeSelector"
      }
    },
    "locals": {}
  }
});
export const PCS_CONTROL_AUTHORING=Object.freeze({
  "control.number@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.length@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "length",
        "default": 20
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.angle@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.integer@1": {
    "inputs": {
      "value": {
        "type": "U.int",
        "quantity": "count",
        "default": 1
      }
    },
    "output": {
      "type": "U.int",
      "quantity": "count"
    }
  },
  "control.boolean@1": {
    "inputs": {
      "value": {
        "type": "U.bool",
        "quantity": "boolean",
        "default": false
      }
    },
    "output": {
      "type": "U.bool",
      "quantity": "boolean"
    }
  },
  "control.vector2@1": {
    "inputs": {
      "value": {
        "type": "U.vec2",
        "quantity": "scalar",
        "default": [
          0,
          0
        ]
      }
    },
    "output": {
      "type": "U.vec2",
      "quantity": "scalar"
    }
  },
  "control.vector3@1": {
    "inputs": {
      "value": {
        "type": "U.vec3",
        "quantity": "scalar",
        "default": [
          0,
          0,
          0
        ]
      }
    },
    "output": {
      "type": "U.vec3",
      "quantity": "scalar"
    }
  },
  "control.color@1": {
    "inputs": {
      "value": {
        "type": "U.color3",
        "quantity": "linearColor",
        "default": [
          0.5,
          0.5,
          0.5
        ]
      }
    },
    "output": {
      "type": "U.color3",
      "quantity": "linearColor"
    }
  },
  "control.color4@1": {
    "inputs": {
      "value": {
        "type": "U.color4",
        "quantity": "linearColor",
        "default": [
          0.5,
          0.5,
          0.5,
          1
        ]
      }
    },
    "output": {
      "type": "U.color4",
      "quantity": "linearColor"
    }
  },
  "control.mask@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "coverage",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "coverage"
    }
  },
  "control.add.scalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.sub.scalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.mul.scalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.div.scalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.add.length@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.sub.length@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.mul.lengthScalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.div.lengthScalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.div.lengthLength@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.add.angle@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.sub.angle@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.neg.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.abs.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.min.scalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.max.scalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.clamp.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "min": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "max": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.mix.scalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      },
      "t": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0.5
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.smoothstep.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "min": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      },
      "max": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.neg.length@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.abs.length@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.min.length@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.max.length@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.clamp.length@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "min": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "max": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.mix.length@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      },
      "t": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0.5
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "length"
    }
  },
  "control.smoothstep.length@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "min": {
        "type": "U.float",
        "quantity": "length",
        "default": 0
      },
      "max": {
        "type": "U.float",
        "quantity": "length",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.neg.angle@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.abs.angle@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.min.angle@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.max.angle@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.clamp.angle@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "min": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "max": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.mix.angle@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "b": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      },
      "t": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0.5
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.smoothstep.angle@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "min": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      },
      "max": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.sqrt.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.floor.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.ceil.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.round.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.fract.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.log.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.exp.scalar@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.pow.scalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 2
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.sin.angle@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.cos.angle@1": {
    "inputs": {
      "value": {
        "type": "U.float",
        "quantity": "angle",
        "default": 0
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  },
  "control.mul.angleScalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.div.angleScalar@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "scalar",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "angle"
    }
  },
  "control.div.angleAngle@1": {
    "inputs": {
      "a": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      },
      "b": {
        "type": "U.float",
        "quantity": "angle",
        "default": 1
      }
    },
    "output": {
      "type": "U.float",
      "quantity": "scalar"
    }
  }
});
export const NAMED_SURFACE_INPUTS=Object.freeze({
  "base_weight": "V.scalar",
  "base_diffuse_roughness": "V.scalar",
  "specular_weight": "V.scalar",
  "specular_color": "V.color3",
  "specular_roughness_anisotropy": "V.scalar",
  "transmission_weight": "V.scalar",
  "subsurface_weight": "V.scalar",
  "coat_color": "V.color3",
  "coat_roughness": "V.scalar",
  "coat_roughness_anisotropy": "V.scalar",
  "coat_darkening": "V.scalar",
  "fuzz_weight": "V.scalar",
  "fuzz_color": "V.color3",
  "fuzz_roughness": "V.scalar",
  "emission_color": "V.color3",
  "thin_film_weight": "V.scalar",
  "geometry_opacity": "V.scalar"
});
export const SURFACE_PROPERTY_DESCRIPTORS=Object.freeze({
  "base_weight": {
    "id": "base_weight",
    "group": "Base",
    "kind": "Unit",
    "quantity": "weight",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "base_color": {
    "id": "base_color",
    "group": "Base",
    "kind": "ReflectanceRgb",
    "quantity": "base_reflectance",
    "unit": "linear-srgb",
    "ratePolicy": "Surface"
  },
  "base_metalness": {
    "id": "base_metalness",
    "group": "Base",
    "kind": "Unit",
    "quantity": "metalness",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "base_diffuse_roughness": {
    "id": "base_diffuse_roughness",
    "group": "Base",
    "kind": "Unit",
    "quantity": "roughness",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "specular_weight": {
    "id": "specular_weight",
    "group": "Specular",
    "kind": "Nonnegative",
    "quantity": "weight",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "specular_color": {
    "id": "specular_color",
    "group": "Specular",
    "kind": "ReflectanceRgb",
    "quantity": "specular_reflectance",
    "unit": "linear-srgb",
    "ratePolicy": "Surface"
  },
  "specular_roughness": {
    "id": "specular_roughness",
    "group": "Specular",
    "kind": "Unit",
    "quantity": "roughness",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "specular_roughness_anisotropy": {
    "id": "specular_roughness_anisotropy",
    "group": "Specular",
    "kind": "Unit",
    "quantity": "anisotropy",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "specular_ior": {
    "id": "specular_ior",
    "group": "Specular",
    "kind": "Positive",
    "quantity": "ior",
    "unit": "1",
    "ratePolicy": "Medium"
  },
  "transmission_weight": {
    "id": "transmission_weight",
    "group": "Transmission",
    "kind": "Unit",
    "quantity": "weight",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "transmission_color": {
    "id": "transmission_color",
    "group": "Transmission",
    "kind": "ReflectanceRgb",
    "quantity": "attenuation_at_reference_distance",
    "unit": "linear-srgb",
    "ratePolicy": "Medium"
  },
  "transmission_depth": {
    "id": "transmission_depth",
    "group": "Transmission",
    "kind": "Nonnegative",
    "quantity": "attenuation_reference_distance",
    "unit": "mm",
    "ratePolicy": "Medium"
  },
  "transmission_scatter": {
    "id": "transmission_scatter",
    "group": "Transmission",
    "kind": "NonnegativeRgb",
    "quantity": "scattering",
    "unit": "linear-srgb",
    "ratePolicy": "Medium"
  },
  "transmission_scatter_anisotropy": {
    "id": "transmission_scatter_anisotropy",
    "group": "Transmission",
    "kind": "Signed",
    "quantity": "scattering_anisotropy",
    "unit": "1",
    "ratePolicy": "Medium"
  },
  "transmission_dispersion_scale": {
    "id": "transmission_dispersion_scale",
    "group": "Transmission",
    "kind": "Unit",
    "quantity": "dispersion_scale",
    "unit": "1",
    "ratePolicy": "Medium"
  },
  "transmission_dispersion_abbe_number": {
    "id": "transmission_dispersion_abbe_number",
    "group": "Transmission",
    "kind": "Positive",
    "quantity": "abbe_number",
    "unit": "1",
    "ratePolicy": "Medium"
  },
  "subsurface_weight": {
    "id": "subsurface_weight",
    "group": "Subsurface",
    "kind": "Unit",
    "quantity": "weight",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "subsurface_color": {
    "id": "subsurface_color",
    "group": "Subsurface",
    "kind": "ReflectanceRgb",
    "quantity": "subsurface_reflectance",
    "unit": "linear-srgb",
    "ratePolicy": "Medium"
  },
  "subsurface_radius": {
    "id": "subsurface_radius",
    "group": "Subsurface",
    "kind": "Nonnegative",
    "quantity": "scattering_radius",
    "unit": "mm",
    "ratePolicy": "Medium"
  },
  "subsurface_radius_scale": {
    "id": "subsurface_radius_scale",
    "group": "Subsurface",
    "kind": "NonnegativeRgb",
    "quantity": "radius_scale",
    "unit": "1",
    "ratePolicy": "Medium"
  },
  "subsurface_scatter_anisotropy": {
    "id": "subsurface_scatter_anisotropy",
    "group": "Subsurface",
    "kind": "Signed",
    "quantity": "scattering_anisotropy",
    "unit": "1",
    "ratePolicy": "Medium"
  },
  "coat_weight": {
    "id": "coat_weight",
    "group": "Coat",
    "kind": "Unit",
    "quantity": "weight",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "coat_color": {
    "id": "coat_color",
    "group": "Coat",
    "kind": "ReflectanceRgb",
    "quantity": "coat_reflectance",
    "unit": "linear-srgb",
    "ratePolicy": "Surface"
  },
  "coat_roughness": {
    "id": "coat_roughness",
    "group": "Coat",
    "kind": "Unit",
    "quantity": "roughness",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "coat_roughness_anisotropy": {
    "id": "coat_roughness_anisotropy",
    "group": "Coat",
    "kind": "Unit",
    "quantity": "anisotropy",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "coat_ior": {
    "id": "coat_ior",
    "group": "Coat",
    "kind": "Positive",
    "quantity": "ior",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "coat_darkening": {
    "id": "coat_darkening",
    "group": "Coat",
    "kind": "Unit",
    "quantity": "darkening",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "fuzz_weight": {
    "id": "fuzz_weight",
    "group": "Fuzz",
    "kind": "Unit",
    "quantity": "weight",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "fuzz_color": {
    "id": "fuzz_color",
    "group": "Fuzz",
    "kind": "ReflectanceRgb",
    "quantity": "fuzz_reflectance",
    "unit": "linear-srgb",
    "ratePolicy": "Surface"
  },
  "fuzz_roughness": {
    "id": "fuzz_roughness",
    "group": "Fuzz",
    "kind": "Unit",
    "quantity": "roughness",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "emission_luminance": {
    "id": "emission_luminance",
    "group": "Emission",
    "kind": "Nonnegative",
    "quantity": "luminance",
    "unit": "cd/m2",
    "ratePolicy": "Surface"
  },
  "emission_color": {
    "id": "emission_color",
    "group": "Emission",
    "kind": "HdrRgb",
    "quantity": "emission_color",
    "unit": "linear-srgb",
    "ratePolicy": "Surface"
  },
  "thin_film_weight": {
    "id": "thin_film_weight",
    "group": "Thin Film",
    "kind": "Unit",
    "quantity": "weight",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "thin_film_thickness": {
    "id": "thin_film_thickness",
    "group": "Thin Film",
    "kind": "Nonnegative",
    "quantity": "film_thickness",
    "unit": "um",
    "ratePolicy": "Surface"
  },
  "thin_film_ior": {
    "id": "thin_film_ior",
    "group": "Thin Film",
    "kind": "Positive",
    "quantity": "ior",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "geometry_opacity": {
    "id": "geometry_opacity",
    "group": "Geometry",
    "kind": "Unit",
    "quantity": "coverage",
    "unit": "1",
    "ratePolicy": "Surface"
  },
  "geometry_thin_walled": {
    "id": "geometry_thin_walled",
    "group": "Geometry",
    "kind": "Boolean",
    "quantity": "thin_walled",
    "unit": "1",
    "ratePolicy": "Structural"
  },
  "geometry_normal": {
    "id": "geometry_normal",
    "group": "Geometry",
    "kind": "Direction",
    "quantity": "normal",
    "unit": "1",
    "frame": "explicit-world-direction",
    "ratePolicy": "Direction"
  },
  "geometry_tangent": {
    "id": "geometry_tangent",
    "group": "Geometry",
    "kind": "Direction",
    "quantity": "tangent",
    "unit": "1",
    "frame": "explicit-world-direction",
    "ratePolicy": "Direction"
  },
  "geometry_coat_normal": {
    "id": "geometry_coat_normal",
    "group": "Geometry",
    "kind": "Direction",
    "quantity": "normal",
    "unit": "1",
    "frame": "explicit-world-direction",
    "ratePolicy": "Direction"
  },
  "geometry_coat_tangent": {
    "id": "geometry_coat_tangent",
    "group": "Geometry",
    "kind": "Direction",
    "quantity": "tangent",
    "unit": "1",
    "frame": "explicit-world-direction",
    "ratePolicy": "Direction"
  }
});

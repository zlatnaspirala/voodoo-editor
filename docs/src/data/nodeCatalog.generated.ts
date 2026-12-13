import type { NodeCatalogEntry } from './apiDocsData';

export const NODE_CATALOG: NodeCatalogEntry[] = [
  {
    "graph": "VisualScript",
    "category": "Comments",
    "kind": "Comment",
    "title": "Comment",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"Write a note...\""
      }
    ],
    "outputs": []
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "Event(OnStart)",
    "title": "Event: OnStart",
    "inputs": [],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "Event(OnTick)",
    "title": "Event: OnTick",
    "inputs": [],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "Event(OnCollision)",
    "title": "Event: OnCollision",
    "inputs": [],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "Event(OnNetEvent)",
    "title": "Event: OnNetEvent",
    "inputs": [],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "Event(OnRayHit)",
    "title": "Event: OnRayHit",
    "inputs": [],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "entity_slot",
        "ty": "Float"
      },
      {
        "name": "world_position",
        "ty": "Vec3"
      },
      {
        "name": "distance",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "Event(OnHover)",
    "title": "Event: OnHover",
    "inputs": [],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "entity_slot",
        "ty": "Float"
      },
      {
        "name": "world_position",
        "ty": "Vec3"
      },
      {
        "name": "distance",
        "ty": "Float"
      },
      {
        "name": "is_enter",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "Event(LoadedInScene)",
    "title": "Event: Loaded In Scene",
    "inputs": [],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "ConstFloat",
    "title": "Float",
    "inputs": [
      {
        "name": "val",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "val",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "ConstVec3",
    "title": "Vec3",
    "inputs": [
      {
        "name": "xyz",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      }
    ],
    "outputs": [
      {
        "name": "vec",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "ConstBool",
    "title": "Bool",
    "inputs": [
      {
        "name": "flag",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "val",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "ConstString",
    "title": "String / Asset Path",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"models/obj/pyramid.glb\""
      }
    ],
    "outputs": [
      {
        "name": "str",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "Time",
    "title": "Time",
    "inputs": [],
    "outputs": [
      {
        "name": "t",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Events & Const",
    "kind": "DeltaTime",
    "title": "DeltaTime",
    "inputs": [],
    "outputs": [
      {
        "name": "dt",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "GetSceneObject",
    "title": "Get Scene Object",
    "inputs": [
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"HeroSphere\""
      }
    ],
    "outputs": [
      {
        "name": "slot",
        "ty": "Float"
      },
      {
        "name": "found",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "GetEntityCount",
    "title": "Get Entity Count",
    "inputs": [],
    "outputs": [
      {
        "name": "count",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "GetPosition",
    "title": "Get Position",
    "inputs": [
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "pos",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "GetRotation",
    "title": "Get Rotation",
    "inputs": [
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "deg",
        "ty": "Vec3"
      },
      {
        "name": "rad",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "GetScale",
    "title": "Get Scale",
    "inputs": [
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "scale",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Controllers",
    "kind": "GetCameraPosition",
    "title": "Get Camera Pos",
    "inputs": [],
    "outputs": [
      {
        "name": "pos",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "GetSunIntensity",
    "title": "Get Sun Intensity",
    "inputs": [],
    "outputs": [
      {
        "name": "intensity",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "ConstTextureAsset",
    "title": "Texture Asset (assets/)",
    "inputs": [
      {
        "name": "texture_path",
        "ty": "String",
        "defaultVal": "\"textures/monster-tex/mutant.png\""
      }
    ],
    "outputs": [
      {
        "name": "path",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "ConstGlbAsset",
    "title": "GLB Model Asset (assets/)",
    "inputs": [
      {
        "name": "glb_path",
        "ty": "String",
        "defaultVal": "\"models/obj/pyramid.glb\""
      }
    ],
    "outputs": [
      {
        "name": "path",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "ConstPlyAsset",
    "title": "PLY / Splat Asset (assets/)",
    "inputs": [
      {
        "name": "ply_path",
        "ty": "String",
        "defaultVal": "\"models/ply/beast.ply\""
      }
    ],
    "outputs": [
      {
        "name": "path",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "ConstBvhAsset",
    "title": "BVH Anim Asset (assets/)",
    "inputs": [
      {
        "name": "bvh_path",
        "ty": "String",
        "defaultVal": "\"bvh/example.bvh\""
      }
    ],
    "outputs": [
      {
        "name": "path",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "AddMesh",
    "title": "Add Mesh / Asset",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"ScriptMesh\""
      },
      {
        "name": "source",
        "ty": "String",
        "defaultVal": "\"torus_knot\""
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 2.5, 0]"
      },
      {
        "name": "rot_deg",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      },
      {
        "name": "scale",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      },
      {
        "name": "color",
        "ty": "Vec3",
        "defaultVal": "[0.25, 0.82, 0.96]"
      },
      {
        "name": "metallic",
        "ty": "Float",
        "defaultVal": "0.85"
      },
      {
        "name": "roughness",
        "ty": "Float",
        "defaultVal": "0.18"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "slot",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "AddGlb",
    "title": "Add GLB (assets/)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "asset_path",
        "ty": "String",
        "defaultVal": "\"models/obj/pyramid.glb\""
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"GlbAsset\""
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[3, 0.5, 0]"
      },
      {
        "name": "rot_deg",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      },
      {
        "name": "scale",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "slot",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "AddPlySplat",
    "title": "Add PLY / Splat (assets/)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "ply_path",
        "ty": "String",
        "defaultVal": "\"models/ply/beast.ply\""
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"PlySplat\""
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 0.5, 0]"
      },
      {
        "name": "rot_deg",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      },
      {
        "name": "scale",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      },
      {
        "name": "splat_scale",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "slot",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "SetSplatScale",
    "title": "Set Splat Scale",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "splat_scale",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "opacity",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "AddJsonTerrain",
    "title": "Add Terrain JSON",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "asset_path",
        "ty": "String",
        "defaultVal": "\"terrains/rolling_hills.json\""
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      },
      {
        "name": "collider",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "slot",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "SetTexture",
    "title": "Set Texture (assets/)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "texture_path",
        "ty": "String",
        "defaultVal": "\"textures/monster-tex/mutant.png\""
      },
      {
        "name": "cols",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "rows",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "LoadBvhAnim",
    "title": "Play BVH Anim (assets/)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "bvh_path",
        "ty": "String",
        "defaultVal": "\"bvh/example.bvh\""
      },
      {
        "name": "speed",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "looping",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "duration",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "DespawnEntity",
    "title": "Despawn Entity",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "AddVolumetricLight",
    "title": "Add Volumetric Light",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "kind(0..2)",
        "ty": "Float",
        "defaultVal": "2"
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 6, 4]"
      },
      {
        "name": "dir",
        "ty": "Vec3",
        "defaultVal": "[0, -0.8, -0.5]"
      },
      {
        "name": "color",
        "ty": "Vec3",
        "defaultVal": "[1, 0.85, 0.65]"
      },
      {
        "name": "intensity",
        "ty": "Float",
        "defaultVal": "6"
      },
      {
        "name": "range",
        "ty": "Float",
        "defaultVal": "35"
      },
      {
        "name": "scatter",
        "ty": "Float",
        "defaultVal": "0.45"
      },
      {
        "name": "shadows",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Scene & Assets",
    "kind": "AddReflectionProbe",
    "title": "Add Reflection Probe",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 3, 0]"
      },
      {
        "name": "extents",
        "ty": "Vec3",
        "defaultVal": "[20, 12, 20]"
      },
      {
        "name": "intensity",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "parallax",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "SetPosition",
    "title": "Set Position",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 2, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "TranslateEntity",
    "title": "Translate Entity",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "delta",
        "ty": "Vec3",
        "defaultVal": "[0, 0.01, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "RotateEntity",
    "title": "Rotate Axis",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "axis",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      },
      {
        "name": "angle",
        "ty": "Float",
        "defaultVal": "0.02"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "SetRotationEuler",
    "title": "Set Rotation (Deg)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "euler_deg",
        "ty": "Vec3",
        "defaultVal": "[0, 45, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "RotateEuler",
    "title": "Rotate Euler (Deg)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "delta_deg",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "LookAt",
    "title": "Look At Target",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "target",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "SetScale",
    "title": "Set Scale",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "scale",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "ScaleEntity",
    "title": "Multiply Scale",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "factor",
        "ty": "Vec3",
        "defaultVal": "[1.01, 1.01, 1.01]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Transform (Pos/Rot/Scale)",
    "kind": "AddScale",
    "title": "Add Scale Delta",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "delta",
        "ty": "Vec3",
        "defaultVal": "[0.01, 0.01, 0.01]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Add",
    "title": "Add",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Sub",
    "title": "Sub",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Mul",
    "title": "Mul",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Div",
    "title": "Div",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "2"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Sin",
    "title": "Sin",
    "inputs": [
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Cos",
    "title": "Cos",
    "inputs": [
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Abs",
    "title": "Abs",
    "inputs": [
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "-1"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Min",
    "title": "Min",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Max",
    "title": "Max",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Clamp",
    "title": "Clamp",
    "inputs": [
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "0.5"
      },
      {
        "name": "min",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "max",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Lerp",
    "title": "Lerp",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "t",
        "ty": "Float",
        "defaultVal": "0.5"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "ComposeVec3",
    "title": "Make Vec3",
    "inputs": [
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "y",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "z",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "vec",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "SplitVec3",
    "title": "Break Vec3",
    "inputs": [
      {
        "name": "vec",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "x",
        "ty": "Float"
      },
      {
        "name": "y",
        "ty": "Float"
      },
      {
        "name": "z",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Dot",
    "title": "Dot Vec3",
    "inputs": [
      {
        "name": "a",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      },
      {
        "name": "b",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      }
    ],
    "outputs": [
      {
        "name": "dot",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Cross",
    "title": "Cross Vec3",
    "inputs": [
      {
        "name": "a",
        "ty": "Vec3",
        "defaultVal": "[1, 0, 0]"
      },
      {
        "name": "b",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Normalize",
    "title": "Normalize Vec3",
    "inputs": [
      {
        "name": "v",
        "ty": "Vec3",
        "defaultVal": "[0, 2, 0]"
      }
    ],
    "outputs": [
      {
        "name": "unit",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Length",
    "title": "Length Vec3",
    "inputs": [
      {
        "name": "v",
        "ty": "Vec3",
        "defaultVal": "[1, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "len",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Math & Vector",
    "kind": "Distance",
    "title": "Distance Vec3",
    "inputs": [
      {
        "name": "a",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      },
      {
        "name": "b",
        "ty": "Vec3",
        "defaultVal": "[0, 3, 0]"
      }
    ],
    "outputs": [
      {
        "name": "dist",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "StringToNumber",
    "title": "String To Number",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"12.5\""
      }
    ],
    "outputs": [
      {
        "name": "number",
        "ty": "Float"
      },
      {
        "name": "success",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "StringEqual",
    "title": "String Is Equal",
    "inputs": [
      {
        "name": "a",
        "ty": "String",
        "defaultVal": "\"hello\""
      },
      {
        "name": "b",
        "ty": "String",
        "defaultVal": "\"hello\""
      }
    ],
    "outputs": [
      {
        "name": "equal",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "StringStartsWith",
    "title": "String Starts With",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"hello world\""
      },
      {
        "name": "prefix",
        "ty": "String",
        "defaultVal": "\"hello\""
      }
    ],
    "outputs": [
      {
        "name": "starts_with",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "StringReplace",
    "title": "String Replace",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"hello world\""
      },
      {
        "name": "find",
        "ty": "String",
        "defaultVal": "\"world\""
      },
      {
        "name": "replace_with",
        "ty": "String",
        "defaultVal": "\"there\""
      }
    ],
    "outputs": [
      {
        "name": "result",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "NumberToString",
    "title": "Number To String",
    "inputs": [
      {
        "name": "number",
        "ty": "Float",
        "defaultVal": "12.5"
      },
      {
        "name": "decimals",
        "ty": "Float",
        "defaultVal": "3"
      }
    ],
    "outputs": [
      {
        "name": "text",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "StringToBool",
    "title": "String To Bool",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"true\""
      }
    ],
    "outputs": [
      {
        "name": "value",
        "ty": "Bool"
      },
      {
        "name": "success",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "BoolToString",
    "title": "Bool To String",
    "inputs": [
      {
        "name": "value",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "text",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "NumberToBool",
    "title": "Number To Bool",
    "inputs": [
      {
        "name": "number",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "value",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "BoolToNumber",
    "title": "Bool To Number",
    "inputs": [
      {
        "name": "value",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "number",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "StringToVec2",
    "title": "String To Vec2",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"1, 2\""
      }
    ],
    "outputs": [
      {
        "name": "value",
        "ty": "Vec2"
      },
      {
        "name": "success",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "StringToVec3",
    "title": "String To Vec3",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"1, 2, 3\""
      }
    ],
    "outputs": [
      {
        "name": "value",
        "ty": "Vec3"
      },
      {
        "name": "success",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "StringToVec4",
    "title": "String To Vec4",
    "inputs": [
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"1, 2, 3, 4\""
      }
    ],
    "outputs": [
      {
        "name": "value",
        "ty": "Vec4"
      },
      {
        "name": "success",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "Vec2ToString",
    "title": "Vec2 To String",
    "inputs": [
      {
        "name": "value",
        "ty": "Vec2",
        "defaultVal": "[0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "text",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "Vec3ToString",
    "title": "Vec3 To String",
    "inputs": [
      {
        "name": "value",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "text",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Conversions & Parsing",
    "kind": "Vec4ToString",
    "title": "Vec4 To String",
    "inputs": [
      {
        "name": "value",
        "ty": "Vec4",
        "defaultVal": "[0, 0, 0, 1]"
      }
    ],
    "outputs": [
      {
        "name": "text",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Logic & Flow",
    "kind": "CmpGt",
    "title": "Greater (>)",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "res",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Logic & Flow",
    "kind": "CmpLt",
    "title": "Less (<)",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "res",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Logic & Flow",
    "kind": "CmpEq",
    "title": "Equal (==)",
    "inputs": [
      {
        "name": "a",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "b",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "res",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Logic & Flow",
    "kind": "And",
    "title": "And",
    "inputs": [
      {
        "name": "a",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "b",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "res",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Logic & Flow",
    "kind": "Or",
    "title": "Or",
    "inputs": [
      {
        "name": "a",
        "ty": "Bool",
        "defaultVal": "false"
      },
      {
        "name": "b",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "res",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Logic & Flow",
    "kind": "Not",
    "title": "Not",
    "inputs": [
      {
        "name": "x",
        "ty": "Bool",
        "defaultVal": "false"
      }
    ],
    "outputs": [
      {
        "name": "res",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Logic & Flow",
    "kind": "Branch",
    "title": "Branch (If)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "cond",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "true",
        "ty": "Exec"
      },
      {
        "name": "false",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "SetVertexAnim",
    "title": "Set Vertex Anim",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "mode(0..5)",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "speed",
        "ty": "Float",
        "defaultVal": "2.5"
      },
      {
        "name": "amp",
        "ty": "Float",
        "defaultVal": "0.25"
      },
      {
        "name": "freq",
        "ty": "Float",
        "defaultVal": "2.2"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "SetMorphWeight",
    "title": "Set Morph Weight",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "weight",
        "ty": "Float",
        "defaultVal": "0.5"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "AttachMorphTarget",
    "title": "Attach MorphTo Target",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "target_shape",
        "ty": "String",
        "defaultVal": "\"torus_knot\""
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "ApplyImpulse",
    "title": "Apply Jolt Impulse",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "impulse",
        "ty": "Vec3",
        "defaultVal": "[0, 8, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "AddConvexHullCollider",
    "title": "Add Hull Collider",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "motion(0..2)",
        "ty": "Float",
        "defaultVal": "2"
      },
      {
        "name": "mass",
        "ty": "Float",
        "defaultVal": "4"
      },
      {
        "name": "restit",
        "ty": "Float",
        "defaultVal": "0.4"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "SwitchToKinematic",
    "title": "Physics: Switch To Kinematic",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "SwitchToRigidbody",
    "title": "Physics: Switch To RigidBody",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "SwitchToStatic",
    "title": "Physics: Switch To Static",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "MoveKinematicPhysics",
    "title": "Physics: Move Kinematic Body",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 3, 0]"
      },
      {
        "name": "euler_deg",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "GetPhysicsMotion",
    "title": "Physics: Get Motion Mode",
    "inputs": [
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "motion(0..2)",
        "ty": "Float"
      },
      {
        "name": "is_kinematic",
        "ty": "Bool"
      },
      {
        "name": "is_rigidbody",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "AddKinematicBox",
    "title": "Add Kinematic AABB (Non-Physics)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "role(0=Box,1=Trig,2=Move)",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "half_ext",
        "ty": "Vec3",
        "defaultVal": "[0.75, 0.75, 0.75]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "KinematicMoveAndSlide",
    "title": "Kinematic Move & Slide (AABB)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "delta",
        "ty": "Vec3",
        "defaultVal": "[0.05, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "grounded",
        "ty": "Bool"
      },
      {
        "name": "hit_wall",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "KinematicRaycast",
    "title": "Kinematic Raycast AABB",
    "inputs": [
      {
        "name": "origin",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 5]"
      },
      {
        "name": "dir",
        "ty": "Vec3",
        "defaultVal": "[0, 0, -1]"
      },
      {
        "name": "max_dist",
        "ty": "Float",
        "defaultVal": "25"
      }
    ],
    "outputs": [
      {
        "name": "hit",
        "ty": "Bool"
      },
      {
        "name": "dist",
        "ty": "Float"
      },
      {
        "name": "point",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "VertexAnim & Physics",
    "kind": "KinematicOverlapCheck",
    "title": "Kinematic Overlap AABB",
    "inputs": [
      {
        "name": "center",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      },
      {
        "name": "half_ext",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      },
      {
        "name": "mask",
        "ty": "Float",
        "defaultVal": "7"
      }
    ],
    "outputs": [
      {
        "name": "hit_any",
        "ty": "Bool"
      },
      {
        "name": "count",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetMaterial",
    "title": "Set PBR Material",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "color",
        "ty": "Vec3",
        "defaultVal": "[0.18, 0.85, 0.96]"
      },
      {
        "name": "alpha",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "metallic",
        "ty": "Float",
        "defaultVal": "0.65"
      },
      {
        "name": "roughness",
        "ty": "Float",
        "defaultVal": "0.22"
      },
      {
        "name": "emissive",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Controllers",
    "kind": "SetCameraMode",
    "title": "Set Camera Mode (Orbit/FPS/Ortho2D)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "mode(0..2)",
        "ty": "Float",
        "defaultVal": "2"
      },
      {
        "name": "ortho_height",
        "ty": "Float",
        "defaultVal": "12"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Controllers",
    "kind": "SwitchController",
    "title": "Switch Active Controller",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "controller",
        "ty": "String",
        "defaultVal": "\"FirstPerson\""
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetSpriteAnim",
    "title": "Set SpriteSheet Anim (2D)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "cols",
        "ty": "Float",
        "defaultVal": "8"
      },
      {
        "name": "rows",
        "ty": "Float",
        "defaultVal": "4"
      },
      {
        "name": "start_frame",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "frame_count",
        "ty": "Float",
        "defaultVal": "8"
      },
      {
        "name": "fps",
        "ty": "Float",
        "defaultVal": "10"
      },
      {
        "name": "flip_x",
        "ty": "Bool",
        "defaultVal": "false"
      },
      {
        "name": "billboard_y",
        "ty": "Bool",
        "defaultVal": "false"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "AddHZB",
    "title": "Toggle Hi-Z Occlusion",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "AddBloom",
    "title": "Toggle Bloom Pass",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "strength",
        "ty": "Float",
        "defaultVal": "0.45"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "AddSSR",
    "title": "Toggle Hi-Z SSR",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "AddContactShadows",
    "title": "Toggle Contact Shadows",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "AddPlanarWater",
    "title": "Configure Planar Water",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "height",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "speed",
        "ty": "Float",
        "defaultVal": "1.25"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetCullMode",
    "title": "Set Cull Mode (Meshlet)",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "meshlet64",
        "ty": "Bool",
        "defaultVal": "false"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetLightIntensity",
    "title": "Set Sun Intensity",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "intensity",
        "ty": "Float",
        "defaultVal": "4.5"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetPcssSoftness",
    "title": "Set PCSS Softness",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "softness",
        "ty": "Float",
        "defaultVal": "1.5"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetWaterHeight",
    "title": "Set Water Height",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "height",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetWaterWaveSpeed",
    "title": "Set Water Speed",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "speed",
        "ty": "Float",
        "defaultVal": "1.25"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetBloomStrength",
    "title": "Set Bloom Strength",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "strength",
        "ty": "Float",
        "defaultVal": "0.45"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetExposure",
    "title": "Set Exposure",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "exposure",
        "ty": "Float",
        "defaultVal": "1.15"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetPostProcessing",
    "title": "Activate / Deactivate PostFX",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "AddFXAA",
    "title": "Toggle FXAA Anti-Aliasing",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "AddMotionBlur",
    "title": "Toggle Motion Blur",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "strength",
        "ty": "Float",
        "defaultVal": "0.5"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SetMotionBlurStrength",
    "title": "Set Motion Blur Strength",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "strength",
        "ty": "Float",
        "defaultVal": "0.5"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "ConfigurePostProcessing",
    "title": "Configure Post-Processing",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "bloom",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "fxaa",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "motion_blur",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Controllers",
    "kind": "SetCameraFov",
    "title": "Set Camera FOV",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "fov_deg",
        "ty": "Float",
        "defaultVal": "60"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetConnect",
    "title": "Net Connect Signaling",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "url",
        "ty": "String",
        "defaultVal": "\"ws://127.0.0.1:9090/ws\""
      },
      {
        "name": "room",
        "ty": "String",
        "defaultVal": "\"arena-01\""
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetGetPeers",
    "title": "Net Get Peers",
    "inputs": [],
    "outputs": [
      {
        "name": "peers",
        "ty": "Float"
      },
      {
        "name": "connected",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetActivateFullPosRot",
    "title": "Net Activate Full Pos+Rot Sync",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "rate_hz",
        "ty": "Float",
        "defaultVal": "20"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetSetEntitySync",
    "title": "Net Configure Emit Channels",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "emit_pos",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "emit_rot",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "emit_scale",
        "ty": "Bool",
        "defaultVal": "false"
      },
      {
        "name": "emit_anim",
        "ty": "Bool",
        "defaultVal": "false"
      },
      {
        "name": "emit_sprite",
        "ty": "Bool",
        "defaultVal": "false"
      },
      {
        "name": "emit_material",
        "ty": "Bool",
        "defaultVal": "false"
      },
      {
        "name": "rate_hz",
        "ty": "Float",
        "defaultVal": "20"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetEmitPosition",
    "title": "Net Emit Position Only",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetEmitRotation",
    "title": "Net Emit Rotation Only",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "euler_deg",
        "ty": "Vec3",
        "defaultVal": "[0, 45, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetEmitScale",
    "title": "Net Emit Scale Only",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "scale",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetEmitTransform",
    "title": "Net Emit Full Pos+Rot",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 1, 0]"
      },
      {
        "name": "euler_deg",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetEmitVertexAnim",
    "title": "Net Emit Anim State",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "mode(0..5)",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "speed",
        "ty": "Float",
        "defaultVal": "2.5"
      },
      {
        "name": "amp",
        "ty": "Float",
        "defaultVal": "0.25"
      },
      {
        "name": "freq",
        "ty": "Float",
        "defaultVal": "2.2"
      },
      {
        "name": "morph_w",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetEmitSpriteAnim",
    "title": "Net Emit Sprite State",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "enabled",
        "ty": "Bool",
        "defaultVal": "true"
      },
      {
        "name": "start_frame",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "frame_count",
        "ty": "Float",
        "defaultVal": "8"
      },
      {
        "name": "fps",
        "ty": "Float",
        "defaultVal": "10"
      },
      {
        "name": "flip_x",
        "ty": "Bool",
        "defaultVal": "false"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "NetEmitMaterial",
    "title": "Net Emit Material Change",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "color",
        "ty": "Vec3",
        "defaultVal": "[0.95, 0.35, 0.25]"
      },
      {
        "name": "alpha",
        "ty": "Float",
        "defaultVal": "1"
      },
      {
        "name": "metallic",
        "ty": "Float",
        "defaultVal": "0.5"
      },
      {
        "name": "roughness",
        "ty": "Float",
        "defaultVal": "0.25"
      },
      {
        "name": "emissive",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "SendImpulseRpc",
    "title": "Net Send Impulse",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "slot",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "impulse",
        "ty": "Vec3",
        "defaultVal": "[0, 9, 0]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "PrintLog",
    "title": "Print Log",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "label",
        "ty": "String",
        "defaultVal": "\"Tick\""
      },
      {
        "name": "value",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "FetchUrl",
    "title": "Fetch URL",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "method",
        "ty": "String",
        "defaultVal": "\"GET\""
      },
      {
        "name": "url",
        "ty": "String",
        "defaultVal": "\"https://example.com/\""
      },
      {
        "name": "body",
        "ty": "String",
        "defaultVal": "\"\""
      },
      {
        "name": "content_type",
        "ty": "String",
        "defaultVal": "\"application/json\""
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "Render & Net",
    "kind": "GetHttpResponse",
    "title": "Get HTTP Response",
    "inputs": [],
    "outputs": [
      {
        "name": "status",
        "ty": "Float"
      },
      {
        "name": "response",
        "ty": "String"
      },
      {
        "name": "success",
        "ty": "Bool"
      },
      {
        "name": "completed",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "Event(OnUiClick)",
    "title": "Event: On UI Click",
    "inputs": [],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "element_name",
        "ty": "String"
      },
      {
        "name": "is_checked",
        "ty": "Bool"
      },
      {
        "name": "value",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiOnClickElement",
    "title": "UI On Click (Element)",
    "inputs": [
      {
        "name": "element_name",
        "ty": "String",
        "defaultVal": "\"ActionButton\""
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "element_name",
        "ty": "String"
      },
      {
        "name": "is_checked",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiOnSwitchToggle",
    "title": "UI On Switch Toggle",
    "inputs": [
      {
        "name": "element_name",
        "ty": "String",
        "defaultVal": "\"SoundSwitch\""
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "element_name",
        "ty": "String"
      },
      {
        "name": "is_checked",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiOnSliderChange",
    "title": "UI On Slider Change",
    "inputs": [
      {
        "name": "element_name",
        "ty": "String",
        "defaultVal": "\"Slider\""
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      },
      {
        "name": "element_name",
        "ty": "String"
      },
      {
        "name": "value",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiSetText",
    "title": "UI Set Text",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Button1\""
      },
      {
        "name": "text",
        "ty": "String",
        "defaultVal": "\"Click Me\""
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiGetText",
    "title": "UI Get Text",
    "inputs": [
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Label1\""
      }
    ],
    "outputs": [
      {
        "name": "text",
        "ty": "String"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiSetSwitch",
    "title": "UI Set Switch",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Switch1\""
      },
      {
        "name": "checked",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiGetSwitch",
    "title": "UI Get Switch",
    "inputs": [
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Switch1\""
      }
    ],
    "outputs": [
      {
        "name": "checked",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiSetSlider",
    "title": "UI Set Slider",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Slider\""
      },
      {
        "name": "value",
        "ty": "Float",
        "defaultVal": "0.5"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiGetSlider",
    "title": "UI Get Slider",
    "inputs": [
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Slider\""
      }
    ],
    "outputs": [
      {
        "name": "value",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiSetVisible",
    "title": "UI Set Visible",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Panel1\""
      },
      {
        "name": "visible",
        "ty": "Bool",
        "defaultVal": "true"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiGetVisible",
    "title": "UI Get Visible",
    "inputs": [
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Panel1\""
      }
    ],
    "outputs": [
      {
        "name": "visible",
        "ty": "Bool"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiSetPosition",
    "title": "UI Set Position",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Panel1\""
      },
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "20"
      },
      {
        "name": "y",
        "ty": "Float",
        "defaultVal": "20"
      },
      {
        "name": "w",
        "ty": "Float",
        "defaultVal": "200"
      },
      {
        "name": "h",
        "ty": "Float",
        "defaultVal": "100"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiGetPosition",
    "title": "UI Get Position",
    "inputs": [
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Panel1\""
      }
    ],
    "outputs": [
      {
        "name": "x",
        "ty": "Float"
      },
      {
        "name": "y",
        "ty": "Float"
      },
      {
        "name": "w",
        "ty": "Float"
      },
      {
        "name": "h",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiSetFont",
    "title": "UI Set Font",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Label1\""
      },
      {
        "name": "size",
        "ty": "Float",
        "defaultVal": "16"
      },
      {
        "name": "color",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiGetFont",
    "title": "UI Get Font",
    "inputs": [
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Label1\""
      }
    ],
    "outputs": [
      {
        "name": "size",
        "ty": "Float"
      },
      {
        "name": "color",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "VisualScript",
    "category": "App & Game UI",
    "kind": "UiSetColor",
    "title": "UI Set Color",
    "inputs": [
      {
        "name": "exec",
        "ty": "Exec",
        "defaultVal": "-"
      },
      {
        "name": "name",
        "ty": "String",
        "defaultVal": "\"Panel1\""
      },
      {
        "name": "bg_color",
        "ty": "Vec3",
        "defaultVal": "[0.15, 0.17, 0.22]"
      },
      {
        "name": "border_color",
        "ty": "Vec3",
        "defaultVal": "[0.3, 0.35, 0.45]"
      }
    ],
    "outputs": [
      {
        "name": "exec",
        "ty": "Exec"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Constants",
    "kind": "ConstFloat",
    "title": "Float",
    "inputs": [
      {
        "name": "val",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Constants",
    "kind": "ConstVec3",
    "title": "Color / Vec3",
    "inputs": [
      {
        "name": "xyz",
        "ty": "Vec3",
        "defaultVal": "[0.8, 0.85, 0.95]"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Input",
    "kind": "Time",
    "title": "Time",
    "inputs": [],
    "outputs": [
      {
        "name": "t",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Input",
    "kind": "WorldPos",
    "title": "WorldPos",
    "inputs": [],
    "outputs": [
      {
        "name": "pos",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Input",
    "kind": "WorldNormal",
    "title": "WorldNormal",
    "inputs": [],
    "outputs": [
      {
        "name": "normal",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Input",
    "kind": "ViewDir",
    "title": "ViewDir",
    "inputs": [],
    "outputs": [
      {
        "name": "view",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Lighting",
    "kind": "Fresnel",
    "title": "Fresnel Rim",
    "inputs": [
      {
        "name": "power",
        "ty": "Float",
        "defaultVal": "4"
      }
    ],
    "outputs": [
      {
        "name": "rim",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Math",
    "kind": "Sin",
    "title": "Sin",
    "inputs": [
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Math",
    "kind": "Cos",
    "title": "Cos",
    "inputs": [
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Math",
    "kind": "Add",
    "title": "Add Vec3",
    "inputs": [
      {
        "name": "a",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      },
      {
        "name": "b",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Math",
    "kind": "Sub",
    "title": "Sub Vec3",
    "inputs": [
      {
        "name": "a",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      },
      {
        "name": "b",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Math",
    "kind": "Mul",
    "title": "Mul Vec3",
    "inputs": [
      {
        "name": "a",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      },
      {
        "name": "b",
        "ty": "Vec3",
        "defaultVal": "[1, 1, 1]"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Blend",
    "kind": "Mix",
    "title": "Mix Color",
    "inputs": [
      {
        "name": "a",
        "ty": "Vec3",
        "defaultVal": "[0.08, 0.22, 0.42]"
      },
      {
        "name": "b",
        "ty": "Vec3",
        "defaultVal": "[0.12, 0.85, 0.95]"
      },
      {
        "name": "t",
        "ty": "Float",
        "defaultVal": "0.5"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Math",
    "kind": "Clamp",
    "title": "Clamp",
    "inputs": [
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "0.5"
      },
      {
        "name": "min",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "max",
        "ty": "Float",
        "defaultVal": "1"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Math",
    "kind": "Smoothstep",
    "title": "Smoothstep",
    "inputs": [
      {
        "name": "edge0",
        "ty": "Float",
        "defaultVal": "0.2"
      },
      {
        "name": "edge1",
        "ty": "Float",
        "defaultVal": "0.8"
      },
      {
        "name": "x",
        "ty": "Float",
        "defaultVal": "0.5"
      }
    ],
    "outputs": [
      {
        "name": "out",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Pattern",
    "kind": "TriplanarWave",
    "title": "Triplanar Wave",
    "inputs": [
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      },
      {
        "name": "time",
        "ty": "Float",
        "defaultVal": "0"
      },
      {
        "name": "scale",
        "ty": "Float",
        "defaultVal": "2.2"
      }
    ],
    "outputs": [
      {
        "name": "factor",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Pattern",
    "kind": "VoronoiNoise",
    "title": "Procedural Cellular",
    "inputs": [
      {
        "name": "pos",
        "ty": "Vec3",
        "defaultVal": "[0, 0, 0]"
      },
      {
        "name": "scale",
        "ty": "Float",
        "defaultVal": "4"
      }
    ],
    "outputs": [
      {
        "name": "cell",
        "ty": "Float"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Input",
    "kind": "Uv",
    "title": "UV",
    "inputs": [],
    "outputs": [
      {
        "name": "uv",
        "ty": "Vec2"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Texture",
    "kind": "TextureSample",
    "title": "Texture Sample",
    "inputs": [
      {
        "name": "texture",
        "ty": "String",
        "defaultVal": "\"\""
      },
      {
        "name": "uv",
        "ty": "Vec2",
        "defaultVal": "[0, 0]"
      }
    ],
    "outputs": [
      {
        "name": "color",
        "ty": "Vec3"
      }
    ]
  },
  {
    "graph": "ShaderGraph",
    "category": "Output",
    "kind": "PbrOutput",
    "title": "PBR Surface Output",
    "inputs": [
      {
        "name": "albedo",
        "ty": "Vec3",
        "defaultVal": "[0.8, 0.8, 0.8]"
      },
      {
        "name": "roughness",
        "ty": "Float",
        "defaultVal": "0.22"
      },
      {
        "name": "emissive",
        "ty": "Float",
        "defaultVal": "0.15"
      },
      {
        "name": "metallic",
        "ty": "Float",
        "defaultVal": "0"
      }
    ],
    "outputs": []
  }
];

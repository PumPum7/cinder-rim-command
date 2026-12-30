# Bloodshot

[Bloodshot](https://github.com/anomalyco/bloodshot) is a code-first film studio written
in the Blood language (MIT). Scenes, models and sound are source files. It is not an
interactive modeller and not a game engine. It is at 0.1.x and warns of breaking changes,
so we pin the version.

## Model pipeline (art/)

`art/build.sh [--stills] [names]` copies `art/models/*.blood` into the bloodshot checkout as
the film `rimkit`, builds it, exports each model, repacks it with `art/glb_pack.py` and
writes `assets/models/<name>.glb`. Set `BLOODSHOT=/path/to/checkout`. With `--stills` it also path-traces `art/stills/<name>.jpg`
and `<name>_far.jpg`. `art/sheet.py` tiles stills for review (needs Pillow).

- `models/kit.blood` holds the palette (`mat_of`, `mat_name`) and shape helpers; one file
  per faction plus `props.blood`; `main.blood` is the viewer. A new model needs a function,
  a line in `build_model` and the same position in `models.txt`.
- One film serves every model: `--set model=N --set view=0|1|2` (export, three-angle
  sheet, squad at game distance). A full rebuild takes about 25 s, an export under a
  second and a 960×540 still about 3 s, so iterating on shapes is cheap.

## What we learned

- **Blood compiles what you would guess.** Start from `celadon.blood`. Variables are
  mutable `let`; a `str` parameter is a borrow, so `.clone()` it to store it; free
  `priv fn`s are visible across files of one namespace, `priv fn Type.method` is not.
- **A film can be a folder**: `src/examples/studies/<name>/main.blood` plus siblings in
  the same namespace. That folder is the only thing we add to the checkout.
- **The GLB export is flat**: one node per `Scene3D.instance`, one material each, no
  hierarchy, no empties. `Scene3D.set_instance_name` right after `instance` names the
  node. We name instances `path/to/node#material` and let `glb_pack.py` merge primitives
  per node, nest nodes by path, turn `mark` instances into empty nodes, name materials
  and drop what is unused. Rest transforms must be translation only.
- **Pivots**: author each part in model space, then shift the mesh by `-pivot` and draw
  the instance at `Transform3D.at(pivot)` (`put` in `kit.blood` does this).
- **Low-poly look**: build with `push_tube` (5–8 sides), `Mesh3D.lathe` (6–10 segments),
  `push_quad` blocks and `icosphere(r, 0..1)`, then `creased_normals(14.0)` for flat
  facets. No SDF meshing or decimation needed at these budgets.
- **Emission exports** as `emissiveFactor` plus `KHR_materials_emissive_strength`, which
  Bevy reads. The area lights and ground are only drawn in preview views, so they never
  reach the GLB.
- `Transform3D.at(p).pitch(HALF_PI)` lays a lathe along +Z; positive pitch tips +Z down.
- Lathe and tube parts carry UVs but we use no textures; vertex colours (`Paint3D`)
  export as `COLOR_0` if we ever want them.
- Pass `--no-verify` for stills of a one-beat film; the film verifier is for motion.

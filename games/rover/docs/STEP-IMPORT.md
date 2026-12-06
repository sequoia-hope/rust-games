# Bringing in Rover's real geometry (the STEP file)

Not done yet: the placeholder is a box on four wheels. This is the plan for
when the STEP file arrives. Nothing in it needs the world or the game to
change.

## What the sim needs, and what the renderer needs

The two take different things from the CAD model.

- **Physics (`rv_sim`)** needs numbers and a few simple shapes: the chassis
  as one or a few convex hulls (or boxes), the wheels as round cylinders of
  the real radius and width, and the masses, centre of mass and inertia.
  Simple shapes keep contact fast and stable. The wheels stay cylinders even
  if the tread is modelled: the tread is for looks.
- **Rendering (`rv_game`)** needs a visual mesh per moving part: the chassis,
  each suspension arm or strut, each knuckle, each wheel. Each part is placed
  from the sim's pose for that body every frame (`RoverPose`), so the mesh
  must be split along the same joints, with each part's origin at its joint.

## Steps

1. **Measure from the STEP**: wheel radius and width, wheelbase, track, where
   the suspension mounts, suspension travel, the chassis's bounding box.
   These go in `assets/rover.toml`. Masses come from the real robot (weigh
   it) or from the CAD's material densities.
2. **Export the visual meshes** to glTF (`.glb`), one node per moving part,
   in Rover's frame (+Y up, -Z forward, metres). FreeCAD or CadQuery can
   tessellate STEP; Blender splits and re-origins the parts. Aim for a few
   tens of thousands of triangles in all: the headset is a mobile GPU.
3. **Collision hulls**: a script (later, `cargo xtask hulls`) reads the
   chassis mesh, decimates it and computes a convex hull (or a few with
   V-HACD-style decomposition), and writes them next to the config, so the
   sim loads them instead of the box. A config switch picks box or hulls.
4. **Swap the renderer's parts**: `scene.rs` spawns the glTF nodes in place
   of the placeholder's boxes, by name.
5. **Re-tune**: run `cargo run --release -p rv_sim --example probe` and the
   tests; the motor and tire numbers likely move once the mass does.

#!/bin/bash
# only the last step again (clips, names, pictures): post.sh a b
cd "$(dirname "$0")/blender"; for b in "$@"; do LCO_MODEL_CLIP=1 python3 post.py ../out/build/avatar-$b.pkl ../out/build/avatar-$b.glb avatar-$b; done

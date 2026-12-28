#!/bin/bash
# working loop: q.sh <name> [make.py options]: Blender, then the finishing step
cd "$(dirname "$0")/blender"; n=$1; shift
./run.sh make.py -- $PWD/../out/build/$n.pkl "$@" 2>&1 | grep -E "MADE|Error|error|Traceback|File|line|memory|exit" 
LCO_MODEL_CLIP=1 python3 post.py ../out/build/$n.pkl ../out/build/$n.glb $n

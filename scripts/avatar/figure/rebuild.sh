#!/bin/bash
# From nothing to the files: out/{fig,avatar-a,avatar-b}.glb, out/presets.json, out/check.txt, stills/, sheets/, SHA256SUMS.
#   rebuild.sh            everything, two threads, software only (about 20 minutes; the parts below one after the other)
#   rebuild.sh models     only the models and the presets (about 9 minutes)
#   rebuild.sh tests      only check.py: numbers about the models -> out/check.txt (about 10 minutes)
#   rebuild.sh pictures   only stills/ and sheets/ (and the numbers read from pictures, measure.py) from the models that are there (about 1 minute)
#   rebuild.sh check      compares what is there with SHA256SUMS
#   rebuild.sh clean      deletes the build folders (target, caches, Blender's home)
# Needs: the user's Blender 5.3 (read only, its own HOME, no window), python3 with numpy and Pillow, rustc with the crates of ~/.cargo, and
# for the renderer the shallow clones named in render/Cargo.toml. Every run gives the same bytes.
set -euo pipefail
cd "$(dirname "$0")"; W=${1:-all}; RAYS=96
H=hair:crop,hair:messy,hair:part,hair:sweep,hair:buzz,hair:curls,hair:pixie,hair:bob,hair:long,hair:tail,hair:bun,hair:puffs,hair:braid,hair:waves,hair:afro; T=top:tee,top:team,top:longsleeve,top:hoodie,top:jacket,top:shirt,top:puffer,top:vest,top:varsity,top:cardigan,top:tank,top:hood,top:poncho,top:trench,top:fan,top:blockhoodie,top:paneljacket
L=bottom:jeans,bottom:joggers,bottom:shorts,bottom:skirt,bottom:cargo,bottom:overalls,bottom:longskirt; F=shoes:sneakers,shoes:boots,shoes:loafers,shoes:hightops,shoes:sandals; E=extra:glasses,extra:headphones; G=hat:cap,hat:beanie,hat:bucket,hat:helmet,hat:tricorn,hat:ninja,hat:crown,hat:party,scarf:wrap,scarf:stripes,scarf:cape,bag:satchel; P=prop:controller,prop:mug,prop:plush
S=print:none,print:tee,print:tank,print:longsleeve,print:hoodie,print:hood,print:blockhoodie      # the patches that a print lies on, one for each top that takes one (blender/prints.py)
O=outfit:dress,outfit:jumpsuit,outfit:robe,outfit:astronaut,outfit:pirate,outfit:ninja
ME=hair:part,top:hoodie,bottom:jeans,shoes:boots      # what the default figure wears (preset 1 of presets.py)
tools() { [ -f fast/libfigfast.so ] || ./fast/build.sh; [ -x render/target/release/avatar-render ] || ./render/build.sh; }
model() {   # name, then make.py's options
  local n=$1; shift; mkdir -p out/build
  ./blender/run.sh make.py -- "$PWD/out/build/$n.pkl" "$@" "rays=$RAYS" > out/build/$n.log 2>&1 || { tail -5 out/build/$n.log; exit 1; }
  grep MADE out/build/$n.log | tail -1; (cd blender && python3 post.py ../out/build/$n.pkl ../out/build/$n.out.glb "$n"); mv out/build/$n.out.glb out/$n.glb
}
models() {
  rm -rf blender/cache out/build; tools
  model fig build=a items=$ME default=$ME
  model avatar-a build=a "items=$H,$T,$L,$F,$E,$G,$P,$S,$O" default=$ME
  model avatar-b build=b "items=$H,$T,$L,$F,$E,$G,$P,$S,$O" default=hair:bob,top:longsleeve,bottom:jeans,shoes:sneakers
  python3 presets.py
}
tests() { python3 check.py > out/check.txt || { tail -20 out/check.txt; exit 1; }; tail -1 out/check.txt; }
pictures() { tools; python3 stills.py; python3 sheets.py; python3 measure.py > sheets/measure.txt || { cat sheets/measure.txt; exit 1; }; tail -1 sheets/measure.txt; }
sums() { mkdir -p stills sheets; (find out stills sheets -type f \( -name '*.glb' -o -name '*.png' -o -name 'presets.json' -o -name 'check.txt' -o -name 'measure.txt' \) -not -path 'out/build/*' -not -path 'out/tex/*' -not -name lineup.png -print0 | sort -z | xargs -0 sha256sum) > SHA256SUMS; wc -l SHA256SUMS; }
case $W in
  all) models; tests; pictures; sums ;;
  models) models; sums ;;
  tests) tests; sums ;;
  pictures) pictures; sums ;;
  check) sha256sum --quiet -c SHA256SUMS && echo "all files as listed" ;;
  clean) rm -rf render/target fast/target fast/libfigfast.so blender/home blender/cache out/build out/tex ;;
  *) echo "rebuild.sh [all|models|tests|pictures|check|clean]"; exit 2 ;;
esac

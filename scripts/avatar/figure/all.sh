#!/bin/bash
# everything on both bodies, with the default outfits
cd "$(dirname "$0")"; R=${1:-48}
H=hair:crop,hair:messy,hair:part,hair:sweep,hair:buzz,hair:curls,hair:pixie,hair:bob,hair:long,hair:tail,hair:bun,hair:puffs; T=top:tee,top:team,top:longsleeve,top:hoodie,top:jacket,top:shirt; L=bottom:jeans,bottom:joggers,bottom:shorts,bottom:skirt; F=shoes:sneakers,shoes:boots,shoes:loafers; E=extra:glasses,extra:headphones
./q.sh avatar-a build=a items=$H,$T,$L,$F,$E default=hair:part,top:hoodie,bottom:jeans,shoes:boots rays=$R
./q.sh avatar-b build=b items=$H,$T,$L,$F,$E default=hair:bob,top:longsleeve,bottom:jeans,shoes:sneakers rays=$R

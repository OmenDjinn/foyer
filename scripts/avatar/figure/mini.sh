#!/bin/bash
# a few items on one body, for looking: mini.sh <a|b> items... (rays 12)
cd "$(dirname "$0")"; b=$1; shift; I=$(echo "$@" | tr ' ' ','); ./q.sh avatar-$b build=$b items=hair:crop,bottom:jeans,bottom:skirt,bottom:shorts,shoes:sneakers,$I default=hair:crop,bottom:jeans,shoes:sneakers rays=12

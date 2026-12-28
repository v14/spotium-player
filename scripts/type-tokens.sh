#!/bin/sh
# Makes the sizes of letters that are written as numbers in the interface
# follow the listener's text size: `text_size = 13` becomes "$type.13" and
# `line_height = 19` becomes "$line.19". Safe to run again. For a size that is
# worked out, use `type.size(points)` and `type.line(points)`.
#
#   scripts/type-tokens.sh [file or folder ...]     (ui, when none is named)
set -eu
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || set -- ui
find "$@" -name '*.luau' ! -path '*/tests/*' ! -path '*/demo/*' ! -name 'type.luau' ! -name 'bridge.luau' -print0 |
	xargs -0 perl -pi -e '
		s/\btext_size = (9|[1-8]\d|9[0-6]|1[2-5]\.5)(?=\s*(?:[,}]|$))/text_size = "\$type.$1"/g;
		s/\bline_height = ([1-9]\d|10\d|110)(?=\s*(?:[,}]|$))/line_height = "\$line.$1"/g;
	'

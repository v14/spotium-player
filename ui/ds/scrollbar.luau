-- One thin thumb over the content's edge, on every Mac: it takes no room,
-- so nothing shifts whether or not the system always shows its own.

return function(ends: number?): any
	return {
		platform = false,
		always_overlay = true,
		track_fill = false,
		active_color = true,
		thickness = 5,
		active_thickness = 7,
		strip = 12,
		side = 3,
		ends = ends or 4,
		min = 36,
		linger = 900,
		fade = 240,
	}
end

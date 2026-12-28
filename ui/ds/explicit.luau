-- The mark of a song with strong language.

return function(): Node
	return ui.row {
		w = 14,
		h = 14,
		shrink = 0,
		items = "center",
		justify = "center",
		rounded = 3,
		bg = "$app.quiet.hover",
		label = "Explicit",
		role = "img",
		ui.text { "E", text_size = "$type.9", weight = 700, line_height = "$line.12", color = "$text.secondary" },
	}
end

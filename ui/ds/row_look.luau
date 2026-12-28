-- A list row's ground: lit under the pointer, and brighter while it is the
-- chosen one, which the pointer then leaves as it is.
return ui.variants {
	base = { rounded = 8 },
	variants = {
		on = {
			[true] = { bg = "$app.selected" },
			[false] = { bg = "transparent", hover = { bg = "$hover" } },
		},
	},
	defaults = { on = false },
}

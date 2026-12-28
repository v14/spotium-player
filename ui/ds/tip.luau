-- A tooltip whose words change with what it is over. zgx's own takes text that
-- stays, so this one is drawn as those are.

return function(read: () -> string): Node
	return ui.div {
		max_w = 320,
		px = 8,
		py = 4,
		rounded = 6,
		border = 0.5,
		border_color = "$border",
		bg = "$popover.bg",
		ui.text { read, literal = true, text_size = "$font.size.xs" },
	}
end

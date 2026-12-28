-- The system's glass, for the bars along the window. The Mac cuts it to a
-- plain box and rounds it without the window's zoom, which leaves what it
-- casts in the corners: here the box cuts it round. A theme's colour is laid
-- on the glass, as the system's own tint is not said to be any one colour.

return function(props: { [any]: any }): Node
	local radius: number, wash: any = props.radius, props.wash
	props.wash = nil
	props.rounded = radius
	props.overflow = "hidden"
	props.radius = function()
		return radius * ui.window.zoom:get()
	end
	table.insert(props, 1, ui.div {
		absolute = true,
		left = 0,
		top = 0,
		w_full = true,
		h_full = true,
		pointer_events = "none",
		bg = function()
			return wash() or "transparent"
		end,
	})
	return ui.glass(props :: any)
end

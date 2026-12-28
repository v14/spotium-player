-- A small ring that turns while something is on its way. Under "reduce
-- motion" it stands still and breathes instead.

local motion = require("./motion")

return function(props: { size: number?, color: any?, label: string? }): Node
	local size = props.size or 14
	local still = motion.reduced_now()
	return ui.svg {
		w = size,
		h = size,
		shrink = 0,
		tint = props.color or "currentColor",
		label = props.label,
		src = 'code:<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><circle cx="12" cy="12" r="9" opacity=".22"/><path d="M12 3a9 9 0 0 1 9 9"/></svg>',
		rotate = if still then 0 else ui.loop { from = 0, to = 360, duration = 850, ease = "linear" },
		opacity = if still then ui.loop { from = 0.4, to = 1, duration = 900, yoyo = true } else 1,
	}
end

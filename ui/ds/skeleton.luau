-- A bar that stands where something is on its way. All of them breathe
-- together, and stand still under "reduce motion".

local motion = require("./motion")

export type Props = { w: any, h: number, rounded: number?, hidden: any?, queries: any? }

local M = {}

function M.breath(): any
	if motion.reduced_now() then
		return 1
	end
	return ui.loop { from = 0.55, to = 1, duration = 1000, yoyo = true, ease = "inOut(2)", fps = 30 }
end

function M.bar(props: Props): Node
	return ui.div {
		w = props.w,
		h = props.h,
		shrink = 0,
		rounded = props.rounded or props.h / 2,
		bg = "$app.well",
		hidden = props.hidden,
		queries = props.queries,
	}
end

return M

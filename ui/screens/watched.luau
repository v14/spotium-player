-- For what the app measures only while somebody can see it: gives what to
-- call as a node comes into view and leaves it. A window that is away counts
-- as out of view, and so does a node that is gone.

local shown = require("./shown")

return function(name: string): (visible: boolean, node: any) -> ()
	local seen = ui.use_state(false)
	local gone: (() -> ())? = nil
	local function tell(on: boolean)
		if on and not gone then
			gone = shown(name)
		elseif gone and not on then
			gone()
			gone = nil
		end
	end
	ui.effect(function()
		tell(seen:get() and ui.window.shown:get())
	end)
	ui.on_cleanup(function()
		tell(false)
	end)
	return function(visible, _node)
		seen:set(visible)
	end
end
